//! Downloading and verifying model files: resumable, checksum-pinned, cancellable.
//! A file only appears under its real name once its SHA-256 matches, so a crash or a lost
//! connection can never leave a half-written model that looks installed.

use crate::{FileSpec, Model, Source};
use sha2::{Digest, Sha256};
use std::fmt;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Debug, PartialEq, Eq)]
pub enum InstallError {
    Cancelled,
    NoSpace { need: u64, have: u64 },
    Network(String),
    /// The server refused (404, 403, ...): retrying cannot help.
    Http(String),
    Checksum(String),
    Io(String),
}

impl fmt::Display for InstallError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            InstallError::Cancelled => write!(f, "Download cancelled."),
            InstallError::NoSpace { need, have } => write!(
                f,
                "Not enough disk space: {} needed, {} free.",
                crate::format_bytes(*need),
                crate::format_bytes(*have)
            ),
            InstallError::Network(e) => write!(f, "Download failed: {e}. Try again; it will resume where it stopped."),
            InstallError::Http(e) => write!(f, "The download server refused the request ({e}). Try again later."),
            InstallError::Checksum(file) => write!(f, "{file} did not download correctly (checksum mismatch). It was discarded; try again."),
            InstallError::Io(e) => write!(f, "Could not write the model files: {e}"),
        }
    }
}

impl From<std::io::Error> for InstallError {
    fn from(e: std::io::Error) -> Self {
        InstallError::Io(e.to_string())
    }
}

/// Shared flag: set it from any thread to stop a running install.
#[derive(Clone, Default)]
pub struct Cancel(Arc<AtomicBool>);

impl Cancel {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }
    fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

pub struct Progress {
    /// Bytes of this install that are on disk (resumed bytes included); never above `total`.
    pub done: u64,
    /// Bytes this install needs (what was missing when it started).
    pub total: u64,
    /// Bytes actually fetched in this run (resumed bytes excluded): the base for a speed or ETA.
    pub session: u64,
    /// "Downloading", "Resuming", "Unpacking" or "Verifying".
    pub phase: &'static str,
}

/// Running counters of one install.
#[derive(Default)]
pub(crate) struct Tally {
    pub done: u64,
    pub session: u64,
}

impl Tally {
    fn report(&self, total: u64, phase: &'static str, on_progress: &mut dyn FnMut(Progress)) {
        on_progress(Progress { done: self.done.min(total), total, session: self.session, phase });
    }
}

/// How a failed request reads to a person: only connection-level failures say "check your connection".
fn network_error(e: ureq::Error) -> InstallError {
    use ureq::Error as E;
    InstallError::Network(match e {
        E::HostNotFound => "the download server could not be found (DNS). Check your connection".into(),
        E::ConnectionFailed | E::Io(_) => format!("could not reach the download server ({e}). Check your connection"),
        E::Timeout(_) => "the download server did not answer in time. Check your connection".into(),
        E::Tls(_) => format!("a secure connection could not be set up ({e}). Check the computer's date and time"),
        other => other.to_string(),
    })
}

const CHUNK: usize = 256 * 1024;
const ATTEMPTS: u32 = 4;
/// No data for this long on an open connection counts as a lost connection.
#[cfg(not(test))]
const STALL: Duration = Duration::from_secs(30);
#[cfg(test)]
const STALL: Duration = Duration::from_millis(800);
/// Granule of the pause between attempts (the pause is `5 * 2^attempt` of these; Cancel cuts it short).
#[cfg(not(test))]
const RETRY_TICK: Duration = Duration::from_millis(100);
#[cfg(test)]
const RETRY_TICK: Duration = Duration::from_millis(2);
/// A partial file this big is re-hashed before resuming, which takes a moment worth announcing.
const RESUME_NOTICE: u64 = 32 * 1024 * 1024;

fn agent() -> ureq::Agent {
    let builder = ureq::Agent::config_builder();
    #[cfg(not(target_os = "linux"))]
    let builder = builder.tls_config(ureq::tls::TlsConfig::builder().provider(ureq::tls::TlsProvider::NativeTls).build());
    builder
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        .http_status_as_error(false)
        .build()
        .into()
}

pub(crate) fn sha256_file(path: &Path) -> std::io::Result<String> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; CHUNK];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            return Ok(hex(&hasher.finalize()));
        }
        hasher.update(&buf[..n]);
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn part_path(dest: &Path) -> PathBuf {
    let mut name = dest.file_name().map(|n| n.to_os_string()).unwrap_or_default();
    name.push(".part");
    dest.with_file_name(name)
}

/// `canonicalize` on Windows yields `\\?\C:\...`, which never starts with a mount point like `C:\`.
fn strip_verbatim(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    match text.strip_prefix(r"\\?\") {
        Some(rest) if !rest.starts_with("UNC") => PathBuf::from(rest),
        _ => path.to_path_buf(),
    }
}

/// Free bytes on the disk that holds `dir`.
fn free_space(dir: &Path) -> Option<u64> {
    let dir = strip_verbatim(&dir.canonicalize().ok()?);
    let disks = sysinfo::Disks::new_with_refreshed_list();
    disks.iter().filter(|d| dir.starts_with(d.mount_point())).max_by_key(|d| d.mount_point().as_os_str().len()).map(|d| d.available_space())
}

/// Installs every missing file of `model` into `dir`. Safe to call again after any failure.
pub fn install(
    dir: &Path,
    model: &Model,
    cancel: &Cancel,
    on_progress: &mut dyn FnMut(Progress),
) -> Result<(), InstallError> {
    let missing: Vec<&FileSpec> = model.files().iter().filter(|f| !crate::present(dir, f)).collect();
    if missing.is_empty() {
        return Ok(());
    }
    std::fs::create_dir_all(dir)?;
    let total = model.missing_bytes(dir);
    let archive = dir.join(".downloads").join(format!("{}.tar.bz2", model.id));
    // Room for what is still to download (an archive also needs its unpacked files), with a margin.
    let on_disk: u64 = match &model.source {
        Source::Files(_) => missing.iter().map(|f| std::fs::metadata(part_path(&dir.join(f.path))).map_or(0, |m| m.len())).sum(),
        Source::Archive { size, .. } => {
            let len = |p: &Path| std::fs::metadata(p).map_or(0, |m| m.len());
            len(&archive).max(len(&part_path(&archive))).min(*size)
        }
    };
    let unpacked = if matches!(model.source, Source::Archive { .. }) { missing.iter().map(|f| f.size).sum() } else { 0 };
    let need = (total.saturating_sub(on_disk) + unpacked) / 10 * 11;
    if let Some(have) = free_space(dir) {
        if have < need {
            return Err(InstallError::NoSpace { need, have });
        }
    }
    let agent = agent();
    let mut tally = Tally::default();
    match &model.source {
        Source::Files(_) => {
            for file in missing {
                fetch_verified(&agent, file.url, &dir.join(file.path), file.size, file.sha256, cancel, &mut tally, total, on_progress)?;
            }
        }
        Source::Archive { url, size, sha256, files } => {
            std::fs::create_dir_all(archive.parent().expect("has a parent"))?;
            fetch_verified(&agent, url, &archive, *size, sha256, cancel, &mut tally, total, on_progress)?;
            tally.done = total;
            tally.report(total, "Unpacking", on_progress);
            unpack(&archive, dir, files, cancel)?;
            let _ = std::fs::remove_file(&archive);
        }
    }
    Ok(())
}

/// Downloads `url` to `dest` through `dest.part`, resuming where it left off, then verifies.
#[allow(clippy::too_many_arguments)]
pub(crate) fn fetch_verified(
    agent: &ureq::Agent,
    url: &str,
    dest: &Path,
    size: u64,
    sha256: &str,
    cancel: &Cancel,
    tally: &mut Tally,
    total: u64,
    on_progress: &mut dyn FnMut(Progress),
) -> Result<(), InstallError> {
    if let Some(dir) = dest.parent() {
        std::fs::create_dir_all(dir)?;
    }
    // A verified file from an earlier run (an archive whose unpacking failed) is not fetched again.
    if std::fs::metadata(dest).is_ok_and(|m| m.len() == size) && sha256_file(dest).is_ok_and(|h| h == sha256) {
        tally.done += size;
        return Ok(());
    }
    let part = part_path(dest);
    let base_done = tally.done;
    let mut last_error = InstallError::Network("no attempt made".into());
    for attempt in 0..ATTEMPTS {
        if attempt > 0 {
            // a pause the Cancel button can cut short
            for _ in 0..5 * 2u32.pow(attempt) {
                if cancel.is_cancelled() {
                    return Err(InstallError::Cancelled);
                }
                std::thread::sleep(RETRY_TICK);
            }
        }
        if cancel.is_cancelled() {
            return Err(InstallError::Cancelled);
        }
        // each attempt recounts what is already on disk; what an earlier attempt fetched stays in `session`
        tally.done = base_done;
        match attempt_download(agent, url, &part, size, sha256, cancel, tally, total, on_progress) {
            Ok(()) => {
                std::fs::rename(&part, dest)?;
                return Ok(());
            }
            Err(InstallError::Network(e)) => last_error = InstallError::Network(e), // retry, resuming
            Err(other) => return Err(other),
        }
    }
    Err(last_error)
}

#[allow(clippy::too_many_arguments)]
fn attempt_download(
    agent: &ureq::Agent,
    url: &str,
    part: &Path,
    size: u64,
    sha256: &str,
    cancel: &Cancel,
    tally: &mut Tally,
    total: u64,
    on_progress: &mut dyn FnMut(Progress),
) -> Result<(), InstallError> {
    use std::io::{Seek, SeekFrom};
    // Open and lock first, so a second Voicio window cannot change the file while we measure it.
    let mut file = std::fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).open(part)?;
    if file.try_lock().is_err() {
        return Err(InstallError::Io("this file is already being downloaded by another Voicio window".into()));
    }
    let mut existing = file.metadata()?.len();
    if existing > size {
        file.set_len(0)?;
        existing = 0;
    }
    let mut hasher = Sha256::new();
    if existing > 0 {
        if existing >= RESUME_NOTICE {
            tally.done += existing;
            tally.report(total, "Resuming", on_progress);
            tally.done -= existing;
        }
        file.seek(SeekFrom::Start(0))?;
        let mut buf = vec![0u8; CHUNK];
        let mut left = existing;
        while left > 0 {
            if cancel.is_cancelled() {
                return Err(InstallError::Cancelled);
            }
            let n = file.read(&mut buf[..CHUNK.min(left as usize)])?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
            left -= n as u64;
        }
        if left > 0 {
            // shrank under us: start over
            file.set_len(0)?;
            file.seek(SeekFrom::Start(0))?;
            hasher = Sha256::new();
            existing = 0;
        }
    }
    file.seek(SeekFrom::Start(existing))?;
    let mut written = existing;
    tally.done += existing;

    if written < size {
        let mut request = agent.get(url);
        if written > 0 {
            request = request.header("Range", format!("bytes={written}-"));
        }
        let response = request.call().map_err(network_error)?;
        let status = response.status().as_u16();
        match status {
            206 => {}
            200 if written > 0 => {
                // The server ignored the range: start over.
                tally.done -= written;
                written = 0;
                file.set_len(0)?;
                file.seek(SeekFrom::Start(0))?;
                hasher = Sha256::new();
            }
            200 => {}
            416 => {
                // the partial file does not fit the server's file any more: start clean
                drop(file); // Windows cannot delete an open file
                let _ = std::fs::remove_file(part);
                return Err(InstallError::Network("the partial download no longer matches".into()));
            }
            408 | 429 | 500..=599 => return Err(InstallError::Network(format!("server answered {status}"))),
            other => return Err(InstallError::Http(format!("HTTP {other}"))),
        }
        // A helper thread does the blocking reads, so a dead connection can neither hang the
        // download nor ignore Cancel: no bytes for STALL means "retry and resume".
        // Never accept more than the file should still hold (a captive-portal page must not fill the disk).
        let mut reader = response.into_body().into_reader().take(size - written + 1);
        // Buffers travel reader -> writer -> back, so the download allocates a few chunks, not one per read.
        let (tx, rx) = std::sync::mpsc::channel::<std::io::Result<(Vec<u8>, usize)>>();
        let (free_tx, free_rx) = std::sync::mpsc::channel::<Vec<u8>>();
        for _ in 0..4 {
            let _ = free_tx.send(vec![0u8; CHUNK]);
        }
        std::thread::spawn(move || {
            while let Ok(mut buf) = free_rx.recv() {
                match reader.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        if tx.send(Ok((buf, n))).is_err() {
                            break;
                        }
                    }
                    Err(e) => {
                        let _ = tx.send(Err(e));
                        break;
                    }
                }
            }
        });
        let mut last_report = Instant::now() - Duration::from_secs(1);
        let mut last_data = Instant::now();
        loop {
            if cancel.is_cancelled() {
                file.flush()?;
                return Err(InstallError::Cancelled);
            }
            let (buf, n) = match rx.recv_timeout(Duration::from_millis(200)) {
                Ok(Ok(chunk)) => chunk,
                Ok(Err(e)) => return Err(InstallError::Network(format!("the connection broke ({e}). Check your connection"))),
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) if last_data.elapsed() < STALL => continue,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                    return Err(InstallError::Network("the connection stopped sending data".into()))
                }
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
            };
            last_data = Instant::now();
            file.write_all(&buf[..n])?;
            hasher.update(&buf[..n]);
            let _ = free_tx.send(buf);
            written += n as u64;
            tally.done += n as u64;
            tally.session += n as u64;
            if last_report.elapsed() >= Duration::from_millis(150) {
                last_report = Instant::now();
                tally.report(total, "Downloading", on_progress);
            }
        }
        file.flush()?;
        file.sync_all()?;
    }
    tally.report(total, "Verifying", on_progress);
    if written < size {
        return Err(InstallError::Network("the connection ended early".into()));
    }
    if written > size || hex(&hasher.finalize()) != sha256 {
        drop(file); // Windows cannot delete an open file
        let _ = std::fs::remove_file(part);
        return Err(InstallError::Checksum(part.file_name().map(|n| n.to_string_lossy().replace(".part", "")).unwrap_or_default()));
    }
    Ok(())
}

/// Extracts the wanted files from the archive, verifying each before it gets its real name.
fn unpack(archive: &Path, dir: &Path, files: &[FileSpec], cancel: &Cancel) -> Result<(), InstallError> {
    let reader = bzip2::read::BzDecoder::new(std::fs::File::open(archive)?);
    let mut tar = tar::Archive::new(reader);
    let mut remaining: Vec<&FileSpec> = files.iter().collect();
    for entry in tar.entries()? {
        if cancel.is_cancelled() {
            return Err(InstallError::Cancelled);
        }
        let mut entry = entry?;
        let path = entry.path()?.to_string_lossy().trim_start_matches("./").to_string();
        let Some(index) = remaining.iter().position(|f| f.path == path) else { continue };
        let spec = remaining.swap_remove(index);
        let dest = dir.join(spec.path);
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let part = part_path(&dest);
        let mut out = std::fs::File::create(&part)?;
        let mut hasher = Sha256::new();
        let mut buf = vec![0u8; CHUNK];
        loop {
            if cancel.is_cancelled() {
                drop(out);
                let _ = std::fs::remove_file(&part);
                return Err(InstallError::Cancelled);
            }
            let n = entry.read(&mut buf)?;
            if n == 0 {
                break;
            }
            out.write_all(&buf[..n])?;
            hasher.update(&buf[..n]);
        }
        out.flush()?;
        out.sync_all()?;
        if hex(&hasher.finalize()) != spec.sha256 {
            let _ = std::fs::remove_file(&part);
            return Err(InstallError::Checksum(spec.path.to_string()));
        }
        std::fs::rename(part, dest)?;
    }
    if let Some(missing) = remaining.first() {
        return Err(InstallError::Io(format!("the archive is missing {}", missing.path)));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;
    use std::sync::Mutex;

    /// What the test server does with one request (the last entry of a script repeats).
    #[derive(Clone, Copy, Debug)]
    enum Mode {
        /// Honour Range.
        Normal,
        /// Honour Range but close the connection after this many body bytes.
        Cut(usize),
        /// Send this many body bytes, then hold the connection open without sending more.
        Stall(usize),
        /// Answer 200 with the whole body even when a Range was asked.
        IgnoreRange,
        /// Answer with a bare status (404, 416, 503 ...).
        Status(u16),
        /// Send this many extra bytes after the real body.
        Oversize(usize),
    }

    struct Server {
        url: String,
        /// The Range start of every request (0 when none was sent).
        ranges: Arc<Mutex<Vec<usize>>>,
    }

    fn serve(body: Vec<u8>, script: Vec<Mode>) -> Server {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/file", listener.local_addr().unwrap());
        let ranges = Arc::new(Mutex::new(Vec::new()));
        let log = ranges.clone();
        std::thread::spawn(move || {
            for (n, stream) in listener.incoming().enumerate() {
                let mut stream = stream.unwrap();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut start = 0usize;
                loop {
                    let mut line = String::new();
                    if reader.read_line(&mut line).unwrap() == 0 || line == "\r\n" {
                        break;
                    }
                    if let Some(range) = line.to_ascii_lowercase().strip_prefix("range: bytes=") {
                        start = range.trim().trim_end_matches('-').parse().unwrap();
                    }
                }
                log.lock().unwrap().push(start);
                let mode = script[n.min(script.len() - 1)];
                if let Mode::Status(code) = mode {
                    let _ = stream.write_all(format!("HTTP/1.1 {code} X\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").as_bytes());
                    continue;
                }
                let start = if matches!(mode, Mode::IgnoreRange) { 0 } else { start };
                let mut slice = body[start..].to_vec();
                if let Mode::Oversize(extra) = mode {
                    slice.extend(std::iter::repeat_n(b'x', extra));
                }
                let (status, extra) = if start > 0 {
                    ("206 Partial Content", format!("Content-Range: bytes {start}-{}/{}\r\n", body.len() - 1, body.len()))
                } else {
                    ("200 OK", String::new())
                };
                let head = format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\n{extra}Connection: close\r\n\r\n", slice.len());
                let _ = stream.write_all(head.as_bytes());
                match mode {
                    Mode::Cut(at) => drop(stream.write_all(&slice[..at.min(slice.len())])),
                    Mode::Stall(at) => {
                        let _ = stream.write_all(&slice[..at.min(slice.len())]);
                        let _ = stream.flush();
                        std::thread::sleep(Duration::from_millis(2500)); // longer than the test STALL
                    }
                    _ => drop(stream.write_all(&slice)),
                }
            }
        });
        Server { url, ranges }
    }

    fn digest(bytes: &[u8]) -> String {
        hex(&Sha256::digest(bytes))
    }

    fn data() -> Vec<u8> {
        (0..700_000u32).map(|i| (i % 251) as u8).collect()
    }

    fn run(url: &str, dest: &Path, body: &[u8], cancel: &Cancel) -> Result<(), InstallError> {
        run_with(url, dest, body, &digest(body), cancel, &mut |_| {}).map(|_| ())
    }

    fn run_with(url: &str, dest: &Path, body: &[u8], sha: &str, cancel: &Cancel, on: &mut dyn FnMut(Progress)) -> Result<Tally, InstallError> {
        let mut tally = Tally::default();
        let size = body.len() as u64;
        fetch_verified(&agent(), url, dest, size, sha, cancel, &mut tally, size, on)?;
        Ok(tally)
    }

    fn setup(body: &[u8], script: Vec<Mode>) -> (Server, tempfile::TempDir, PathBuf) {
        let server = serve(body.to_vec(), script);
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("m/file.bin");
        (server, dir, dest)
    }

    #[test]
    fn downloads_and_verifies() {
        let body = data();
        let (server, _dir, dest) = setup(&body, vec![Mode::Normal]);
        run(&server.url, &dest, &body, &Cancel::default()).unwrap();
        assert_eq!(std::fs::read(&dest).unwrap(), body);
        assert!(!part_path(&dest).exists());
    }

    #[test]
    fn an_interrupted_download_resumes_and_progress_ends_at_the_size() {
        let body = data();
        let (server, _dir, dest) = setup(&body, vec![Mode::Cut(300_000), Mode::Normal]);
        let mut last = None;
        let tally = run_with(&server.url, &dest, &body, &digest(&body), &Cancel::default(), &mut |p| last = Some((p.done, p.total, p.phase))).unwrap();
        assert_eq!(std::fs::read(&dest).unwrap(), body);
        // the second request resumed where the first stopped
        let ranges = server.ranges.lock().unwrap().clone();
        assert_eq!(ranges.len(), 2);
        assert!(ranges[1] > 0 && ranges[1] <= 300_000, "{ranges:?}");
        let size = body.len() as u64;
        assert_eq!(last, Some((size, size, "Verifying")));
        assert_eq!(tally.done, size);
        assert_eq!(tally.session, size, "the session counts each fetched byte once, resumed bytes never");
    }

    #[test]
    fn a_resumed_file_counts_only_new_bytes_as_session() {
        let body = data();
        let (server, _dir, dest) = setup(&body, vec![Mode::Normal]);
        std::fs::create_dir_all(dest.parent().unwrap()).unwrap();
        std::fs::write(part_path(&dest), &body[..400_000]).unwrap();
        let tally = run_with(&server.url, &dest, &body, &digest(&body), &Cancel::default(), &mut |_| {}).unwrap();
        assert_eq!(tally.session, 300_000);
        assert_eq!(tally.done, 700_000);
        assert_eq!(server.ranges.lock().unwrap().as_slice(), &[400_000]);
    }

    #[test]
    fn a_wrong_checksum_is_discarded_never_installed() {
        let body = data();
        let (server, _dir, dest) = setup(&body, vec![Mode::Normal]);
        let err = run_with(&server.url, &dest, &body, &digest(b"something else"), &Cancel::default(), &mut |_| {}).map(|_| ()).unwrap_err();
        assert!(matches!(err, InstallError::Checksum(_)), "{err:?}");
        assert!(!dest.exists() && !part_path(&dest).exists());
    }

    #[test]
    fn a_server_that_ignores_range_restarts_cleanly() {
        let body = data();
        let (server, _dir, dest) = setup(&body, vec![Mode::IgnoreRange]);
        std::fs::create_dir_all(dest.parent().unwrap()).unwrap();
        std::fs::write(part_path(&dest), &body[..100_000]).unwrap();
        let tally = run_with(&server.url, &dest, &body, &digest(&body), &Cancel::default(), &mut |_| {}).unwrap();
        assert_eq!(std::fs::read(&dest).unwrap(), body);
        assert_eq!(tally.done, body.len() as u64);
    }

    #[test]
    fn a_416_drops_the_stale_partial_and_retries_from_zero() {
        let body = data();
        let (server, _dir, dest) = setup(&body, vec![Mode::Status(416), Mode::Normal]);
        std::fs::create_dir_all(dest.parent().unwrap()).unwrap();
        std::fs::write(part_path(&dest), vec![9u8; 50_000]).unwrap(); // not a prefix of the real file
        run(&server.url, &dest, &body, &Cancel::default()).unwrap();
        assert_eq!(std::fs::read(&dest).unwrap(), body);
        assert_eq!(server.ranges.lock().unwrap().as_slice(), &[50_000, 0]);
    }

    #[test]
    fn a_404_fails_at_once_without_retrying() {
        let body = data();
        let (server, _dir, dest) = setup(&body, vec![Mode::Status(404)]);
        let err = run(&server.url, &dest, &body, &Cancel::default()).unwrap_err();
        assert!(matches!(err, InstallError::Http(_)), "{err:?}");
        assert_eq!(server.ranges.lock().unwrap().len(), 1);
        assert!(!dest.exists());
    }

    #[test]
    fn a_stalled_connection_is_dropped_and_resumed() {
        let body = data();
        let (server, _dir, dest) = setup(&body, vec![Mode::Stall(200_000), Mode::Normal]);
        run(&server.url, &dest, &body, &Cancel::default()).unwrap();
        assert_eq!(std::fs::read(&dest).unwrap(), body);
        assert!(server.ranges.lock().unwrap()[1] > 0, "the retry resumed");
    }

    #[test]
    fn an_oversized_body_is_refused_and_discarded() {
        let body = data();
        let (server, _dir, dest) = setup(&body, vec![Mode::Oversize(5_000)]);
        let err = run(&server.url, &dest, &body, &Cancel::default()).unwrap_err();
        assert!(matches!(err, InstallError::Checksum(_)), "{err:?}");
        assert!(!dest.exists() && !part_path(&dest).exists());
    }

    #[test]
    fn cancel_before_starting_does_nothing() {
        let body = data();
        let (server, _dir, dest) = setup(&body, vec![Mode::Normal]);
        let cancel = Cancel::default();
        cancel.cancel();
        assert_eq!(run(&server.url, &dest, &body, &cancel).unwrap_err(), InstallError::Cancelled);
        assert!(!dest.exists());
    }

    #[test]
    fn cancel_mid_stream_keeps_the_partial_file_for_later() {
        let body = data();
        let (server, _dir, dest) = setup(&body, vec![Mode::Normal]);
        let cancel = Cancel::default();
        let c = cancel.clone();
        let err = run_with(&server.url, &dest, &body, &digest(&body), &cancel, &mut |_| c.cancel()).map(|_| ()).unwrap_err();
        assert_eq!(err, InstallError::Cancelled);
        assert!(!dest.exists());
        let kept = std::fs::metadata(part_path(&dest)).unwrap().len();
        assert!(kept > 0 && kept < body.len() as u64, "{kept}");
        // and a later run finishes from there
        run(&server.url, &dest, &body, &Cancel::default()).unwrap();
        assert_eq!(std::fs::read(&dest).unwrap(), body);
    }

    #[test]
    fn a_locked_part_file_is_not_touched_by_a_second_downloader() {
        let body = data();
        let (server, _dir, dest) = setup(&body, vec![Mode::Normal]);
        std::fs::create_dir_all(dest.parent().unwrap()).unwrap();
        let held = std::fs::OpenOptions::new().write(true).create(true).truncate(false).open(part_path(&dest)).unwrap();
        held.lock().unwrap();
        let err = run(&server.url, &dest, &body, &Cancel::default()).unwrap_err();
        assert!(matches!(err, InstallError::Io(ref e) if e.contains("already being downloaded")), "{err:?}");
        assert!(server.ranges.lock().unwrap().is_empty(), "no request while another window owns the file");
        assert_eq!(std::fs::metadata(part_path(&dest)).unwrap().len(), 0);
    }

    #[test]
    fn network_errors_only_blame_the_connection_when_it_is() {
        let text = |e: ureq::Error| InstallError::Network(match network_error(e) {
            InstallError::Network(t) => t,
            _ => unreachable!(),
        });
        assert!(text(ureq::Error::HostNotFound).to_string().contains("Check your connection"));
        assert!(!text(ureq::Error::BadUri("x".into())).to_string().contains("Check your connection"));
        assert!(!InstallError::Network("server answered 503".into()).to_string().contains("Check your connection"));
    }

    #[test]
    fn windows_verbatim_prefix_is_stripped() {
        assert_eq!(strip_verbatim(Path::new(r"\\?\C:\Users\me\models")), PathBuf::from(r"C:\Users\me\models"));
        assert_eq!(strip_verbatim(Path::new("/home/me")), PathBuf::from("/home/me"));
    }

    // ---- archives ----

    fn archive_of(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut tar = tar::Builder::new(Vec::new());
        for (path, bytes) in entries {
            let mut header = tar::Header::new_gnu();
            header.set_size(bytes.len() as u64);
            header.set_mode(0o644);
            header.set_cksum();
            tar.append_data(&mut header, path, *bytes).unwrap();
        }
        let tar = tar.into_inner().unwrap();
        let mut enc = bzip2::write::BzEncoder::new(Vec::new(), bzip2::Compression::fast());
        enc.write_all(&tar).unwrap();
        enc.finish().unwrap()
    }

    fn spec(path: &'static str, bytes: &[u8]) -> FileSpec {
        FileSpec { path, url: "", size: bytes.len() as u64, sha256: Box::leak(digest(bytes).into_boxed_str()) }
    }

    #[test]
    fn unpack_extracts_the_wanted_files_and_ignores_the_rest() {
        let (a, b) = (vec![1u8; 5000], b"tokens".to_vec());
        let tarball = archive_of(&[("pack/a.bin", &a), ("pack/extra.md", b"ignored"), ("./pack/b.txt", &b)]);
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("x.tar.bz2");
        std::fs::write(&archive, tarball).unwrap();
        let specs = [spec("pack/a.bin", &a), spec("pack/b.txt", &b)];
        unpack(&archive, dir.path(), &specs, &Cancel::default()).unwrap();
        assert_eq!(std::fs::read(dir.path().join("pack/a.bin")).unwrap(), a);
        assert_eq!(std::fs::read(dir.path().join("pack/b.txt")).unwrap(), b);
        assert!(!dir.path().join("pack/extra.md").exists() && !dir.path().join("pack/a.bin.part").exists());
    }

    #[test]
    fn unpack_reports_a_missing_entry() {
        let a = vec![1u8; 100];
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("x.tar.bz2");
        std::fs::write(&archive, archive_of(&[("pack/a.bin", &a)])).unwrap();
        let specs = [spec("pack/a.bin", &a), spec("pack/gone.bin", b"zz")];
        let err = unpack(&archive, dir.path(), &specs, &Cancel::default()).unwrap_err();
        assert!(matches!(err, InstallError::Io(ref e) if e.contains("pack/gone.bin")), "{err:?}");
    }

    #[test]
    fn unpack_rejects_a_checksum_mismatch_and_leaves_nothing_behind() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("x.tar.bz2");
        std::fs::write(&archive, archive_of(&[("pack/a.bin", &[1u8; 100])])).unwrap();
        let mut bad = spec("pack/a.bin", &[1u8; 100]);
        bad.sha256 = Box::leak(digest(b"other").into_boxed_str());
        let err = unpack(&archive, dir.path(), &[bad], &Cancel::default()).unwrap_err();
        assert!(matches!(err, InstallError::Checksum(_)), "{err:?}");
        assert!(!dir.path().join("pack/a.bin").exists() && !dir.path().join("pack/a.bin.part").exists());
    }

    #[test]
    fn install_downloads_an_archive_unpacks_it_and_reports_real_totals() {
        let (a, b) = (vec![3u8; 40_000], b"tok".to_vec());
        let tarball = archive_of(&[("pack/a.bin", &a), ("pack/b.txt", &b)]);
        let server = serve(tarball.clone(), vec![Mode::Cut(100), Mode::Normal]);
        let files: &'static [FileSpec] = Box::leak(Box::new([spec("pack/a.bin", &a), spec("pack/b.txt", &b)]));
        let model = Model {
            id: "test-archive",
            name: "t",
            maker: "t",
            kind: crate::Kind::Speech,
            summary: "",
            detail: "",
            ram_mb: 1,
            license: "MIT",
            credit: "",
            source: Source::Archive {
                url: Box::leak(server.url.clone().into_boxed_str()),
                size: tarball.len() as u64,
                sha256: Box::leak(digest(&tarball).into_boxed_str()),
                files,
            },
            optional: true,
            languages: "",
            note: "",
            engine_ready: true,
            experimental: false,
        };
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(model.missing_bytes(dir.path()), tarball.len() as u64);
        let mut seen = Vec::new();
        install(dir.path(), &model, &Cancel::default(), &mut |p| seen.push((p.done, p.total, p.phase))).unwrap();
        assert_eq!(std::fs::read(dir.path().join("pack/a.bin")).unwrap(), a);
        assert!(!dir.path().join(".downloads/test-archive.tar.bz2").exists(), "the archive is removed once unpacked");
        let total = tarball.len() as u64;
        assert!(seen.iter().all(|(d, t, _)| *t == total && *d <= total), "{seen:?}");
        assert_eq!(seen.last().unwrap(), &(total, total, "Unpacking"));
        assert_eq!(model.missing_bytes(dir.path()), 0);
    }

    /// Network check of the whole catalogue; run with `cargo test -p voicio-models -- --ignored`.
    /// Every URL must answer, with the catalogued size and (for large files) SHA-256 as its etag.
    #[test]
    #[ignore = "needs the network"]
    fn every_catalog_url_matches_its_size_and_checksum() {
        let plain = |follow: bool| -> ureq::Agent {
            ureq::Agent::config_builder().http_status_as_error(false).max_redirects(if follow { 10 } else { 0 }).timeout_global(Some(Duration::from_secs(60))).build().into()
        };
        let mut problems = Vec::new();
        for model in crate::CATALOG {
            let items: Vec<(String, &str, u64, &str)> = match &model.source {
                Source::Files(files) => files.iter().map(|f| (f.path.to_string(), f.url, f.size, f.sha256)).collect(),
                Source::Archive { url, size, sha256, .. } => vec![(format!("{} archive", model.id), *url, *size, *sha256)],
            };
            for (name, url, size, sha) in items {
                let hf = url.starts_with("https://huggingface.co/");
                if hf && url.contains("/resolve/main/") {
                    problems.push(format!("{name}: not pinned to a commit"));
                }
                let response = match plain(!hf).head(url).call() {
                    Ok(r) => r,
                    Err(e) => {
                        problems.push(format!("{name}: {e}"));
                        continue;
                    }
                };
                let header = |h: &str| response.headers().get(h).and_then(|v| v.to_str().ok()).map(|v| v.trim_matches('"').to_string());
                let status = response.status().as_u16();
                let (got_size, etag) = if hf { (header("x-linked-size"), header("x-linked-etag")) } else { (header("content-length"), None) };
                if !(status == 200 || (hf && matches!(status, 302 | 307))) {
                    problems.push(format!("{name}: HTTP {status}"));
                }
                if got_size.as_deref() != Some(&size.to_string()) {
                    problems.push(format!("{name}: size {got_size:?}, catalog {size}"));
                }
                // LFS files carry their SHA-256 as the etag; small git files carry a SHA-1 blob id, so size only
                if let Some(etag) = etag.filter(|e| e.len() == 64) {
                    if etag != sha {
                        problems.push(format!("{name}: sha256 {etag}, catalog {sha}"));
                    }
                }
            }
        }
        assert!(problems.is_empty(), "{}", problems.join("\n"));
    }
}
