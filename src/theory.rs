use serde::{Deserialize, Serialize};

/// Do3 = 48: todas las voces de acorde parten de aquí.
pub const CHORD_BASE: i32 = 48;

pub const ROOT_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mood {
    Feliz,
    Triste,
    Tensa,
    Sonadora,
    Abierta,
    Misteriosa,
}

impl Mood {
    pub const ALL: [Mood; 6] = [
        Mood::Feliz,
        Mood::Triste,
        Mood::Tensa,
        Mood::Sonadora,
        Mood::Abierta,
        Mood::Misteriosa,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Mood::Feliz => "feliz",
            Mood::Triste => "triste",
            Mood::Tensa => "tensa",
            Mood::Sonadora => "soñadora",
            Mood::Abierta => "abierta",
            Mood::Misteriosa => "misteriosa",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Quality {
    Major,
    Minor,
    Dom7,
    Maj7,
    Min7,
    Sus4,
    Dim,
    Aug,
}

impl Quality {
    pub const ALL: [Quality; 8] = [
        Quality::Major,
        Quality::Minor,
        Quality::Dom7,
        Quality::Maj7,
        Quality::Min7,
        Quality::Sus4,
        Quality::Dim,
        Quality::Aug,
    ];

    pub fn intervals(self) -> &'static [u8] {
        match self {
            Quality::Major => &[0, 4, 7],
            Quality::Minor => &[0, 3, 7],
            Quality::Dom7 => &[0, 4, 7, 10],
            Quality::Maj7 => &[0, 4, 7, 11],
            Quality::Min7 => &[0, 3, 7, 10],
            Quality::Sus4 => &[0, 5, 7],
            Quality::Dim => &[0, 3, 6],
            Quality::Aug => &[0, 4, 8],
        }
    }

    pub fn suffix(self) -> &'static str {
        match self {
            Quality::Major => "",
            Quality::Minor => "m",
            Quality::Dom7 => "7",
            Quality::Maj7 => "maj7",
            Quality::Min7 => "m7",
            Quality::Sus4 => "sus4",
            Quality::Dim => "dim",
            Quality::Aug => "aug",
        }
    }

    pub fn mood(self) -> Mood {
        match self {
            Quality::Major => Mood::Feliz,
            Quality::Minor | Quality::Min7 => Mood::Triste,
            Quality::Dom7 | Quality::Dim => Mood::Tensa,
            Quality::Maj7 => Mood::Sonadora,
            Quality::Sus4 => Mood::Abierta,
            Quality::Aug => Mood::Misteriosa,
        }
    }

    pub fn bright(self) -> f32 {
        match self {
            Quality::Major => 0.55,
            Quality::Minor => 0.45,
            Quality::Dom7 => 0.60,
            Quality::Maj7 => 0.65,
            Quality::Min7 => 0.50,
            Quality::Sus4 => 0.55,
            Quality::Dim => 0.42,
            Quality::Aug => 0.70,
        }
    }

    pub fn width(self) -> f32 {
        match self {
            Quality::Major => 0.15,
            Quality::Minor => 0.20,
            Quality::Dom7 => 0.20,
            Quality::Maj7 => 0.42,
            Quality::Min7 => 0.36,
            Quality::Sus4 => 0.30,
            Quality::Dim => 0.12,
            Quality::Aug => 0.48,
        }
    }

    pub fn space(self) -> f32 {
        match self {
            Quality::Major => 0.12,
            Quality::Minor => 0.14,
            Quality::Dom7 => 0.22,
            Quality::Maj7 => 0.34,
            Quality::Min7 => 0.30,
            Quality::Sus4 => 0.26,
            Quality::Dim => 0.22,
            Quality::Aug => 0.36,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Chord {
    pub root: u8, // 0..11 sobre ROOT_NAMES
    pub quality: Quality,
}

impl Chord {
    pub fn new(root: u8, quality: Quality) -> Self {
        Chord {
            root: root % 12,
            quality,
        }
    }

    pub fn name(&self) -> String {
        format!(
            "{}{}",
            ROOT_NAMES[(self.root % 12) as usize],
            self.quality.suffix()
        )
    }

    pub fn mood(&self) -> Mood {
        self.quality.mood()
    }

    pub fn midi_notes(&self) -> Vec<i32> {
        let base = CHORD_BASE + (self.root % 12) as i32;
        self.quality
            .intervals()
            .iter()
            .map(|iv| base + *iv as i32)
            .collect()
    }

    pub fn top_midi(&self) -> i32 {
        self.midi_notes().last().copied().unwrap_or(CHORD_BASE)
    }

    /// Los 96 acordes: agrupados por calidad (útil al filtrar por atmósfera).
    pub fn catalog() -> Vec<Chord> {
        let mut v = Vec::with_capacity(96);
        for q in Quality::ALL {
            for r in 0..12u8 {
                v.push(Chord::new(r, q));
            }
        }
        v
    }
}

pub fn catalog_for(mood: Option<Mood>) -> Vec<Chord> {
    match mood {
        None => Chord::catalog(),
        Some(m) => Chord::catalog()
            .into_iter()
            .filter(|c| c.mood() == m)
            .collect(),
    }
}

pub fn note_name(midi: i32) -> String {
    format!(
        "{}{}",
        ROOT_NAMES[midi.rem_euclid(12) as usize],
        midi.div_euclid(12) - 1
    )
}

pub fn note_list(chord: Chord) -> String {
    chord
        .midi_notes()
        .iter()
        .map(|m| note_name(*m))
        .collect::<Vec<_>>()
        .join(" ")
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Suggestion {
    pub label: &'static str,
    pub chord: Chord,
}

fn pc(x: i32) -> u8 {
    x.rem_euclid(12) as u8
}

/// Acordes que combinan con `c`: su relativa, subdominante, dominante y mismo bajo.
pub fn relations(c: Chord) -> Vec<Suggestion> {
    let q = c.quality;
    let r = c.root as i32;
    let mut out = Vec::new();

    // 1. su relativa (solo tríadas y séptimas)
    match q {
        Quality::Major => out.push(Suggestion {
            label: "su relativa",
            chord: Chord::new(pc(r + 9), Quality::Minor),
        }),
        Quality::Maj7 => out.push(Suggestion {
            label: "su relativa",
            chord: Chord::new(pc(r + 9), Quality::Min7),
        }),
        Quality::Dom7 => out.push(Suggestion {
            label: "su relativa",
            chord: Chord::new(pc(r + 9), Quality::Min7),
        }),
        Quality::Minor => out.push(Suggestion {
            label: "su relativa",
            chord: Chord::new(pc(r + 3), Quality::Major),
        }),
        Quality::Min7 => out.push(Suggestion {
            label: "su relativa",
            chord: Chord::new(pc(r + 3), Quality::Maj7),
        }),
        Quality::Sus4 | Quality::Dim | Quality::Aug => {}
    }

    // 2. subdominante (IV): menor si el acorde es de familia menor
    let sub_q = if matches!(q, Quality::Minor | Quality::Min7) {
        Quality::Minor
    } else {
        Quality::Major
    };
    out.push(Suggestion {
        label: "subdominante",
        chord: Chord::new(pc(r + 5), sub_q),
    });

    // 3. dominante (V): siempre mayor
    out.push(Suggestion {
        label: "dominante",
        chord: Chord::new(pc(r + 7), Quality::Major),
    });

    // 4. mismo bajo: cambia el color sin mover la fundamental
    let flip = match q {
        Quality::Major => Quality::Minor,
        Quality::Minor => Quality::Major,
        Quality::Maj7 => Quality::Min7,
        Quality::Min7 => Quality::Maj7,
        Quality::Dom7 => Quality::Min7,
        Quality::Sus4 => Quality::Major,
        Quality::Dim => Quality::Minor,
        Quality::Aug => Quality::Major,
    };
    out.push(Suggestion {
        label: "mismo bajo",
        chord: Chord::new(c.root, flip),
    });

    out
}

/// Puerto de consejo armónico: la app no conoce las reglas, solo este contrato.
pub trait TheoryGuide {
    fn suggestions(&self, chord: Chord) -> Vec<Suggestion>;
    fn catalog(&self, mood: Option<Mood>) -> Vec<Chord>;
}

/// Única implementación de producción: las reglas de `relations` y `catalog_for`.
pub struct BasicTheory;

impl TheoryGuide for BasicTheory {
    fn suggestions(&self, chord: Chord) -> Vec<Suggestion> {
        relations(chord)
    }

    fn catalog(&self, mood: Option<Mood>) -> Vec<Chord> {
        catalog_for(mood)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalogo_nombres_y_notas() {
        assert_eq!(Chord::catalog().len(), 96);
        assert_eq!(Chord::new(0, Quality::Major).name(), "C");
        assert_eq!(Chord::new(9, Quality::Minor).name(), "Am");
        assert_eq!(Chord::new(6, Quality::Min7).name(), "F#m7");
        assert_eq!(Chord::new(11, Quality::Sus4).name(), "Bsus4");
        assert_eq!(Chord::new(10, Quality::Aug).name(), "A#aug");
        assert_eq!(Chord::new(9, Quality::Minor).midi_notes(), vec![57, 60, 64]);
        assert_eq!(
            Chord::new(0, Quality::Maj7).midi_notes(),
            vec![48, 52, 55, 59]
        );
        assert_eq!(Chord::new(11, Quality::Dom7).top_midi(), 69);
        assert_eq!(note_name(57), "A3");
        assert_eq!(note_name(60), "C4");
        assert_eq!(note_list(Chord::new(9, Quality::Minor)), "A3 C4 E4");
    }

    #[test]
    fn filtro_por_atmosfera() {
        assert_eq!(catalog_for(None).len(), 96);
        assert_eq!(catalog_for(Some(Mood::Feliz)).len(), 12);
        assert_eq!(catalog_for(Some(Mood::Triste)).len(), 24);
        assert_eq!(catalog_for(Some(Mood::Tensa)).len(), 24);
        assert_eq!(catalog_for(Some(Mood::Sonadora)).len(), 12);
        assert_eq!(catalog_for(Some(Mood::Abierta)).len(), 12);
        assert_eq!(catalog_for(Some(Mood::Misteriosa)).len(), 12);
        assert!(catalog_for(Some(Mood::Feliz))
            .iter()
            .all(|c| c.quality == Quality::Major));
        assert_eq!(Mood::ALL.len(), 6);
    }

    #[test]
    fn relaciones_de_c_mayor_y_la_menor() {
        let c: Vec<(&str, String)> = relations(Chord::new(0, Quality::Major))
            .iter()
            .map(|s| (s.label, s.chord.name()))
            .collect();
        assert_eq!(
            c,
            vec![
                ("su relativa", "Am".to_string()),
                ("subdominante", "F".to_string()),
                ("dominante", "G".to_string()),
                ("mismo bajo", "Cm".to_string()),
            ]
        );
        let a: Vec<(&str, String)> = relations(Chord::new(9, Quality::Minor))
            .iter()
            .map(|s| (s.label, s.chord.name()))
            .collect();
        assert_eq!(
            a,
            vec![
                ("su relativa", "C".to_string()),
                ("subdominante", "Dm".to_string()),
                ("dominante", "E".to_string()),
                ("mismo bajo", "A".to_string()),
            ]
        );
    }

    #[test]
    fn relaciones_de_dom7_y_sus4() {
        let g7: Vec<String> = relations(Chord::new(7, Quality::Dom7))
            .iter()
            .map(|s| s.chord.name())
            .collect();
        assert_eq!(g7, vec!["Em7", "C", "D", "Gm7"]);
        let d: Vec<(&str, String)> = relations(Chord::new(2, Quality::Sus4))
            .iter()
            .map(|s| (s.label, s.chord.name()))
            .collect();
        assert_eq!(
            d,
            vec![
                ("subdominante", "G".to_string()),
                ("dominante", "A".to_string()),
                ("mismo bajo", "D".to_string()),
            ]
        );
    }

    #[test]
    fn basic_theory_delega_y_es_usable_como_objeto() {
        let guide: Box<dyn TheoryGuide> = Box::new(BasicTheory);
        let c = Chord::new(0, Quality::Major);
        assert_eq!(guide.suggestions(c), relations(c));
        assert_eq!(guide.catalog(None).len(), 96);
        assert_eq!(guide.catalog(Some(Mood::Triste)).len(), 24);
        assert_eq!(guide.catalog(Some(Mood::Feliz)).len(), 12);

        struct Fixed;
        impl TheoryGuide for Fixed {
            fn suggestions(&self, _c: Chord) -> Vec<Suggestion> {
                vec![Suggestion {
                    label: "fija",
                    chord: Chord::new(0, Quality::Major),
                }]
            }
            fn catalog(&self, _m: Option<Mood>) -> Vec<Chord> {
                Vec::new()
            }
        }
        let g2: Box<dyn TheoryGuide> = Box::new(Fixed);
        assert_eq!(g2.suggestions(c)[0].label, "fija");
        assert!(g2.catalog(None).is_empty());
    }
}
