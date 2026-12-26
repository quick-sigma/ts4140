use std::f32::consts::TAU;

use crate::engine::Event;

pub fn midi_to_hz(midi: i32) -> f32 {
    440.0 * 2.0_f32.powf((midi as f32 - 69.0) / 12.0)
}

/// Oscilador con distorsión de fase ("sine + sine"): w = 0 es seno puro.
pub fn pd(phase: f32, w: f32) -> f32 {
    (TAU * (phase + w * (TAU * phase).sin())).sin()
}

struct Voice {
    phase: f32,
    rng: u32,
    from: f32,
    to: f32,
    age: f32,
    dur: f32,
    amp: f32,
    bright: f32,
    width: f32,
    space: f32,
    pluck: bool,
    alive: bool,
}

impl Voice {
    fn next(&mut self, sr: f32) -> (f32, f32) {
        self.age += 1.0 / sr;

        // glissando heredado: 45 ms del tono anterior al nuevo
        let k = (self.age / 0.045).min(1.0);
        let freq = self.from + (self.to - self.from) * k;
        self.phase = (self.phase + freq / sr).fract();

        // oscilador principal + coro (3 fases) + aire
        let w = 0.45 * self.bright;
        let d = 0.01 * self.width;
        let a = pd(self.phase, w);
        let b = pd((self.phase + d).fract(), w);
        let c = pd((self.phase - d).fract(), w);
        let osc = (a + self.width * (b + c)) / (1.0 + 2.0 * self.width);

        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        let noise = (self.rng as f32 / u32::MAX as f32) * 2.0 - 1.0;

        let body = if self.pluck {
            (self.age / 0.003).min(1.0) * (-self.age / 0.09).exp()
        } else {
            (self.age / 0.010).min(1.0) * (0.65 + 0.35 * (-self.age / 0.25).exp())
        };
        let tail = if self.age > self.dur {
            (-(self.age - self.dur) / 0.11).exp()
        } else {
            1.0
        };
        if self.age > self.dur + 0.8 {
            self.alive = false;
        }

        let s = (osc + noise * 0.18 * self.bright * self.bright) * body * tail * self.amp;
        (s, s * self.space)
    }
}

pub struct Synth {
    voices: Vec<Voice>,
    seed: u32,
}

impl Synth {
    pub fn new() -> Self {
        Synth {
            voices: Vec::new(),
            seed: 0x9E37_79B9,
        }
    }

    pub fn trigger(&mut self, ev: &Event, gain: f32, from_hz: f32, to_hz: f32, dur_secs: f32) {
        if self.voices.len() >= 16 {
            self.voices.remove(0);
        }
        self.seed = self
            .seed
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223)
            | 1;
        self.voices.push(Voice {
            phase: 0.0,
            rng: self.seed,
            from: from_hz,
            to: to_hz,
            age: 0.0,
            dur: dur_secs.max(0.01),
            amp: ev.accent.clamp(0.0, 1.0) * gain.clamp(0.0, 1.2) * 0.32,
            bright: ev.bright.clamp(0.0, 1.0),
            width: ev.width.clamp(0.0, 1.0),
            space: ev.space.clamp(0.0, 1.0),
            pluck: ev.pluck,
            alive: true,
        });
    }

    pub fn next_sample(&mut self, sr: f32) -> (f32, f32) {
        let mut dry = 0.0;
        let mut send = 0.0;
        for v in &mut self.voices {
            let (d, s) = v.next(sr);
            dry += d;
            send += s;
        }
        self.voices.retain(|v| v.alive);
        (dry, send)
    }

    pub fn voices_len(&self) -> usize {
        self.voices.len()
    }
}

/// Puerto del motor de voces que consume `Player`.
pub trait Instrument {
    fn trigger(&mut self, ev: &Event, gain: f32, from_hz: f32, to_hz: f32, dur_secs: f32);
    fn next_sample(&mut self, sr: f32) -> (f32, f32);
}

impl Instrument for Synth {
    fn trigger(&mut self, ev: &Event, gain: f32, from_hz: f32, to_hz: f32, dur_secs: f32) {
        Synth::trigger(self, ev, gain, from_hz, to_hz, dur_secs);
    }

    fn next_sample(&mut self, sr: f32) -> (f32, f32) {
        Synth::next_sample(self, sr)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(pluck: bool, bright: f32, space: f32) -> Event {
        Event {
            start: 0,
            dur: 1,
            midi: 69,
            accent: 1.0,
            bright,
            width: 0.0,
            space,
            pluck,
        }
    }

    #[test]
    fn a4_es_440_hz() {
        assert_eq!(midi_to_hz(69), 440.0);
        assert!((midi_to_hz(81) - 880.0).abs() < 0.01);
        assert!((midi_to_hz(57) - 220.0).abs() < 0.01);
    }

    #[test]
    fn la_distorsion_de_fase_se_abre_con_la_brillez() {
        assert!((pd(0.25, 0.0) - 1.0).abs() < 1e-5); // w=0: seno puro
        assert!(pd(0.25, 0.45) < -0.5); // w=0.45: forma doblada
    }

    #[test]
    fn una_voz_suena_y_se_apaga() {
        let mut s = Synth::new();
        s.trigger(&ev(false, 0.5, 0.0), 0.8, 440.0, 440.0, 0.1);
        let mut peak: f32 = 0.0;
        for _ in 0..4800 {
            let (x, _) = s.next_sample(48_000.0);
            peak = peak.max(x.abs());
        }
        assert!(peak > 0.05, "pico {peak}");
        let mut last = 1.0;
        for _ in 0..48_000 * 2 {
            last = s.next_sample(48_000.0).0;
        }
        assert!(last.abs() < 1e-3);
        assert_eq!(s.voices_len(), 0);
    }

    #[test]
    fn el_envio_al_eco_es_muestra_por_space() {
        let mut a = Synth::new();
        a.trigger(&ev(false, 0.5, 0.0), 0.8, 440.0, 440.0, 0.2);
        assert_eq!(a.next_sample(48_000.0).1, 0.0);
        let mut b = Synth::new();
        b.trigger(&ev(false, 0.5, 0.5), 0.8, 440.0, 440.0, 0.2);
        let (dry, send) = b.next_sample(48_000.0);
        assert_eq!(send, dry * 0.5);
    }

    #[test]
    fn el_pluck_dura_menos_que_una_nota_normal() {
        let mut a = Synth::new();
        a.trigger(&ev(true, 0.5, 0.0), 0.8, 440.0, 440.0, 0.5);
        let mut b = Synth::new();
        b.trigger(&ev(false, 0.5, 0.0), 0.8, 440.0, 440.0, 0.5);
        let (mut ea, mut eb) = (0.0f32, 0.0f32);
        for _ in 0..14_400 {
            ea += a.next_sample(48_000.0).0.abs();
            eb += b.next_sample(48_000.0).0.abs();
        }
        assert!(ea < eb * 0.5, "pluck {ea} vs normal {eb}");
    }
}
