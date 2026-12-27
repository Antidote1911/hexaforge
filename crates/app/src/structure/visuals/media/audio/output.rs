use super::*;
use cpal::{
    FromSample, SampleFormat, SizedSample,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use std::{
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
        mpsc,
    },
    time::Instant,
};

// Fractional source position in units of 1/output_rate. The audio callback
// only reads the prepared buffer and writes the device frames.
struct Cursor {
    frames: Vec<[f32; 2]>,
    position: u64,
    input_rate: u64,
    output_rate: u64,
}

impl Cursor {
    fn index(&self) -> usize {
        (self.position / self.output_rate) as usize
    }

    fn fill<T: SizedSample + FromSample<f32>>(&mut self, data: &mut [T], channels: usize) -> usize {
        let mut written = 0;
        for out in data.chunks_exact_mut(channels) {
            let at = self.index();
            let Some([l, r]) = self.frames.get(at).copied() else {
                out.fill(T::EQUILIBRIUM);
                continue;
            };
            let [l2, r2] = self.frames.get(at + 1).copied().unwrap_or([l, r]);
            let t = (self.position % self.output_rate) as f32 / self.output_rate as f32;
            let left = l + (l2 - l) * t;
            let right = r + (r2 - r) * t;
            if channels == 1 {
                out[0] = T::from_sample((left + right) * 0.5);
            } else {
                out[0] = T::from_sample(left);
                out[1] = T::from_sample(right);
                out[2..].fill(T::EQUILIBRIUM);
            }
            self.position += self.input_rate;
            written += 1;
        }
        written
    }
}

fn run<T: SizedSample + FromSample<f32>>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    frames: Vec<[f32; 2]>,
    rate: u32,
    check: &mut dyn FnMut(u64, u64) -> bool,
) -> io::Result<()> {
    let count = frames.len() as u64;
    let channels = config.channels as usize;
    let hz = config.sample_rate as u64;
    if channels == 0 || hz == 0 {
        return Err(io::Error::other(tr(
            "Configuration de sortie audio invalide.",
        )));
    }
    let mut cursor = Cursor {
        frames,
        position: 0,
        input_rate: rate.into(),
        output_rate: hz,
    };
    let position = Arc::new(AtomicU64::default());
    let signal = position.clone();
    let (end, receiver) = mpsc::sync_channel(1);
    let fail = end.clone();
    let stream = device
        .build_output_stream(
            config,
            move |out: &mut [T], info| {
                let n = cursor.fill(out, channels);
                let at = cursor.index() as u64;
                signal.store(at.min(count), Ordering::Relaxed);
                if n > 0 && at >= count {
                    let ts = info.timestamp();
                    let latency = ts.playback.duration_since(ts.callback);
                    let drain =
                        latency.saturating_add(Duration::from_secs_f64(n as f64 / hz as f64));
                    let _ = end.try_send(Ok(drain.min(Duration::from_secs(3))));
                }
            },
            move |e| {
                if !matches!(
                    e.kind(),
                    cpal::ErrorKind::Xrun
                        | cpal::ErrorKind::DeviceChanged
                        | cpal::ErrorKind::RealtimeDenied
                ) {
                    let _ = fail.try_send(Err(io::Error::other(e)));
                }
            },
            None,
        )
        .map_err(io::Error::other)?;
    if !check(0, count) {
        return Err(io::ErrorKind::Interrupted.into());
    }
    stream.play().map_err(io::Error::other)?;
    let start = Instant::now();
    let timeout = Duration::from_secs(count.div_ceil(rate as u64) + 6);
    let mut finish = None;
    loop {
        if !check(position.load(Ordering::Relaxed), count) {
            return Err(io::ErrorKind::Interrupted.into());
        }
        if finish.is_some_and(|t| Instant::now() >= t) {
            return Ok(());
        }
        if start.elapsed() > timeout {
            return Err(io::Error::other(tr("La sortie audio ne répond plus.")));
        }
        match receiver.recv_timeout(Duration::from_millis(12)) {
            Ok(Ok(duration)) => finish = Some(Instant::now() + duration),
            Ok(Err(e)) => return Err(e),
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                return Err(io::Error::other(tr("Sortie audio interrompue.")));
            }
            Err(mpsc::RecvTimeoutError::Timeout) => (),
        }
    }
}

pub(super) fn play(
    frames: Vec<[f32; 2]>,
    rate: u32,
    check: &mut dyn FnMut(u64, u64) -> bool,
) -> io::Result<()> {
    if !check(0, frames.len() as u64) {
        return Err(io::ErrorKind::Interrupted.into());
    }
    let device = cpal::default_host()
        .default_output_device()
        .ok_or_else(|| io::Error::other(tr("Aucune sortie audio disponible.")))?;
    let config = device.default_output_config().map_err(io::Error::other)?;
    match config.sample_format() {
        SampleFormat::F32 => run::<f32>(&device, config.into(), frames, rate, check),
        SampleFormat::F64 => run::<f64>(&device, config.into(), frames, rate, check),
        SampleFormat::I16 => run::<i16>(&device, config.into(), frames, rate, check),
        SampleFormat::I24 => run::<cpal::I24>(&device, config.into(), frames, rate, check),
        SampleFormat::I32 => run::<i32>(&device, config.into(), frames, rate, check),
        SampleFormat::U16 => run::<u16>(&device, config.into(), frames, rate, check),
        _ => Err(io::Error::other(tr("Format de sortie audio incompatible."))),
    }
}

#[test]
fn conversion_interpolates_duplicates_channels_and_fills_silence_at_the_end() {
    let mut c = Cursor {
        frames: vec![[0., 0.], [1., -1.]],
        position: 0,
        input_rate: 2,
        output_rate: 4,
    };
    let mut dst = [7f32; 12];
    assert_eq!(c.fill(&mut dst, 2), 4);
    assert_eq!(dst, [0., 0., 0.5, -0.5, 1., -1., 1., -1., 0., 0., 0., 0.]);
    c.position = 0;
    let mut mono = [1i16; 4];
    c.fill(&mut mono, 1);
    assert_eq!(mono, [0; 4]);
}
