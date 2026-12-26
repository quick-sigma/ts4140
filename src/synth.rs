use std::f32::consts::TAU;

use crate::engine::Event;
use crate::sound::{
    lfo_shape, lookup, Envelope, LfoTarget, ResolvedSound, Sound, LAYERS, MAX_UNISON,
};

pub fn midi_to_hz(midi: i32) -> f32 {
    440.0 * 2.0_f32.powf((midi as f32 - 69.0) / 12.0)
}

/// Oscilador con distorsión de fase ("sine + sine"): w = 0 es seno puro.
/// Se conserva como utilidad de la casa; el sintetizador de 3 canales usa tablas.
pub fn pd(phase: f32, w: f32) -> f32 {
    (TAU * (phase + w * (TAU * phase).sin())).sin()
}

/// Ganancia común de mezcla para que 3 canales con unísono no saturen.
const MIX_GAIN: f32 = 0.42;

/// Suma los 3 canales con su unísono para la frecuencia `hz`, avanzando las fases.
fn render_phases(
    phases: &mut [f32; LAYERS * MAX_UNISON],
    hz: f32,
    sr: f32,
    sound: &ResolvedSound,
) -> f32 {
    let dt = 1.0 / sr;
    let mut dry = 0.0f32;
    for li in 0..LAYERS {
        let l = &sound.layers[li];
        if l.level <= 1e-4 {
            continue;
        }
        let base = hz * l.ratio;
        let mut sum = 0.0f32;
        for v in 0..l.voices.min(MAX_UNISON) {
            let idx = li * MAX_UNISON + v;
            phases[idx] = (phases[idx] + base * l.ratios[v] * dt).fract();
            sum += lookup(&l.table, phases[idx]) * l.amps[v];
        }
        dry += sum * l.norm * l.level;
    }
    dry
}

/// Nivel de la envolvente mientras la nota está "sostenida" (ataque + caída al sostén).
fn env_body(age: f32, env: &Envelope) -> f32 {
    let a = env.attack.max(0.001);
    let d = env.decay.max(0.005);
    let s = env.sustain.clamp(0.0, 1.0);
    let attack = (age / a).min(1.0);
    let decayed = s + (1.0 - s) * (-(age - a).max(0.0) / d).exp();
    attack * decayed
}

fn release_tail(age: f32, dur: f32, env: &Envelope) -> f32 {
    if age > dur {
        (-(age - dur) / env.release.max(0.01)).exp()
    } else {
        1.0
    }
}

/// Nota disparada por la cinta (con glissando heredado y apagado tras `dur`).
struct Note {
    phases: [f32; LAYERS * MAX_UNISON],
    from: f32,
    to: f32,
    age: f32,
    dur: f32,
    amp: f32,
    space: f32,
    pluck: bool,
    alive: bool,
}

impl Note {
    fn next(
        &mut self,
        sr: f32,
        sound: &ResolvedSound,
        env: &Envelope,
        pitch_mul: f32,
    ) -> (f32, f32) {
        self.age += 1.0 / sr;
        let k = (self.age / 0.045).min(1.0);
        let hz = (self.from + (self.to - self.from) * k) * pitch_mul;
        let dry = render_phases(&mut self.phases, hz, sr, sound);
        let body = env_body(self.age, env);
        let pl = if self.pluck {
            (self.age / 0.003).min(1.0) * (-self.age / 0.09).exp()
        } else {
            1.0
        };
        let tail = release_tail(self.age, self.dur, env);
        if self.age > self.dur + env.release.max(0.01) * 6.0 + 0.02 {
            self.alive = false;
        }
        let s = dry * body * pl * tail * self.amp * MIX_GAIN;
        (s, s * self.space)
    }
}

/// Nota del teclado: suena mientras se mantiene (ADSR) y decae al soltar.
struct LiveNote {
    midi: i32,
    phases: [f32; LAYERS * MAX_UNISON],
    age: f32,
    amp: f32,
    releasing: bool,
    rel_age: f32,
    alive: bool,
}

impl LiveNote {
    fn next(&mut self, sr: f32, sound: &ResolvedSound, env: &Envelope, pitch_mul: f32) -> f32 {
        let dt = 1.0 / sr;
        self.age += dt;
        let hz = midi_to_hz(self.midi) * pitch_mul;
        let dry = render_phases(&mut self.phases, hz, sr, sound);
        let body = env_body(self.age, env);
        let release = if self.releasing {
            self.rel_age += dt;
            if self.rel_age > env.release.max(0.01) * 6.0 + 0.02 {
                self.alive = false;
            }
            (-self.rel_age / env.release.max(0.01)).exp()
        } else {
            1.0
        };
        dry * body * release * self.amp * MIX_GAIN
    }
}

pub struct Synth {
    notes: Vec<Note>,
    live: Vec<LiveNote>,
    sound: Sound,
    resolved: ResolvedSound,
    lfo_phase: f32,
}

impl Synth {
    pub fn new() -> Self {
        let sound = Sound::default();
        let resolved = sound.resolve();
        Synth {
            notes: Vec::new(),
            live: Vec::new(),
            sound,
            resolved,
            lfo_phase: 0.0,
        }
    }

    /// Cambia el sonido (canales, ondas, unísono, envolvente, LFO) sin cortar lo que ya suena.
    pub fn set_sound(&mut self, sound: &Sound) {
        self.sound = sound.clone();
        self.resolved = sound.resolve();
    }

    pub fn sound(&self) -> &Sound {
        &self.sound
    }

    pub fn trigger(&mut self, ev: &Event, gain: f32, from_hz: f32, to_hz: f32, dur_secs: f32) {
        if self.notes.len() >= 24 {
            self.notes.remove(0);
        }
        self.notes.push(Note {
            phases: [0.0; LAYERS * MAX_UNISON],
            from: from_hz,
            to: to_hz,
            age: 0.0,
            dur: dur_secs.max(0.01),
            amp: ev.accent.clamp(0.0, 1.0) * gain.clamp(0.0, 1.2) * 0.32,
            space: ev.space.clamp(0.0, 1.0),
            pluck: ev.pluck,
            alive: true,
        });
    }

    /// Tecla pulsada: suena desde ya, aunque la cinta esté parada.
    pub fn note_on(&mut self, midi: i32) {
        self.live.retain(|n| n.midi != midi);
        if self.live.len() >= 12 {
            self.live.remove(0);
        }
        self.live.push(LiveNote {
            midi,
            phases: [0.0; LAYERS * MAX_UNISON],
            age: 0.0,
            amp: 0.3,
            releasing: false,
            rel_age: 0.0,
            alive: true,
        });
    }

    pub fn note_off(&mut self, midi: i32) {
        for n in &mut self.live {
            if n.midi == midi && !n.releasing {
                n.releasing = true;
                n.rel_age = 0.0;
            }
        }
    }

    pub fn next_sample(&mut self, sr: f32) -> (f32, f32) {
        // LFO global (una fase para todo el sintetizador)
        let lfo = self.sound.patch.lfo.clone();
        let depth = lfo.depth.clamp(0.0, 1.0);
        let (pitch_mul, gain_mul) = if depth > 1e-4 {
            self.lfo_phase = (self.lfo_phase + lfo.rate.clamp(0.02, 40.0) / sr).fract();
            let v = lfo_shape(&lfo.wave, self.lfo_phase);
            match lfo.target {
                LfoTarget::Afinacion => (2.0_f32.powf(v * depth * 100.0 / 1200.0), 1.0),
                LfoTarget::Volumen => (1.0, 1.0 - depth * (0.5 - 0.5 * v)),
            }
        } else {
            (1.0, 1.0)
        };
        let env = self.sound.patch.env;
        let mut dry = 0.0f32;
        let mut send = 0.0f32;
        {
            let resolved = &self.resolved;
            for n in &mut self.notes {
                let (d, s) = n.next(sr, resolved, &env, pitch_mul);
                dry += d;
                send += s;
            }
            for n in &mut self.live {
                dry += n.next(sr, resolved, &env, pitch_mul);
            }
        }
        self.notes.retain(|v| v.alive);
        self.live.retain(|v| v.alive);
        (dry * gain_mul, send * gain_mul)
    }

    /// Notas de la cinta vivas.
    pub fn voices_len(&self) -> usize {
        self.notes.len()
    }

    /// Teclas vivas (incluye las que están soltándose).
    pub fn live_len(&self) -> usize {
        self.live.len()
    }
}

impl Default for Synth {
    fn default() -> Self {
        Self::new()
    }
}

/// Puerto del motor de voces que consume `Player`.
pub trait Instrument {
    fn trigger(&mut self, ev: &Event, gain: f32, from_hz: f32, to_hz: f32, dur_secs: f32);
    fn next_sample(&mut self, sr: f32) -> (f32, f32);
    /// Nuevo sonido para las voces ya vivas (por defecto no hace nada).
    fn set_sound(&mut self, _sound: &Sound) {}
    fn note_on(&mut self, _midi: i32) {}
    fn note_off(&mut self, _midi: i32) {}
}

impl Instrument for Synth {
    fn trigger(&mut self, ev: &Event, gain: f32, from_hz: f32, to_hz: f32, dur_secs: f32) {
        Synth::trigger(self, ev, gain, from_hz, to_hz, dur_secs);
    }

    fn next_sample(&mut self, sr: f32) -> (f32, f32) {
        Synth::next_sample(self, sr)
    }

    fn set_sound(&mut self, sound: &Sound) {
        Synth::set_sound(self, sound);
    }

    fn note_on(&mut self, midi: i32) {
        Synth::note_on(self, midi);
    }

    fn note_off(&mut self, midi: i32) {
        Synth::note_off(self, midi);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sound::{Lfo, OscLayer, SynthPatch};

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

    fn only(layer: OscLayer) -> Sound {
        let off = OscLayer {
            level: 0.0,
            ..Default::default()
        };
        Sound::new(SynthPatch {
            layers: [layer, off.clone(), off],
            ..Default::default()
        })
    }

    fn rms(samples: &[f32]) -> f32 {
        (samples.iter().map(|x| x * x).sum::<f32>() / samples.len().max(1) as f32).sqrt()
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

    #[test]
    fn tres_canales_a_nivel_cero_es_silencio() {
        let off = OscLayer {
            level: 0.0,
            ..Default::default()
        };
        let mut s = Synth::new();
        s.set_sound(&Sound::new(SynthPatch {
            layers: [off.clone(), off.clone(), off],
            ..Default::default()
        }));
        s.trigger(&ev(false, 0.5, 0.0), 0.8, 440.0, 440.0, 0.5);
        for _ in 0..2400 {
            let (x, y) = s.next_sample(48_000.0);
            assert_eq!((x, y), (0.0, 0.0));
        }
    }

    #[test]
    fn el_unison_cambia_el_sonido() {
        let one = only(OscLayer {
            wave: "sierra".into(),
            level: 0.8,
            voices: 1,
            detune: 0.0,
            spread: 0.0,
            octave: 0,
            import: None,
        });
        let many = only(OscLayer {
            wave: "sierra".into(),
            level: 0.8,
            voices: 6,
            detune: 22.0,
            spread: 0.5,
            octave: 0,
            import: None,
        });
        let run = |sound: &Sound| -> Vec<f32> {
            let mut s = Synth::new();
            s.set_sound(sound);
            s.trigger(&ev(false, 0.5, 0.0), 0.8, 220.0, 220.0, 1.0);
            (0..4800).map(|_| s.next_sample(48_000.0).0).collect()
        };
        let a = run(&one);
        let b = run(&many);
        assert!(rms(&a) > 0.01 && rms(&b) > 0.01);
        let maxdiff = a
            .iter()
            .zip(&b)
            .fold(0.0f32, |m, (x, y)| m.max((x - y).abs()));
        assert!(maxdiff > 0.05, "diferencia máxima {maxdiff}");
    }

    #[test]
    fn las_ondas_de_los_canales_cambian_el_timbre() {
        let make = |wave: &str| -> Vec<f32> {
            let mut s = Synth::new();
            s.set_sound(&only(OscLayer {
                wave: wave.into(),
                level: 0.8,
                voices: 1,
                detune: 0.0,
                spread: 0.0,
                octave: 0,
                import: None,
            }));
            s.trigger(&ev(false, 0.5, 0.0), 0.8, 220.0, 220.0, 1.0);
            (0..2400).map(|_| s.next_sample(48_000.0).0).collect()
        };
        let sine = make("seno");
        let saw = make("sierra");
        let glass = make("vidrio");
        let diff = |a: &[f32], b: &[f32]| {
            a.iter()
                .zip(b)
                .fold(0.0f32, |m, (x, y)| m.max((x - y).abs()))
        };
        assert!(diff(&sine, &saw) > 0.05);
        assert!(diff(&sine, &glass) > 0.03);
        assert!(diff(&saw, &glass) > 0.03);
    }

    #[test]
    fn cambiar_el_sonido_en_caliente_se_oye_en_la_misma_nota() {
        let saw = only(OscLayer {
            wave: "sierra".into(),
            level: 0.8,
            voices: 2,
            detune: 0.0,
            spread: 0.0,
            octave: 0,
            import: None,
        });
        let sine = only(OscLayer {
            wave: "seno".into(),
            level: 0.8,
            voices: 2,
            detune: 0.0,
            spread: 0.0,
            octave: 0,
            import: None,
        });
        let mut a = Synth::new();
        let mut b = Synth::new();
        a.set_sound(&saw);
        b.set_sound(&saw);
        a.trigger(&ev(false, 0.5, 0.0), 0.8, 220.0, 220.0, 2.0);
        b.trigger(&ev(false, 0.5, 0.0), 0.8, 220.0, 220.0, 2.0);
        for _ in 0..1000 {
            a.next_sample(48_000.0);
            b.next_sample(48_000.0);
        }
        b.set_sound(&sine); // mitad de nota: b pasa a seno, a sigue en sierra
        let (mut ea, mut eb, mut diff) = (0.0f32, 0.0f32, 0.0f32);
        for _ in 0..2000 {
            let x = a.next_sample(48_000.0).0;
            let y = b.next_sample(48_000.0).0;
            ea += x.abs();
            eb += y.abs();
            diff = diff.max((x - y).abs());
        }
        assert!(ea > 0.1 && eb > 0.1, "ambos deben sonar: {ea} {eb}");
        assert!(diff > 0.05, "el cambio debe oírse: {diff}");
    }

    #[test]
    fn el_teclado_suena_sin_cinta_y_se_apaga_al_soltar() {
        let mut s = Synth::new();
        s.note_on(60);
        let mut peak = 0.0f32;
        for _ in 0..2400 {
            peak = peak.max(s.next_sample(48_000.0).0.abs());
        }
        assert!(peak > 0.03, "pico teclado {peak}");
        assert_eq!(s.live_len(), 1);
        s.note_off(60);
        let mut last = 1.0f32;
        for _ in 0..96_000 {
            last = s.next_sample(48_000.0).0;
        }
        assert!(last.abs() < 1e-4, "resto {last}");
        assert_eq!(s.live_len(), 0);
        assert_eq!(s.voices_len(), 0);
    }

    #[test]
    fn una_onda_desconocida_no_rompe_el_sonido() {
        let mut s = Synth::new();
        s.set_sound(&only(OscLayer {
            wave: "no-existe".into(),
            level: 0.8,
            ..Default::default()
        }));
        s.trigger(&ev(false, 0.5, 0.0), 0.8, 440.0, 440.0, 0.2);
        let mut peak = 0.0f32;
        for _ in 0..2400 {
            peak = peak.max(s.next_sample(48_000.0).0.abs());
        }
        assert!(peak > 0.03, "pico {peak}");
    }

    // --- envolvente ---

    #[test]
    fn el_sostenido_manda_en_la_mitad_de_la_nota() {
        let make = |sustain: f32| -> f32 {
            let mut sound = Sound::default();
            sound.patch.env = Envelope {
                attack: 0.001,
                decay: 0.02,
                sustain,
                release: 0.25,
            };
            let mut s = Synth::new();
            s.set_sound(&sound);
            s.trigger(&ev(false, 0.5, 0.0), 0.8, 220.0, 220.0, 1.0);
            let mut xs = Vec::new();
            for i in 0..19200 {
                let x = s.next_sample(48_000.0).0;
                if i >= 9600 {
                    xs.push(x);
                }
            }
            rms(&xs)
        };
        let low = make(0.2);
        let high = make(0.9);
        assert!(low > 0.002, "sostenido bajo debe sonar: {low}");
        assert!(low < high * 0.5, "sostenido 0.2 ({low}) vs 0.9 ({high})");
    }

    #[test]
    fn un_ataque_largo_empieza_suave() {
        let make = |attack: f32| -> f32 {
            let mut sound = Sound::default();
            sound.patch.env = Envelope {
                attack,
                decay: 0.25,
                sustain: 0.65,
                release: 0.25,
            };
            let mut s = Synth::new();
            s.set_sound(&sound);
            s.trigger(&ev(false, 0.5, 0.0), 0.8, 220.0, 220.0, 1.0);
            let xs: Vec<f32> = (0..2400).map(|_| s.next_sample(48_000.0).0).collect();
            rms(&xs)
        };
        let fast = make(0.001);
        let slow = make(0.3);
        assert!(fast > 0.01, "ataque rápido suena: {fast}");
        assert!(slow < fast * 0.6, "ataque 0.3 ({slow}) vs 0.001 ({fast})");
    }

    #[test]
    fn el_release_corto_apaga_antes() {
        let make = |release: f32| -> f32 {
            let mut sound = Sound::default();
            sound.patch.env = Envelope {
                attack: 0.001,
                decay: 0.05,
                sustain: 0.7,
                release,
            };
            let mut s = Synth::new();
            s.set_sound(&sound);
            s.trigger(&ev(false, 0.5, 0.0), 0.8, 220.0, 220.0, 0.1);
            for _ in 0..12_000 {
                s.next_sample(48_000.0);
            }
            let xs: Vec<f32> = (0..2400).map(|_| s.next_sample(48_000.0).0).collect();
            rms(&xs)
        };
        let short = make(0.02);
        let long = make(0.6);
        assert!(long > 0.01, "release largo debe sonar: {long}");
        assert!(short < long * 0.05, "release corto {short} vs largo {long}");
    }

    // --- LFO ---

    #[test]
    fn el_lfo_de_volumen_apaga_y_enciende() {
        let mut sound = Sound::default();
        sound.patch.env = Envelope {
            attack: 0.001,
            decay: 0.01,
            sustain: 1.0,
            release: 0.25,
        };
        sound.patch.lfo = Lfo {
            wave: "cuadrada".into(),
            rate: 2.0,
            depth: 1.0,
            target: LfoTarget::Volumen,
        };
        let mut s = Synth::new();
        s.set_sound(&sound);
        s.trigger(&ev(false, 0.5, 0.0), 0.8, 220.0, 220.0, 1.0);
        let xs: Vec<f32> = (0..24000).map(|_| s.next_sample(48_000.0).0).collect();
        let on = rms(&xs[2000..8000]);
        let off = rms(&xs[14000..20000]);
        assert!(on > 0.01, "primera mitad debe sonar: {on}");
        assert!(off < 1e-5, "segunda mitad debe callar: {off}");
    }

    #[test]
    fn el_lfo_de_afinacion_mueve_la_onda() {
        let make = |depth: f32| -> Vec<f32> {
            let mut sound = Sound::default();
            sound.patch.lfo = Lfo {
                wave: "seno".into(),
                rate: 6.0,
                depth,
                target: LfoTarget::Afinacion,
            };
            let mut s = Synth::new();
            s.set_sound(&sound);
            s.trigger(&ev(false, 0.5, 0.0), 0.8, 220.0, 220.0, 1.0);
            (0..9600).map(|_| s.next_sample(48_000.0).0).collect()
        };
        let flat = make(0.0);
        let vibrato = make(1.0);
        assert!(rms(&vibrato) > 0.01);
        let diff = flat
            .iter()
            .zip(&vibrato)
            .fold(0.0f32, |m, (x, y)| m.max((x - y).abs()));
        assert!(diff > 0.03, "la vibración debe notarse: {diff}");
    }
}
