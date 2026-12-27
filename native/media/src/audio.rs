//! The microphone test: how loud it is, and its sound in the speakers if the user asks for that.
use crate::live::{Ear, lock};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Device, ErrorKind, FromSample, SampleFormat, SizedSample, Stream, StreamConfig};
use kit::Result;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::SeqCst};
use std::sync::{Arc, Mutex};

fn text(e: cpal::Error) -> String {
    match e.kind() {
        ErrorKind::PermissionDenied => "Access to the microphone was refused. Check your system's privacy settings.".into(),
        ErrorKind::DeviceBusy => "The microphone is busy. Close it in other programs, such as OBS, and try again.".into(),
        ErrorKind::DeviceNotAvailable | ErrorKind::HostUnavailable => "No microphone was found".into(),
        _ => e.to_string(),
    }
}
/// Whether the stream still runs after this.
fn harmless(e: &cpal::Error) -> bool { matches!(e.kind(), ErrorKind::Xrun | ErrorKind::DeviceChanged | ErrorKind::RealtimeDenied) }

/// Sound on its way from the microphone to the speakers, which may count at another speed.
struct Pipe { wait: VecDeque<f32>, /** Samples of the microphone for one of the speakers. */ step: f64, at: f64, rate: usize, dry: bool }
impl Pipe {
    fn new(from: u32, to: u32) -> Self { Self { wait: VecDeque::new(), step: f64::from(from) / f64::from(to), at: 0.0, rate: from as usize, dry: true } }
    fn put(&mut self, v: f32) {
        self.wait.push_back(v);
        // Never more than 80 ms behind.
        if self.wait.len() > self.rate * 8 / 100 { let extra = self.wait.len() - self.rate / 50; self.wait.drain(..extra); }
    }
    fn take(&mut self) -> f32 {
        // It starts with 20 ms in hand, so that small delays are not heard.
        if self.dry && self.wait.len() < self.rate / 50 { return 0.0; }
        self.dry = self.wait.len() < 2;
        if self.dry { return 0.0; }
        let v = self.wait[0] + (self.wait[1] - self.wait[0]) * self.at as f32;
        self.at += self.step;
        while self.at >= 1.0 { self.at -= 1.0; self.wait.pop_front(); }
        v
    }
}

#[derive(Default)]
struct Shared { peak: AtomicU32, gone: AtomicBool, pipe: Mutex<Option<Pipe>> }
impl Shared {
    /// One sample for each channel. Like a meter in a browser, it hears their average.
    fn hear(&self, data: impl Iterator<Item = f32>, channels: usize) {
        let mut pipe = lock(&self.pipe);
        let (mut peak, mut sum) = (0f32, 0.0);
        for (i, v) in data.enumerate() {
            sum += v;
            if (i + 1) % channels == 0 {
                let v = std::mem::take(&mut sum) / channels as f32;
                peak = peak.max(v.abs());
                if let Some(p) = &mut *pipe { p.put(v); }
            }
        }
        // Positive floats are in the same order as their bits.
        self.peak.fetch_max(peak.to_bits(), SeqCst);
    }
}

pub struct Microphone { _input: Stream, output: Option<Stream>, shared: Arc<Shared>, rate: u32 }

fn input<T: SizedSample>(d: &Device, c: StreamConfig, s: Arc<Shared>) -> std::result::Result<Stream, cpal::Error> where f32: FromSample<T> {
    let (gone, channels) = (s.clone(), usize::from(c.channels));
    d.build_input_stream(c, move |data: &[T], _| s.hear(data.iter().map(|v| cpal::Sample::to_sample::<f32>(*v)), channels), move |e| if !harmless(&e) { gone.gone.store(true, SeqCst); }, None)
}
fn output<T: SizedSample + FromSample<f32>>(d: &Device, c: StreamConfig, s: Arc<Shared>) -> std::result::Result<Stream, cpal::Error> {
    let channels = usize::from(c.channels);
    d.build_output_stream(c, move |data: &mut [T], _| {
        let mut pipe = lock(&s.pipe);
        for all in data.chunks_mut(channels) { all.fill(T::from_sample(pipe.as_mut().map_or(0.0, Pipe::take))); }
    }, |_| {}, None)
}
macro_rules! any { ($make:ident, $format:expr, $($arg:expr),*) => { match $format {
    SampleFormat::F32 => $make::<f32>($($arg),*), SampleFormat::I16 => $make::<i16>($($arg),*), SampleFormat::I32 => $make::<i32>($($arg),*),
    SampleFormat::U16 => $make::<u16>($($arg),*), SampleFormat::U8 => $make::<u8>($($arg),*), SampleFormat::I24 => $make::<cpal::I24>($($arg),*),
    _ => Err(ErrorKind::UnsupportedConfig.into()),
} } }

impl Microphone {
    /// `path` is what the system calls it; empty for the usual one.
    pub fn open(path: &str) -> Result<Self> {
        let host = cpal::default_host();
        let device = if path.is_empty() { host.default_input_device() } else { host.device_by_id(&cpal::DeviceId::new(host.id(), path)) }.ok_or("No microphone was found")?;
        let config = device.default_input_config().map_err(text)?;
        let shared = Arc::new(Shared::default());
        let stream = any!(input, config.sample_format(), &device, config.config(), shared.clone()).map_err(text)?;
        stream.play().map_err(text)?;
        Ok(Self { _input: stream, output: None, shared, rate: config.sample_rate() })
    }
}
impl Ear for Microphone {
    fn peak(&self) -> f32 { f32::from_bits(self.shared.peak.swap(0, SeqCst)) }
    fn listen(&mut self, on: bool) -> Result<()> {
        self.output = None;
        *lock(&self.shared.pipe) = None;
        if !on { return Ok(()); }
        let words = |e: cpal::Error| e.to_string();
        let device = cpal::default_host().default_output_device().ok_or("No speakers were found")?;
        let config = device.default_output_config().map_err(words)?;
        let stream = any!(output, config.sample_format(), &device, config.config(), self.shared.clone()).map_err(words)?;
        *lock(&self.shared.pipe) = Some(Pipe::new(self.rate, config.sample_rate()));
        stream.play().map_err(words)?;
        self.output = Some(stream);
        Ok(())
    }
    fn gone(&self) -> bool { self.shared.gone.load(SeqCst) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_meter_hears_the_loudest_average_of_both_channels() {
        let s = Shared::default();
        s.hear([0.5, 0.1, -0.9, -0.7, 0.0, 0.2].into_iter(), 2);
        s.hear([0.1, 0.1].into_iter(), 2);
        assert!((f32::from_bits(s.peak.load(SeqCst)) - 0.8).abs() < 1e-6);
    }
    #[test]
    fn sound_keeps_its_pitch_between_different_speeds() {
        let mut p = Pipe::new(48000, 44100);
        let wave = |t: f64| (t * 440.0 * std::f64::consts::TAU).sin() as f32;
        let mut out = vec![];
        let mut put = 0;
        for _ in 0..20 {
            for _ in 0..480 { p.put(wave(f64::from(put) / 48000.0)); put += 1; }
            for _ in 0..441 { out.push(p.take()); }
        }
        // The first 10 ms are silent, while it fills up.
        assert!(out[..441].iter().all(|v| *v == 0.0));
        for (i, v) in out[441..].iter().enumerate() { let want = wave(i as f64 / 44100.0); assert!((v - want).abs() < 0.01, "{i}: {v} instead of {want}"); }
    }
    #[test]
    fn it_never_falls_far_behind_and_survives_a_gap() {
        let mut p = Pipe::new(48000, 48000);
        for i in 0..48000 { p.put(i as f32); }
        assert!(p.wait.len() <= 3840 && p.wait.back() == Some(&47999.0));
        assert!(p.take() > 0.0);
        while !p.dry { p.take(); }
        p.put(1.0);
        assert_eq!(p.take(), 0.0);
    }
}
