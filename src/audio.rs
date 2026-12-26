use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;

use crate::engine::Program;

/// Puerto de salida de audio: lo único que la aplicación necesita del mundo exterior sonora.
pub trait AudioOut {
    fn set_program(&self, program: Program);
    fn set_playing(&self, playing: bool);
    fn playing(&self) -> bool;
    fn step(&self) -> u64;
}

/// Adaptador nulo: la interfaz sigue funcionando aunque no haya dispositivo de sonido.
pub struct SilentAudio {
    program: Mutex<Option<Program>>,
    playing: AtomicBool,
    step: AtomicU64,
}

impl SilentAudio {
    pub fn new() -> Self {
        SilentAudio {
            program: Mutex::new(None),
            playing: AtomicBool::new(false),
            step: AtomicU64::new(0),
        }
    }
}

impl Default for SilentAudio {
    fn default() -> Self {
        Self::new()
    }
}

impl AudioOut for SilentAudio {
    fn set_program(&self, program: Program) {
        if let Ok(mut g) = self.program.lock() {
            *g = Some(program);
        }
    }

    fn set_playing(&self, playing: bool) {
        self.playing.store(playing, Ordering::Relaxed);
    }

    fn playing(&self) -> bool {
        self.playing.load(Ordering::Relaxed)
    }

    fn step(&self) -> u64 {
        self.step.load(Ordering::Relaxed)
    }
}

/// Fábrica del puerto: intenta abrir el audio real (`live::open`) y, si no puede, devuelve silencio.
pub fn open(program: Program) -> (Box<dyn AudioOut>, Option<String>) {
    match crate::live::open(program) {
        Ok(a) => (Box::new(a), None),
        Err(e) => (
            Box::new(SilentAudio::new()),
            Some(format!("sin audio: {e}")),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dummy() -> Program {
        Program {
            bpm: 120.0,
            events: Vec::new(),
            period: 16,
            trace: vec![48; 16],
        }
    }

    #[test]
    fn silent_audio_cumple_el_puerto() {
        let a = SilentAudio::new();
        assert!(!a.playing());
        a.set_playing(true);
        assert!(a.playing());
        a.set_program(dummy());
        assert_eq!(a.step(), 0);
        let b: Box<dyn AudioOut> = Box::new(SilentAudio::default());
        b.set_playing(true);
        assert!(b.playing());
        assert_eq!(b.step(), 0);
    }
}
