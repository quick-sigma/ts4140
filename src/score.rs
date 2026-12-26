use serde::{Deserialize, Serialize};

use crate::sound::SynthPatch;
use crate::theory::{Chord, Quality};

pub const MAX_SLOTS: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Style {
    Acorde,
    Arpegio,
    Nota,
}

impl Style {
    pub const ALL: [Style; 3] = [Style::Acorde, Style::Arpegio, Style::Nota];

    pub fn next(self) -> Style {
        match self {
            Style::Acorde => Style::Arpegio,
            Style::Arpegio => Style::Nota,
            Style::Nota => Style::Acorde,
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Style::Acorde => "suena el acorde entero",
            Style::Arpegio => "en arpegio: una nota detrás de otra",
            Style::Nota => "suena solo la nota del nombre",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Slot {
    pub chord: Chord,
    pub beats: u32,
    pub style: Style,
}

impl Slot {
    pub const MAX_BEATS: u32 = 8;

    pub fn new(chord: Chord) -> Self {
        Slot {
            chord,
            beats: 4,
            style: Style::Arpegio,
        }
    }

    /// Duración en pasos de semicorchea.
    pub fn span(&self) -> u32 {
        self.beats.clamp(1, Self::MAX_BEATS) * 4
    }

    pub fn clamped(self) -> Self {
        Slot {
            beats: self.beats.clamp(1, Self::MAX_BEATS),
            ..self
        }
    }
}

pub const MAX_BEATS: u32 = Slot::MAX_BEATS;

/// Órdenes de edición de la cinta: única puerta de mutación para la aplicación.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TapeEdit {
    Append(Chord),
    Insert { index: usize, chord: Chord },
    Remove(usize),
    Move { from: usize, to_without: usize },
    SetBeats { index: usize, beats: u32 },
    NextStyle(usize),
    SetHead { start: usize, len: usize },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Score {
    pub bpm: f32,
    /// Índice del primer acorde del bucle (cabezal).
    pub head_start: usize,
    /// Cuántos acordes abarca el bucle (0 solo si la cinta está vacía).
    pub head_len: usize,
    pub slots: Vec<Slot>,
    /// Ajustes del sintetizador (3 canales con unísono) que toca la cinta.
    #[serde(default)]
    pub synth: SynthPatch,
}

impl Default for Score {
    fn default() -> Self {
        let mk = |root: u8, q: Quality, beats: u32, style: Style| Slot {
            chord: Chord::new(root, q),
            beats,
            style,
        };
        Score {
            bpm: 92.0,
            head_start: 0,
            head_len: 4,
            slots: vec![
                mk(9, Quality::Minor, 4, Style::Arpegio), // Am
                mk(5, Quality::Major, 4, Style::Acorde),  // F
                mk(0, Quality::Major, 4, Style::Arpegio), // C
                mk(7, Quality::Major, 4, Style::Acorde),  // G
                mk(4, Quality::Minor, 4, Style::Arpegio), // Em (fuera del bucle: apagado)
            ],
            synth: SynthPatch::default(),
        }
    }
}

impl Score {
    pub fn normalize_head(&mut self) {
        let n = self.slots.len();
        if n == 0 {
            self.head_start = 0;
            self.head_len = 0;
            return;
        }
        self.head_start = self.head_start.min(n - 1);
        self.head_len = self.head_len.clamp(1, n - self.head_start);
    }

    /// Añade al final. Si el bucle llegaba hasta el final, crece para incluir el nuevo acorde.
    pub fn append(&mut self, slot: Slot) -> bool {
        if self.slots.len() >= MAX_SLOTS {
            return false;
        }
        let n = self.slots.len();
        let covers_tail = self.head_start + self.head_len >= n;
        self.slots.push(slot);
        if covers_tail {
            self.head_len += 1;
        }
        self.normalize_head();
        true
    }

    pub fn insert(&mut self, index: usize, slot: Slot) -> bool {
        if self.slots.len() >= MAX_SLOTS {
            return false;
        }
        let idx = index.min(self.slots.len());
        self.slots.insert(idx, slot);
        if idx < self.head_start {
            self.head_start += 1;
        } else if idx < self.head_start + self.head_len {
            self.head_len += 1;
        }
        self.normalize_head();
        true
    }

    pub fn remove(&mut self, index: usize) {
        if index >= self.slots.len() {
            return;
        }
        self.slots.remove(index);
        if index < self.head_start {
            self.head_start -= 1;
        } else if index < self.head_start + self.head_len {
            self.head_len = self.head_len.saturating_sub(1);
        }
        self.normalize_head();
    }

    /// Reordena: `from` se coloca en la posición `target_without` de la lista ya sin él.
    pub fn move_slot(&mut self, from: usize, target_without: usize) {
        if from >= self.slots.len() {
            return;
        }
        let slot = self.slots.remove(from);
        let to = target_without.min(self.slots.len());
        self.slots.insert(to, slot);
        self.normalize_head();
    }

    /// Aplica una orden de edición. Devuelve `false` si no cambió nada (índice inválido o cinta llena).
    pub fn edit(&mut self, edit: TapeEdit) -> bool {
        match edit {
            TapeEdit::Append(chord) => self.append(Slot::new(chord)),
            TapeEdit::Insert { index, chord } => self.insert(index, Slot::new(chord)),
            TapeEdit::Remove(i) => {
                let ok = i < self.slots.len();
                if ok {
                    self.remove(i);
                }
                ok
            }
            TapeEdit::Move { from, to_without } => {
                let ok = from < self.slots.len();
                if ok {
                    self.move_slot(from, to_without);
                }
                ok
            }
            TapeEdit::SetBeats { index, beats } => match self.slots.get_mut(index) {
                Some(s) => {
                    s.beats = beats.clamp(1, MAX_BEATS);
                    true
                }
                None => false,
            },
            TapeEdit::NextStyle(i) => match self.slots.get_mut(i) {
                Some(s) => {
                    s.style = s.style.next();
                    true
                }
                None => false,
            },
            TapeEdit::SetHead { start, len } => {
                self.head_start = start;
                self.head_len = len;
                self.normalize_head();
                true
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theory::Quality;

    fn slot(root: u8, style: Style, beats: u32) -> Slot {
        Slot {
            chord: Chord::new(root, Quality::Major),
            beats,
            style,
        }
    }

    fn base() -> Score {
        Score {
            bpm: 120.0,
            head_start: 0,
            head_len: 4,
            slots: vec![
                Slot {
                    chord: Chord::new(9, Quality::Minor),
                    beats: 4,
                    style: Style::Arpegio,
                }, // Am
                slot(5, Style::Acorde, 4),  // F
                slot(0, Style::Arpegio, 4), // C
                slot(7, Style::Acorde, 4),  // G
            ],
            synth: SynthPatch::default(),
        }
    }

    #[test]
    fn la_demo_es_la_progresion_am_f_c_g_con_em_fuera_del_bucle() {
        let s = Score::default();
        assert_eq!(s.bpm, 92.0);
        assert_eq!((s.head_start, s.head_len), (0, 4));
        let nombres: Vec<String> = s.slots.iter().map(|x| x.chord.name()).collect();
        assert_eq!(nombres, vec!["Am", "F", "C", "G", "Em"]);
        let estilos: Vec<Style> = s.slots.iter().map(|x| x.style).collect();
        assert_eq!(
            estilos,
            vec![
                Style::Arpegio,
                Style::Acorde,
                Style::Arpegio,
                Style::Acorde,
                Style::Arpegio
            ]
        );
        assert!(s.slots.iter().all(|x| x.beats == 4 && x.span() == 16));
    }

    #[test]
    fn estilo_rota_y_span_acota() {
        assert_eq!(Style::Acorde.next(), Style::Arpegio);
        assert_eq!(Style::Arpegio.next(), Style::Nota);
        assert_eq!(Style::Nota.next(), Style::Acorde);
        assert_eq!(Style::ALL.len(), 3);
        let s = Slot {
            chord: Chord::new(0, Quality::Minor),
            beats: 99,
            style: Style::Acorde,
        }
        .clamped();
        assert_eq!(s.beats, 8);
        assert_eq!(s.span(), 32);
        let s = Slot {
            chord: Chord::new(0, Quality::Minor),
            beats: 0,
            style: Style::Acorde,
        };
        assert_eq!(s.span(), 4);
    }

    #[test]
    fn anadir_al_final_agranda_el_bucle_si_cubre_el_final() {
        let mut s = base();
        assert!(s.append(slot(2, Style::Acorde, 4)));
        assert_eq!(s.slots.len(), 5);
        assert_eq!((s.head_start, s.head_len), (0, 5));
        s.head_len = 2;
        assert!(s.append(slot(3, Style::Acorde, 4)));
        assert_eq!((s.head_start, s.head_len), (0, 2));
    }

    #[test]
    fn insertar_antes_dentro_y_despues_del_bucle() {
        let mut s = base();
        s.head_start = 1;
        s.head_len = 2;
        assert!(s.insert(0, slot(11, Style::Acorde, 4)));
        assert_eq!((s.head_start, s.head_len), (2, 2));
        assert!(s.insert(2, slot(10, Style::Acorde, 4)));
        assert_eq!((s.head_start, s.head_len), (2, 3));
        assert!(s.insert(6, slot(4, Style::Acorde, 4)));
        assert_eq!((s.head_start, s.head_len), (2, 3));
        assert_eq!(s.slots.len(), 7);
    }

    #[test]
    fn quitar_un_acorde_ajusta_el_bucle_y_el_maximo_es_32() {
        let mut s = base();
        s.head_start = 1;
        s.head_len = 2;
        s.remove(0);
        assert_eq!((s.head_start, s.head_len), (0, 2));
        s.remove(1);
        assert_eq!((s.head_start, s.head_len), (0, 1));
        s.remove(1);
        assert_eq!((s.head_start, s.head_len), (0, 1));
        s.remove(99);
        assert_eq!(s.slots.len(), 1);
        while s.slots.len() < MAX_SLOTS {
            assert!(s.append(slot(0, Style::Acorde, 4)));
        }
        assert!(!s.append(slot(0, Style::Acorde, 4)));
        assert_eq!(s.slots.len(), MAX_SLOTS);
    }

    #[test]
    fn mover_acorde_y_cinta_vacia() {
        let mut s = base();
        s.move_slot(0, 3);
        let after: Vec<String> = s.slots.iter().map(|x| x.chord.name()).collect();
        assert_eq!(after, vec!["F", "C", "G", "Am"]);
        s.move_slot(3, 0);
        let back: Vec<String> = s.slots.iter().map(|x| x.chord.name()).collect();
        assert_eq!(back, vec!["Am", "F", "C", "G"]);
        let mut e = Score {
            bpm: 92.0,
            head_start: 0,
            head_len: 0,
            slots: vec![],
            synth: SynthPatch::default(),
        };
        e.normalize_head();
        assert_eq!((e.head_start, e.head_len), (0, 0));
        assert!(e.append(slot(0, Style::Acorde, 4)));
        assert_eq!((e.head_start, e.head_len), (0, 1));
    }

    #[test]
    fn edit_aplica_ordenes_y_rechaza_indices_invalidos() {
        let mut s = base(); // 4 acordes, bucle 0..4
        assert!(s.edit(TapeEdit::Append(Chord::new(2, Quality::Minor)))); // Dm
        assert_eq!(s.slots.len(), 5);
        assert_eq!((s.head_start, s.head_len), (0, 5));
        assert!(s.edit(TapeEdit::SetBeats {
            index: 0,
            beats: 99
        }));
        assert_eq!(s.slots[0].beats, 8);
        assert!(s.edit(TapeEdit::NextStyle(0)));
        assert_eq!(s.slots[0].style, Style::Nota); // base()[0] era Arpegio
        assert!(s.edit(TapeEdit::SetHead { start: 1, len: 2 }));
        assert_eq!((s.head_start, s.head_len), (1, 2));
        assert!(s.edit(TapeEdit::Move {
            from: 0,
            to_without: 4
        }));
        assert_eq!(s.slots.last().unwrap().chord.name(), "Am");
        assert!(!s.edit(TapeEdit::Remove(99)));
        assert!(!s.edit(TapeEdit::SetBeats {
            index: 99,
            beats: 2
        }));
        assert!(!s.edit(TapeEdit::NextStyle(99)));
        assert!(!s.edit(TapeEdit::Move {
            from: 99,
            to_without: 0
        }));
        assert!(s.edit(TapeEdit::SetHead { start: 99, len: 0 }));
        assert_eq!((s.head_start, s.head_len), (4, 1));
    }

    #[test]
    fn edit_llena_hasta_el_maximo_y_rechaza_mas() {
        let mut s = base();
        while s.slots.len() < MAX_SLOTS {
            assert!(s.edit(TapeEdit::Append(Chord::new(0, Quality::Major))));
        }
        assert!(!s.edit(TapeEdit::Append(Chord::new(0, Quality::Major))));
        assert!(!s.edit(TapeEdit::Insert {
            index: 0,
            chord: Chord::new(0, Quality::Major)
        }));
        assert_eq!(s.slots.len(), MAX_SLOTS);
    }
}
