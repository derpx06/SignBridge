//! Audio capture: the default microphone via cpal (ALSA/PipeWire/PulseAudio on Linux, WASAPI on
//! Windows, CoreAudio on macOS), or a WAV file at real-time pace for headless tests. The stream
//! exists only while dictating, so the OS microphone indicator is honest.

use crate::agent::Msg;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::time::Duration;

pub enum Capture {
    Mic(#[allow(dead_code)] Stream),
    /// A `parec` process reading one named PipeWire/Pulse input.
    Source(std::process::Child),
    File(Arc<AtomicBool>),
}

impl Drop for Capture {
    fn drop(&mut self) {
        match self {
            Capture::File(stop) => stop.store(true, Ordering::Relaxed),
            Capture::Source(child) => {
                let _ = child.kill();
                let _ = child.wait();
            }
            Capture::Mic(_) => {}
        }
    }
}

/// Starts capture; mono f32 chunks arrive as `Msg::Audio(generation, ..)`. Returns the sample rate.
pub fn open(input_wav: Option<&Path>, generation: u64, tx: Sender<Msg>) -> Result<(Capture, u32), String> {
    match input_wav {
        Some(path) => open_file(path, generation, tx),
        None => open_mic(generation, tx),
    }
}

/// ALSA lists every plugin PCM (rate converters, null sinks, ...): offer one entry per sound card.
fn real(d: &cpal::DeviceDescription) -> bool {
    !cfg!(target_os = "linux") || d.driver().is_some_and(|p| p.starts_with("sysdefault:"))
}

/// One PipeWire/PulseAudio input: the name shown to the user and the node that captures it.
#[derive(Debug, PartialEq)]
struct Source {
    description: String,
    node: String,
}

/// Parses `pactl --format=json list sources`, skipping the "monitor" of each speaker output.
fn parse_sources(json: &str) -> Vec<Source> {
    let Ok(serde_json::Value::Array(items)) = serde_json::from_str::<serde_json::Value>(json) else { return Vec::new() };
    items
        .iter()
        .filter_map(|s| {
            let node = s["name"].as_str()?;
            let description = s["description"].as_str().filter(|d| !d.is_empty()).unwrap_or(node);
            (!node.ends_with(".monitor")).then(|| Source { description: description.into(), node: node.into() })
        })
        .collect()
}

/// Runs `pactl` with a one-second limit (a hung sound server must not freeze the agent).
fn pactl(args: &[&str]) -> Option<String> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    let mut child = std::process::Command::new("pactl")
        .args(args)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .ok()?;
    let mut out = child.stdout.take();
    let reader = std::thread::spawn(move || {
        let mut text = String::new();
        if let Some(out) = out.as_mut() {
            let _ = std::io::Read::read_to_string(out, &mut text);
        }
        text
    });
    let deadline = std::time::Instant::now() + Duration::from_secs(1);
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => return reader.join().ok(),
            Ok(Some(_)) | Err(_) => return None,
            Ok(None) if std::time::Instant::now() > deadline => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(10)),
        }
    }
}

/// Every real input of the sound server (Bluetooth, USB, built-in); empty off Linux or without `pactl`.
fn sources() -> Vec<Source> {
    pactl(&["--format=json", "list", "sources"]).map(|json| parse_sources(&json)).unwrap_or_default()
}

/// Names of the input devices, for the microphone choice in the app window.
pub fn input_names() -> Vec<String> {
    let found = sources();
    if !found.is_empty() {
        let mut names: Vec<String> = found.into_iter().map(|s| s.description).collect();
        names.dedup();
        return names;
    }
    let Ok(devices) = cpal::default_host().input_devices() else { return Vec::new() };
    let mut names: Vec<String> = devices.filter_map(|d| d.description().ok().filter(real).map(|d| d.name().to_string())).collect();
    names.dedup();
    names
}

/// The sound-server input to record from when the user picked one in Settings. `None` (the default,
/// and also an old choice that no longer exists) means plain system default: Voicio then does exactly
/// what any other app does and changes nothing in the system's audio. Needs `pactl` and `parec`.
pub fn source_target(name: &str) -> Option<String> {
    if name.is_empty() || !cfg!(target_os = "linux") || !have("parec") {
        return None;
    }
    sources().into_iter().find(|s| s.description == name).map(|s| s.node)
}

/// True when the user chose a specific microphone that is not connected right now.
pub fn chosen_missing(name: &str) -> bool {
    !name.is_empty() && cfg!(target_os = "linux") && { let found = sources(); !found.is_empty() && !found.iter().any(|s| s.description == name) }
}

fn have(program: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(program).is_file()))
}

/// Starts `parec` on `node` (mono, 16 kHz, f32) and feeds its audio to `sink`; `on_lost` runs once
/// if the stream ends by itself (device unplugged, server gone).
pub fn open_source(
    node: &str,
    mut sink: impl FnMut(Vec<f32>) + Send + 'static,
    on_lost: impl FnOnce(String) + Send + 'static,
) -> Result<std::process::Child, String> {
    let mut child = std::process::Command::new("parec")
        .args(["--device", node, "--rate=16000", "--channels=1", "--format=float32le", "--latency-msec=40", "--client-name=Voicio", "--stream-name=Dictation"])
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| format!("microphone: {e}"))?;
    let mut out = child.stdout.take().ok_or("microphone: no audio pipe")?;
    std::thread::spawn(move || {
        let mut buf = [0u8; 3200]; // 50 ms
        let mut carry: Vec<u8> = Vec::new();
        loop {
            match std::io::Read::read(&mut out, &mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    carry.extend_from_slice(&buf[..n]);
                    let whole = carry.len() / 4 * 4;
                    let samples: Vec<f32> = carry[..whole].chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
                    carry.drain(..whole);
                    sink(samples);
                }
            }
        }
        on_lost("the microphone stream ended".into());
    });
    Ok(child)
}

/// The system default input through cpal (PipeWire/ALSA/WASAPI/CoreAudio), or a named card where there is
/// no sound server to ask.
pub fn input_device(name: &str) -> Option<cpal::Device> {
    let host = cpal::default_host();
    let chosen = (!name.is_empty() && sources().is_empty())
        .then(|| host.input_devices().ok()?.find(|d| d.description().is_ok_and(|x| real(&x) && x.name() == name)))
        .flatten();
    chosen.or_else(|| host.default_input_device())
}

fn open_mic(generation: u64, tx: Sender<Msg>) -> Result<(Capture, u32), String> {
    let wanted = crate::config::Config::load().input_device;
    if let Some(node) = source_target(&wanted) {
        let (data, lost) = (tx.clone(), tx.clone());
        let child = open_source(
            &node,
            move |chunk| {
                let _ = data.send(Msg::Audio(generation, chunk));
            },
            move |why| {
                let _ = lost.send(Msg::MicLost(generation, why));
            },
        )?;
        return Ok((Capture::Source(child), 16_000));
    }
    let device = input_device(&wanted).ok_or("no microphone found")?;
    let supported = device.default_input_config().map_err(|e| format!("microphone: {e}"))?;
    stream(&device, supported, generation, tx)
}

/// What the computer is playing (the other side of a call), for meeting notes. Linux: the default
/// output's PipeWire/PulseAudio monitor through `parec`. Windows (WASAPI) and macOS 14.6+ (Core Audio
/// tap): cpal's loopback, an input stream opened on the default output device.
pub fn open_system(wav: Option<&Path>, generation: u64, tx: Sender<Msg>) -> Result<(Capture, u32), String> {
    if let Some(path) = wav {
        return open_file(path, generation, tx);
    }
    if cfg!(target_os = "linux") {
        if !have("parec") {
            return Err("system audio needs PipeWire or PulseAudio (the parec tool)".into());
        }
        let (data, lost) = (tx.clone(), tx);
        let child = open_source(
            "@DEFAULT_MONITOR@",
            move |chunk| {
                let _ = data.send(Msg::Audio(generation, chunk));
            },
            move |why| {
                let _ = lost.send(Msg::MicLost(generation, why));
            },
        )?;
        return Ok((Capture::Source(child), 16_000));
    }
    let device = cpal::default_host().default_output_device().ok_or("no speaker output found")?;
    let supported = device.default_output_config().map_err(|e| format!("system audio: {e}"))?;
    stream(&device, supported, generation, tx).map_err(|e| format!("system audio needs macOS 14.6 or later, or Windows: {e}"))
}

/// Opens a mono f32 input stream on `device` (a microphone, or an output device for loopback).
fn stream(device: &cpal::Device, supported: cpal::SupportedStreamConfig, generation: u64, tx: Sender<Msg>) -> Result<(Capture, u32), String> {
    let channels = supported.channels().max(1) as usize;
    let rate = supported.sample_rate();
    let config = supported.config();
    let lost = tx.clone();
    let on_error = move |e: cpal::Error| {
        eprintln!("voicio: microphone stream: {e}");
        let _ = lost.send(Msg::MicLost(generation, e.to_string()));
    };
    let sink = move |chunk: Vec<f32>| {
        let _ = tx.send(Msg::Audio(generation, chunk));
    };
    let stream = match supported.sample_format() {
        SampleFormat::F32 => device.build_input_stream(config, mono(channels, sink, |s: f32| s), on_error, None),
        SampleFormat::I16 => {
            device.build_input_stream(config, mono(channels, sink, |s: i16| s as f32 / 32768.0), on_error, None)
        }
        SampleFormat::I32 => device.build_input_stream(
            config,
            mono(channels, sink, |s: i32| s as f32 / 2_147_483_648.0),
            on_error,
            None,
        ),
        SampleFormat::U16 => device.build_input_stream(
            config,
            mono(channels, sink, |s: u16| (s as f32 - 32768.0) / 32768.0),
            on_error,
            None,
        ),
        other => return Err(format!("unsupported microphone sample format {other:?}")),
    }
    .map_err(|e| format!("microphone: {e}"))?;
    stream.play().map_err(|e| format!("microphone: {e}"))?;
    Ok((Capture::Mic(stream), rate))
}

/// Downmixes interleaved frames to mono f32.
fn mono<T: Copy>(
    channels: usize,
    mut sink: impl FnMut(Vec<f32>) + Send + 'static,
    convert: impl Fn(T) -> f32 + Send + 'static,
) -> impl FnMut(&[T], &cpal::InputCallbackInfo) + Send + 'static {
    move |data: &[T], _| {
        let frames = data
            .chunks_exact(channels)
            .map(|frame| frame.iter().map(|&s| convert(s)).sum::<f32>() / channels as f32);
        sink(frames.collect());
    }
}

/// 16-bit PCM WAV played at real time (test hook for headless runs).
fn open_file(path: &Path, generation: u64, tx: Sender<Msg>) -> Result<(Capture, u32), String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let (rate, channels, pcm) = parse_wav(&bytes).ok_or(format!("{}: not a 16-bit PCM WAV", path.display()))?;
    let samples: Vec<f32> = pcm
        .chunks_exact(2 * channels)
        .map(|frame| {
            frame.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0).sum::<f32>()
                / channels as f32
        })
        .collect();
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    std::thread::spawn(move || {
        for chunk in samples.chunks(rate as usize / 10) {
            if flag.load(Ordering::Relaxed) || tx.send(Msg::Audio(generation, chunk.to_vec())).is_err() {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    });
    Ok((Capture::File(stop), rate))
}

/// Minimal RIFF reader: (sample rate, channels, PCM bytes) for 16-bit PCM.
fn parse_wav(bytes: &[u8]) -> Option<(u32, usize, &[u8])> {
    if bytes.get(0..4)? != b"RIFF" || bytes.get(8..12)? != b"WAVE" {
        return None;
    }
    let (mut pos, mut format) = (12, None);
    while pos + 8 <= bytes.len() {
        let id = &bytes[pos..pos + 4];
        let size = u32::from_le_bytes(bytes[pos + 4..pos + 8].try_into().ok()?) as usize;
        let body = bytes.get(pos + 8..(pos + 8 + size).min(bytes.len()))?;
        match id {
            b"fmt " if body.len() >= 16 => {
                let tag = u16::from_le_bytes([body[0], body[1]]);
                let channels = u16::from_le_bytes([body[2], body[3]]) as usize;
                let rate = u32::from_le_bytes(body[4..8].try_into().ok()?);
                let bits = u16::from_le_bytes([body[14], body[15]]);
                if tag != 1 || bits != 16 || channels == 0 {
                    return None;
                }
                format = Some((rate, channels));
            }
            b"data" => return format.map(|(rate, channels)| (rate, channels, body)),
            _ => {}
        }
        pos += 8 + size + (size & 1);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sources_skip_monitors_and_use_descriptions() {
        let json = r#"[{"name":"alsa_output.x.monitor","description":"Monitor of Speakers"},
            {"name":"alsa_input.pci","description":"Built-in Audio"},
            {"name":"bluez_input.18:5C","description":"Buds"},{"name":"usb_mic","description":""}]"#;
        let s = parse_sources(json);
        assert_eq!(s.len(), 3);
        assert_eq!(s[1], Source { description: "Buds".into(), node: "bluez_input.18:5C".into() });
        assert_eq!(s[2].description, "usb_mic");
        assert!(parse_sources("not json").is_empty());
    }
}
