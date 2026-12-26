use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

use crate::audio::AudioOut;
use crate::engine::Program;
use crate::player::Player;

/// Estado compartido entre el hilo de audio y quien maneja `CpalAudio` (solo este módulo).
#[derive(Default)]
struct Shared {
    pending: Mutex<Option<Program>>,
    playing: AtomicBool,
    step: AtomicU64,
}

/// Adaptador real: mantiene el stream de cpal vivo y expone el puerto `AudioOut`.
pub struct CpalAudio {
    shared: Arc<Shared>,
    _stream: cpal::Stream,
}

impl AudioOut for CpalAudio {
    fn set_program(&self, program: Program) {
        if let Ok(mut g) = self.shared.pending.lock() {
            *g = Some(program);
        }
    }

    fn set_playing(&self, playing: bool) {
        self.shared.playing.store(playing, Ordering::Relaxed);
    }

    fn playing(&self) -> bool {
        self.shared.playing.load(Ordering::Relaxed)
    }

    fn step(&self) -> u64 {
        self.shared.step.load(Ordering::Relaxed)
    }
}

/// Abre la salida por defecto del sistema con el programa inicial.
pub fn open(program: Program) -> Result<CpalAudio, String> {
    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .ok_or_else(|| "sin dispositivo de salida".to_string())?;
    let supported = device.default_output_config().map_err(|e| e.to_string())?;
    let sr = supported.sample_rate().0;
    let channels = supported.channels() as usize;
    let config: cpal::StreamConfig = supported.config();
    let shared = Arc::new(Shared {
        pending: Mutex::new(Some(program)),
        ..Default::default()
    });
    let stream = match supported.sample_format() {
        cpal::SampleFormat::F32 => build::<f32>(&device, &config, &shared, sr, channels, |v| v)?,
        cpal::SampleFormat::I16 => {
            build::<i16>(&device, &config, &shared, sr, channels, |v: f32| {
                (v.clamp(-1.0, 1.0) * i16::MAX as f32) as i16
            })?
        }
        cpal::SampleFormat::I32 => {
            build::<i32>(&device, &config, &shared, sr, channels, |v: f32| {
                (v.clamp(-1.0, 1.0) * i32::MAX as f32) as i32
            })?
        }
        cpal::SampleFormat::U16 => {
            build::<u16>(&device, &config, &shared, sr, channels, |v: f32| {
                ((v.clamp(-1.0, 1.0) * 0.5 + 0.5) * u16::MAX as f32) as u16
            })?
        }
        other => return Err(format!("formato de salida no soportado: {other:?}")),
    };
    stream.play().map_err(|e| e.to_string())?;
    Ok(CpalAudio {
        shared,
        _stream: stream,
    })
}

fn build<T: cpal::SizedSample + 'static>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    shared: &Arc<Shared>,
    sr: u32,
    channels: usize,
    to_out: fn(f32) -> T,
) -> Result<cpal::Stream, String> {
    let s2 = shared.clone();
    let ch = channels.max(1);
    let mut player: Option<Player> = None;
    device
        .build_output_stream(
            config,
            move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
                if let Ok(mut g) = s2.pending.lock() {
                    if let Some(p) = g.take() {
                        player = Some(match player.take() {
                            Some(mut pl) => {
                                pl.set_program(p);
                                pl
                            }
                            None => Player::new(p, sr as f32),
                        });
                    }
                }
                let Some(pl) = player.as_mut() else {
                    for s in data.iter_mut() {
                        *s = to_out(0.0);
                    }
                    return;
                };
                let playing = s2.playing.load(Ordering::Relaxed);
                for frame in data.chunks_mut(ch) {
                    let v = if playing { pl.next_sample() } else { 0.0 };
                    let out = to_out(v);
                    for s in frame {
                        *s = out;
                    }
                }
                s2.step.store(pl.step_count(), Ordering::Relaxed);
            },
            |e| eprintln!("audio: {e}"),
            None,
        )
        .map_err(|e| e.to_string())
}
