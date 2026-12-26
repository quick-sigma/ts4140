use crate::engine::Program;
use crate::sound::Sound;
use crate::synth::{midi_to_hz, Instrument, Synth};

pub struct Echo {
    buf: Vec<f32>,
    idx: usize,
    fb: f32,
}

impl Echo {
    pub fn new(sr: f32, delay_secs: f32) -> Self {
        let n = ((sr * delay_secs).round() as usize).max(1);
        Echo {
            buf: vec![0.0; n],
            idx: 0,
            fb: 0.42,
        }
    }

    pub fn process(&mut self, x: f32) -> f32 {
        let y = self.buf[self.idx];
        self.buf[self.idx] = x + y * self.fb;
        self.idx = (self.idx + 1) % self.buf.len();
        y
    }
}

pub struct Player<I: Instrument = Synth> {
    program: Program,
    sr: f32,
    samples_per_step: f64,
    phase: f64,
    step: u64,
    synth: I,
    echo: Echo,
    last_hz: f32,
    sound: Sound,
}

impl<I: Instrument> Player<I> {
    /// Construye el reproductor con cualquier `Instrument` (el espía de los tests, por ejemplo).
    pub fn with_instrument(program: Program, sr: f32, synth: I) -> Self {
        let mut p = Player {
            program: Program {
                bpm: 120.0,
                events: Vec::new(),
                period: 1,
                trace: Vec::new(),
            },
            sr,
            samples_per_step: 1.0,
            phase: 0.0,
            step: 0,
            synth,
            echo: Echo::new(sr, 0.1),
            last_hz: 440.0,
            sound: Sound::default(),
        };
        p.set_program(program);
        p
    }

    /// Reproductor con un sonido concreto (3 canales + tablas importadas).
    pub fn with_sound(program: Program, sr: f32, sound: &Sound, synth: I) -> Self {
        let mut p = Self::with_instrument(program, sr, synth);
        p.set_sound(sound);
        p
    }

    /// Cambia el sonido sin cortar las notas que ya suenan.
    pub fn set_sound(&mut self, sound: &Sound) {
        self.sound = sound.clone();
        self.synth.set_sound(sound);
    }

    pub fn sound(&self) -> &Sound {
        &self.sound
    }

    pub fn note_on(&mut self, midi: i32) {
        self.synth.note_on(midi);
    }

    pub fn note_off(&mut self, midi: i32) {
        self.synth.note_off(midi);
    }

    /// Cambia la partitura en caliente: conserva el paso y las voces.
    pub fn set_program(&mut self, program: Program) {
        self.samples_per_step = self.sr as f64 * 60.0 / (program.bpm as f64).max(1.0) / 4.0;
        let delay = 3.0 * 60.0 / program.bpm.max(1.0) / 4.0;
        self.echo = Echo::new(self.sr, delay);
        self.program = program;
    }

    pub fn step_count(&self) -> u64 {
        self.step
    }

    pub fn instrument(&self) -> &I {
        &self.synth
    }

    pub fn instrument_mut(&mut self) -> &mut I {
        &mut self.synth
    }

    fn trigger_step(&mut self) {
        let step = self.step;
        let pos = (step % self.program.period.max(1) as u64) as u32;
        for ev in self.program.events.iter().filter(|e| e.start == pos) {
            let to = midi_to_hz(ev.midi);
            let from = self.last_hz;
            self.last_hz = to;
            let dur_secs = ev.dur as f32 * 60.0 / self.program.bpm / 4.0;
            self.synth.trigger(ev, 0.8, from, to, dur_secs);
        }
        self.step += 1;
    }

    pub fn next_sample(&mut self) -> f32 {
        if self.phase <= 0.0 {
            self.trigger_step();
            self.phase += self.samples_per_step;
        }
        self.phase -= 1.0;
        let (dry, send) = self.synth.next_sample(self.sr);
        (dry + self.echo.process(send) * 0.7).clamp(-1.0, 1.0)
    }

    /// Un bloque con la cinta parada: solo suenan las teclas pulsadas, el paso no avanza.
    pub fn next_idle_sample(&mut self) -> f32 {
        let (dry, send) = self.synth.next_sample(self.sr);
        (dry + self.echo.process(send) * 0.7).clamp(-1.0, 1.0)
    }
}

impl Player<Synth> {
    pub fn new(program: Program, sr: f32) -> Self {
        Self::with_instrument(program, sr, Synth::new())
    }
}

pub fn render(program: &Program, seconds: f32, sr: u32) -> Vec<f32> {
    render_with(program, &Sound::default(), seconds, sr)
}

/// Igual que `render` pero con el sonido dado (por ejemplo el guardado en la partitura).
pub fn render_with(program: &Program, sound: &Sound, seconds: f32, sr: u32) -> Vec<f32> {
    let mut p = Player::with_sound(program.clone(), sr as f32, sound, Synth::new());
    let n = (seconds.max(0.0) * sr as f32) as usize;
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        out.push(p.next_sample());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{compile, Event, Program};
    use crate::score::Score;
    use crate::synth::Instrument;

    #[test]
    fn eco_repite_al_cabo_de_la_demora() {
        let mut e = Echo::new(1000.0, 0.01);
        let mut out = Vec::new();
        for i in 0..30 {
            out.push(e.process(if i == 0 { 1.0 } else { 0.0 }));
        }
        assert_eq!(out[0], 0.0);
        assert_eq!(out[9], 0.0);
        assert!((out[10] - 1.0).abs() < 1e-6);
        assert!((out[20] - 0.42).abs() < 1e-6);
    }

    #[test]
    fn el_paso_dura_lo_que_dice_el_bpm() {
        let prog = Program {
            bpm: 120.0,
            events: Vec::new(),
            period: 16,
            trace: vec![48; 16],
        };
        let mut p = Player::new(prog, 48_000.0);
        for _ in 0..12_000 {
            p.next_sample();
        }
        assert_eq!(p.step_count(), 2);
    }

    #[test]
    fn una_nota_suena_en_su_paso_y_el_bucle_vuelve_a_empezar() {
        let prog = Program {
            bpm: 120.0,
            events: vec![Event {
                start: 4,
                dur: 2,
                midi: 69,
                accent: 1.0,
                bright: 0.5,
                width: 0.0,
                space: 0.0,
                pluck: false,
            }],
            period: 8,
            trace: vec![69; 8],
        };
        let out = render(&prog, 0.6, 48_000);
        let first = out.iter().position(|s| s.abs() > 5e-5).expect("debe sonar");
        assert!(
            (24_000..24_010).contains(&first),
            "primer sonido en {first}"
        );
        let mut p = Player::new(prog, 48_000.0);
        for _ in 0..96_000 {
            p.next_sample();
        }
        assert_eq!(p.step_count(), 16);
    }

    #[test]
    fn la_demo_suena_entera_y_no_satura() {
        let prog = compile(&Score::default());
        let out = render(&prog, 4.0, 48_000);
        assert_eq!(out.len(), 192_000);
        assert!(out.iter().all(|x| x.is_finite() && x.abs() <= 1.0));
        let peak = out.iter().fold(0.0f32, |a, &x| a.max(x.abs()));
        assert!(peak > 0.05, "pico {peak}");
    }

    #[derive(Default)]
    struct Spy {
        calls: Vec<(i32, f32, f32, f32)>,
    }

    impl Instrument for Spy {
        fn trigger(&mut self, ev: &Event, gain: f32, from_hz: f32, to_hz: f32, _dur_secs: f32) {
            self.calls.push((ev.midi, from_hz, to_hz, gain));
        }

        fn next_sample(&mut self, _sr: f32) -> (f32, f32) {
            (0.0, 0.0)
        }
    }

    #[test]
    fn el_reproductor_avisa_al_instrumento_en_cada_paso_y_encadena_glissando() {
        let prog = Program {
            bpm: 120.0,
            events: vec![
                Event {
                    start: 4,
                    dur: 2,
                    midi: 69,
                    accent: 1.0,
                    bright: 0.5,
                    width: 0.0,
                    space: 0.0,
                    pluck: false,
                },
                Event {
                    start: 5,
                    dur: 2,
                    midi: 72,
                    accent: 1.0,
                    bright: 0.5,
                    width: 0.0,
                    space: 0.0,
                    pluck: false,
                },
            ],
            period: 8,
            trace: vec![69; 8],
        };
        let mut p = Player::with_instrument(prog, 48_000.0, Spy::default());
        for _ in 0..36_000 {
            p.next_sample();
        }
        let calls = &p.instrument().calls;
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[0], (69, 440.0, 440.0, 0.8));
        assert_eq!(calls[1].0, 72);
        assert_eq!(calls[1].1, 440.0);
        assert!((calls[1].2 - 523.2511).abs() < 0.01, "hz {}", calls[1].2);
        assert_eq!(calls[1].3, 0.8);
    }

    #[test]
    fn render_with_usa_el_sonido_personalizado() {
        let prog = compile(&Score::default());
        let mut sound = crate::sound::Sound::default();
        sound.patch.layers[0].wave = "vidrio".into();
        sound.patch.layers[0].voices = 6;
        sound.patch.layers[0].detune = 20.0;
        let out = render_with(&prog, &sound, 2.0, 48_000);
        assert_eq!(out.len(), 96_000);
        assert!(out.iter().all(|x| x.is_finite() && x.abs() <= 1.0));
        let peak = out.iter().fold(0.0f32, |a, &x| a.max(x.abs()));
        assert!(peak > 0.05, "pico {peak}");
    }

    #[test]
    fn teclado_suena_con_la_cinta_parada_sin_avanzar_el_paso() {
        let prog = compile(&Score::default());
        let mut p = Player::with_sound(
            prog,
            48_000.0,
            &crate::sound::Sound::default(),
            Synth::new(),
        );
        p.note_on(60);
        let mut peak = 0.0f32;
        for _ in 0..4000 {
            peak = peak.max(p.next_idle_sample().abs());
        }
        assert!(peak > 0.02, "pico {peak}");
        assert_eq!(p.step_count(), 0);
        p.note_off(60);
        let mut last = 1.0f32;
        for _ in 0..120_000 {
            last = p.next_idle_sample();
        }
        assert!(last.abs() < 1e-4, "resto {last}");
        assert_eq!(p.step_count(), 0);
    }

    #[test]
    fn set_sound_actualiza_el_sonido_del_reproductor() {
        let prog = compile(&Score::default());
        let mut p = Player::new(prog, 48_000.0);
        let mut s = crate::sound::Sound::default();
        s.patch.layers[2].wave = "órgano".into();
        p.set_sound(&s);
        assert_eq!(p.sound().patch.layers[2].wave, "órgano");
    }
}
