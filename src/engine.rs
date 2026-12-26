use crate::score::Score;
use crate::theory::CHORD_BASE;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Event {
    pub start: u32,
    pub dur: u32,
    pub midi: i32,
    pub accent: f32,
    pub bright: f32,
    pub width: f32,
    pub space: f32,
    pub pluck: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Program {
    pub bpm: f32,
    pub events: Vec<Event>,
    pub period: u32,
    /// Para cada paso del periodo: MIDI de la nota que suena (la UI la ilumina).
    pub trace: Vec<i32>,
}

pub const EMPTY_TRACE: i32 = 48;

/// (inicio, número de acordes) del bucle, acotado a la cinta. (0, 0) si está vacía.
pub fn head_range(score: &Score) -> (usize, usize) {
    let n = score.slots.len();
    if n == 0 {
        return (0, 0);
    }
    let start = score.head_start.min(n - 1);
    let len = score.head_len.clamp(1, n - start);
    (start, len)
}

/// Compila SOLO el bucle: el reproductor lo repite por módulo del periodo.
pub fn compile(score: &Score) -> Program {
    let bpm = score.bpm.clamp(40.0, 240.0);
    let (start, len) = head_range(score);
    if len == 0 {
        return Program {
            bpm,
            events: Vec::new(),
            period: 16,
            trace: vec![EMPTY_TRACE; 16],
        };
    }

    let mut events: Vec<Event> = Vec::new();
    let mut trace: Vec<i32> = Vec::new();
    let mut t = 0u32;

    for slot in &score.slots[start..start + len] {
        let span = slot.span();
        let midis = slot.chord.midi_notes();
        let q = slot.chord.quality;
        match slot.style {
            crate::score::Style::Acorde => {
                for m in &midis {
                    events.push(Event {
                        start: t,
                        dur: span,
                        midi: *m,
                        accent: 0.7,
                        bright: q.bright(),
                        width: q.width(),
                        space: q.space(),
                        pluck: false,
                    });
                }
                let top = *midis.last().unwrap_or(&CHORD_BASE);
                for _ in 0..span {
                    trace.push(top);
                }
            }
            crate::score::Style::Arpegio => {
                let n = midis.len() as u32;
                for (k, m) in midis.iter().enumerate() {
                    let k = k as u32;
                    let s0 = t + (k * span) / n;
                    let s1 = t + ((k + 1) * span) / n;
                    let d = (s1 - s0).max(1);
                    events.push(Event {
                        start: s0,
                        dur: d,
                        midi: *m,
                        accent: 0.68,
                        bright: q.bright(),
                        width: q.width(),
                        space: q.space(),
                        pluck: true,
                    });
                    for _ in 0..d {
                        trace.push(*m);
                    }
                }
            }
            crate::score::Style::Nota => {
                let root = CHORD_BASE + (slot.chord.root % 12) as i32;
                events.push(Event {
                    start: t,
                    dur: span,
                    midi: root,
                    accent: 0.8,
                    bright: 0.4,
                    width: 0.1,
                    space: 0.12,
                    pluck: false,
                });
                for _ in 0..span {
                    trace.push(root);
                }
            }
        }
        t += span;
    }

    trace.resize(t as usize, EMPTY_TRACE);
    Program {
        bpm,
        events,
        period: t.max(1),
        trace,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::score::{Score, Slot, Style};
    use crate::theory::{Chord, Quality};

    fn slot(root: u8, q: Quality, beats: u32, style: Style) -> Slot {
        Slot {
            chord: Chord::new(root, q),
            beats,
            style,
        }
    }

    fn score(slots: Vec<Slot>, head_start: usize, head_len: usize) -> Score {
        Score {
            bpm: 120.0,
            head_start,
            head_len,
            slots,
            synth: crate::sound::SynthPatch::default(),
        }
    }

    #[test]
    fn acorde_entero_dispara_todas_las_notas_a_la_vez() {
        let p = compile(&score(
            vec![slot(0, Quality::Major, 2, Style::Acorde)],
            0,
            1,
        ));
        assert_eq!(p.period, 8);
        assert_eq!(p.events.len(), 3);
        for (e, midi) in p.events.iter().zip([48, 52, 55]) {
            assert_eq!((e.start, e.dur, e.midi), (0, 8, midi));
            assert!(!e.pluck);
            assert_eq!(e.accent, 0.7);
        }
        assert_eq!(p.events[0].bright, 0.55);
        assert_eq!(p.events[0].width, 0.15);
        assert_eq!(p.events[0].space, 0.12);
        assert_eq!(p.trace, vec![55; 8]);
    }

    #[test]
    fn arpegio_reparte_las_notas_por_toda_la_duracion() {
        let p = compile(&score(
            vec![slot(9, Quality::Minor, 4, Style::Arpegio)],
            0,
            1,
        ));
        assert_eq!(p.period, 16);
        let got: Vec<(u32, u32, i32)> = p.events.iter().map(|e| (e.start, e.dur, e.midi)).collect();
        assert_eq!(got, vec![(0, 5, 57), (5, 5, 60), (10, 6, 64)]);
        assert!(p.events.iter().all(|e| e.pluck && e.accent == 0.68));
        let mut expected = vec![57; 5];
        expected.extend(vec![60; 5]);
        expected.extend(vec![64; 6]);
        assert_eq!(p.trace, expected);
    }

    #[test]
    fn arpegio_de_cuatro_notas_en_dos_tiempos() {
        let p = compile(&score(
            vec![slot(0, Quality::Dom7, 2, Style::Arpegio)],
            0,
            1,
        ));
        let got: Vec<(u32, u32, i32)> = p.events.iter().map(|e| (e.start, e.dur, e.midi)).collect();
        assert_eq!(got, vec![(0, 2, 48), (2, 2, 52), (4, 2, 55), (6, 2, 58)]);
        assert_eq!(p.trace.len(), 8);
        assert_eq!(&p.trace[0..2], &[48, 48]);
        assert_eq!(&p.trace[6..8], &[58, 58]);
    }

    #[test]
    fn una_nota_solo_toca_la_fundamental() {
        let p = compile(&score(vec![slot(9, Quality::Minor, 3, Style::Nota)], 0, 1));
        assert_eq!(p.period, 12);
        assert_eq!(p.events.len(), 1);
        let e = p.events[0];
        assert_eq!((e.start, e.dur, e.midi, e.accent), (0, 12, 57, 0.8));
        assert_eq!((e.bright, e.width, e.space), (0.4, 0.1, 0.12));
        assert!(!e.pluck);
        assert_eq!(p.trace, vec![57; 12]);
    }

    #[test]
    fn el_cabezal_elige_que_trozo_suena() {
        let s = score(
            vec![
                slot(0, Quality::Major, 2, Style::Acorde), // C
                slot(5, Quality::Major, 2, Style::Nota),   // F
                slot(7, Quality::Major, 2, Style::Nota),   // G
                slot(9, Quality::Minor, 2, Style::Nota),   // Am
            ],
            1,
            2,
        );
        let p = compile(&s);
        assert_eq!(p.period, 16);
        let mids: Vec<i32> = p.events.iter().map(|e| e.midi).collect();
        assert_eq!(mids, vec![53, 55]);
        assert_eq!(p.events[0].start, 0);
        assert_eq!(p.events[1].start, 8);
        let mut expected = vec![53; 8];
        expected.extend(vec![55; 8]);
        assert_eq!(p.trace, expected);
    }

    #[test]
    fn cabezal_se_acota_y_cinta_vacia_no_rompe() {
        let s = score(vec![slot(0, Quality::Major, 1, Style::Acorde)], 99, 0);
        assert_eq!(head_range(&s), (0, 1));
        let s = score(vec![slot(0, Quality::Major, 1, Style::Acorde)], 0, 99);
        assert_eq!(head_range(&s), (0, 1));
        assert_eq!(head_range(&score(vec![], 0, 0)), (0, 0));
        let empty = compile(&score(vec![], 0, 0));
        assert_eq!(empty.period, 16);
        assert!(empty.events.is_empty());
        assert_eq!(empty.trace, vec![48; 16]);
    }

    #[test]
    fn la_demo_toca_am_f_c_g_y_no_em() {
        let p = compile(&Score::default());
        assert_eq!(p.bpm, 92.0);
        assert_eq!(p.period, 64);
        assert_eq!(p.events.len(), 3 + 3 + 3 + 3);
        assert_eq!((p.events[0].start, p.events[0].midi), (0, 57));
        assert_eq!(p.trace.len(), 64);
        assert_eq!(p.trace[0], 57);
        assert_eq!(p.trace[16], 60);
        assert_eq!(p.trace[48], 62);
    }
}
