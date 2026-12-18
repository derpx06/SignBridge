//! Spawns and supervises the `voicio-engine worker` model process.
//!
//! The worker exits on stdin EOF and (Linux) when this thread's process dies, so dropping a
//! `Worker` or crashing the agent never leaves models resident. Unloading = ending the process.

use crate::agent::Msg;
use std::io::{BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{sync_channel, Sender, SyncSender, TrySendError};
use std::time::{Duration, Instant};
use voicio_ipc::{read_frame, write_audio, write_control, Frame, FromWorker, ToWorker};

/// Frames queued for the writer thread (audio chunks are ~20 ms, so this is ~20 s): a worker that
/// stops reading must never block the agent thread, only fill this queue and be declared stalled.
const QUEUE: usize = 1024;

enum Out {
    Control(ToWorker),
    Audio(Vec<f32>),
}

pub struct Worker {
    child: Option<Child>,
    out: Option<SyncSender<Out>>,
    /// The write queue overflowed: the worker is not reading (stopped or hung).
    pub stalled: bool,
    pub generation: u64,
    pub ready: bool,
    pub model: String,
    pub rss_mb: f64,
    pub peak_mb: f64,
}

pub fn locate(configured: Option<&Path>) -> PathBuf {
    if let Some(path) = configured {
        return path.to_path_buf();
    }
    let name = format!("voicio-engine{}", std::env::consts::EXE_SUFFIX);
    std::env::current_exe()
        .ok()
        .map(|exe| exe.with_file_name(&name))
        .filter(|p| p.is_file())
        .unwrap_or_else(|| PathBuf::from(name))
}

impl Worker {
    pub fn spawn(binary: &Path, models_dir: &Path, asr_dir: &str, memory_budget_mb: u32, cpu_mode: &str, language: &str, cleanup: (&str, u32), generation: u64, events: Sender<Msg>) -> std::io::Result<Worker> {
        Self::spawn_with(binary, models_dir, asr_dir, memory_budget_mb, cpu_mode, language, cleanup, generation, events, &[])
    }

    /// `spawn` with extra worker flags (`--meeting` for meeting notes).
    #[allow(clippy::too_many_arguments)]
    pub fn spawn_with(binary: &Path, models_dir: &Path, asr_dir: &str, memory_budget_mb: u32, cpu_mode: &str, language: &str, cleanup: (&str, u32), generation: u64, events: Sender<Msg>, extra: &[String]) -> std::io::Result<Worker> {
        let mut command = Command::new(binary);
        command
            .arg("worker")
            .arg("--models")
            .arg(models_dir)
            .args(["--asr", asr_dir, "--memory-budget", &memory_budget_mb.to_string(), "--cpu-mode", cpu_mode])
            .args(extra)
            .env("VOICIO_PARENT_PID", std::process::id().to_string());
        if !cleanup.0.is_empty() {
            command.args(["--cleanup-file", cleanup.0, "--cleanup-mb", &cleanup.1.to_string()]);
        }
        if !language.is_empty() {
            command.args(["--language", language]);
        }
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .map_err(|e| std::io::Error::new(e.kind(), format!("cannot start {}: {e}", binary.display())))?;
        crate::platform::contain_worker(&child);
        let stdout = child.stdout.take().expect("piped stdout");
        let stdin = child.stdin.take().map(BufWriter::new);
        let (out, queue) = sync_channel::<Out>(QUEUE);
        if let Some(stdin) = stdin {
            // Owns the pipe: blocks in write() when the worker is stopped, ends when the queue closes
            // (stdin EOF = the worker's unconditional exit signal) or the pipe breaks (kill).
            std::thread::Builder::new().name(format!("worker-{generation}-in")).spawn(move || write_loop(stdin, queue))?;
        }
        std::thread::Builder::new().name(format!("worker-{generation}-out")).spawn(move || {
            let mut stdout = BufReader::new(stdout);
            loop {
                match read_frame::<_, FromWorker>(&mut stdout) {
                    Ok(Some(Frame::Control(message))) => {
                        if events.send(Msg::Worker(generation, message)).is_err() {
                            return;
                        }
                    }
                    Ok(Some(Frame::Audio(_))) => {} // the worker never sends audio
                    Ok(None) | Err(_) => {
                        let _ = events.send(Msg::WorkerExited(generation));
                        return;
                    }
                }
            }
        })?;
        Ok(Worker { child: Some(child), out: Some(out), stalled: false, generation, ready: false, model: String::new(), rss_mb: 0.0, peak_mb: 0.0 })
    }

    /// False if the pipe is broken or the queue is full (`stalled`); never blocks.
    pub fn send(&mut self, message: &ToWorker) -> bool {
        self.queue(Out::Control(message.clone()))
    }

    pub fn audio(&mut self, samples: &[f32]) -> bool {
        self.queue(Out::Audio(samples.to_vec()))
    }

    fn queue(&mut self, item: Out) -> bool {
        match self.out.as_ref().map(|o| o.try_send(item)) {
            Some(Ok(())) => true,
            Some(Err(TrySendError::Full(_))) => {
                self.stalled = true;
                false
            }
            _ => false,
        }
    }

    /// Graceful exit, then a hard kill if it does not leave within 2 s.
    pub fn shutdown(mut self) {
        let _ = self.send(&ToWorker::Shutdown);
        self.out = None; // EOF (the writer thread ends and closes the pipe) is the second, unconditional exit signal
        if let Some(mut child) = self.child.take() {
            let deadline = Instant::now() + Duration::from_secs(2);
            while Instant::now() < deadline {
                if let Ok(Some(_)) = child.try_wait() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl Drop for Worker {
    /// Never leave a model process behind (and reap it so no zombie remains).
    fn drop(&mut self) {
        self.out = None;
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

fn write_loop(mut stdin: BufWriter<ChildStdin>, queue: std::sync::mpsc::Receiver<Out>) {
    for item in queue {
        let ok = match item {
            Out::Control(m) => write_control(&mut stdin, &m),
            Out::Audio(a) => write_audio(&mut stdin, &a),
        };
        if ok.is_err() {
            return; // broken pipe: the reader thread reports the exit
        }
    }
    let _ = stdin.flush();
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    /// A worker that SIGSTOPs itself never reads: sending must stay instant and end in `stalled`.
    #[test]
    fn stopped_worker_never_blocks_the_sender() {
        let dir = std::env::temp_dir().join(format!("voicio-stall-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let script = dir.join("fake-worker.sh");
        std::fs::write(&script, "#!/bin/sh\nkill -STOP $$\n").unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        let (tx, _rx) = std::sync::mpsc::channel();
        let mut w = Worker::spawn(&script, &dir, "asr", 100, "auto", "", ("", 0), 1, tx).unwrap();
        std::thread::sleep(Duration::from_millis(300));
        let started = Instant::now();
        let chunk = vec![0.0f32; 16_384]; // 64 KiB: the pipe itself takes only a few of these
        let mut sent = 0;
        while w.audio(&chunk) {
            sent += 1;
            assert!(sent <= QUEUE + 64, "queue never filled");
        }
        assert!(w.stalled);
        assert!(started.elapsed() < Duration::from_secs(5), "sender blocked");
        drop(w); // kills the stopped child; the writer thread ends on the broken pipe
        let _ = std::fs::remove_dir_all(&dir);
    }
}
