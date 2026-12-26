use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

use crate::audio::AudioOut;
use crate::engine::Program;
use crate::player::Player;
use crate::sound::Sound;
use crate::synth::Synth;

enum NoteMsg {
    On(i32),
    Off(i32),
}

/// Estado compartido entre el hilo de audio y quien maneja `CpalAudio` (solo este módulo).
#[derive(Default)]
struct Shared {
    pending: Mutex<Option<Program>>,
    playing: AtomicBool,
    step: AtomicU64,
    pending_sound: Mutex<Option<Sound>>,
    notes: Mutex<Vec<NoteMsg>>,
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

    fn set_sound(&self, sound: &Sound) {
        if let Ok(mut g) = self.shared.pending_sound.lock() {
            *g = Some(sound.clone());
        }
    }

    fn note_on(&self, midi: i32) {
        if let Ok(mut g) = self.shared.notes.lock() {
            g.push(NoteMsg::On(midi));
        }
    }

    fn note_off(&self, midi: i32) {
        if let Ok(mut g) = self.shared.notes.lock() {
            g.push(NoteMsg::Off(midi));
        }
    }
}

/// Abre la salida por defecto del sistema con el programa y el sonido iniciales.
pub fn open(program: Program, sound: Sound) -> Result<CpalAudio, String> {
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
        pending_sound: Mutex::new(Some(sound)),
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
    let mut sound = Sound::default();
    device
        .build_output_stream(
            config,
            move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
                let mut new_prog: Option<Program> =
                    s2.pending.lock().ok().and_then(|mut g| g.take());
                let mut new_sound: Option<Sound> =
                    s2.pending_sound.lock().ok().and_then(|mut g| g.take());
                let mut sound_changed = false;
                if let Some(s) = new_sound.take() {
                    sound = s;
                    sound_changed = true;
                }
                if let Some(p) = new_prog.take() {
                    player = Some(match player.take() {
                        Some(mut pl) => {
                            pl.set_program(p);
                            pl.set_sound(&sound);
                            pl
                        }
                        None => Player::with_sound(p, sr as f32, &sound, Synth::new()),
                    });
                } else if sound_changed {
                    if let Some(pl) = player.as_mut() {
                        pl.set_sound(&sound);
                    }
                }
                if let Ok(mut g) = s2.notes.lock() {
                    for msg in g.drain(..) {
                        if let Some(pl) = player.as_mut() {
                            match msg {
                                NoteMsg::On(m) => pl.note_on(m),
                                NoteMsg::Off(m) => pl.note_off(m),
                            }
                        }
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
                    let v = if playing {
                        pl.next_sample()
                    } else {
                        pl.next_idle_sample()
                    };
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
