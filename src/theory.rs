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

#[derive(Clone, Debug, PartialEq)]
pub struct Suggestion {
    pub label: String,
    pub chord: Chord,
}

fn pc(x: i32) -> u8 {
    x.rem_euclid(12) as u8
}

fn sug(label: &str, chord: Chord) -> Suggestion {
    Suggestion {
        label: label.to_string(),
        chord,
    }
}

/// Acordes que combinan con `c`: su relativa, subdominante, dominante y mismo bajo.
pub fn relations(c: Chord) -> Vec<Suggestion> {
    let q = c.quality;
    let r = c.root as i32;
    let mut out = Vec::new();

    // 1. su relativa (solo tríadas y séptimas)
    match q {
        Quality::Major => out.push(sug("su relativa", Chord::new(pc(r + 9), Quality::Minor))),
        Quality::Maj7 => out.push(sug("su relativa", Chord::new(pc(r + 9), Quality::Min7))),
        Quality::Dom7 => out.push(sug("su relativa", Chord::new(pc(r + 9), Quality::Min7))),
        Quality::Minor => out.push(sug("su relativa", Chord::new(pc(r + 3), Quality::Major))),
        Quality::Min7 => out.push(sug("su relativa", Chord::new(pc(r + 3), Quality::Maj7))),
        Quality::Sus4 | Quality::Dim | Quality::Aug => {}
    }

    // 2. subdominante (IV): menor si el acorde es de familia menor
    let sub_q = if matches!(q, Quality::Minor | Quality::Min7) {
        Quality::Minor
    } else {
        Quality::Major
    };
    out.push(sug("subdominante", Chord::new(pc(r + 5), sub_q)));

    // 3. dominante (V): siempre mayor
    out.push(sug("dominante", Chord::new(pc(r + 7), Quality::Major)));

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
    out.push(sug("mismo bajo", Chord::new(c.root, flip)));

    out
}

// ---------------------------------------------------------------------------
// Teoría para la cinta: tonalidad según los acordes anteriores, siguiente
// acorde según la función armónica del último y acordes de cierre del bucle.
// ---------------------------------------------------------------------------

/// Tonalidad estimada de una secuencia de acordes (doce mayores y doce menores).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Key {
    pub tonic: u8,
    pub minor: bool,
}

impl Key {
    pub fn name(self) -> String {
        format!(
            "{} {}",
            ROOT_NAMES[self.tonic as usize],
            if self.minor { "menor" } else { "mayor" }
        )
    }
}

const MAJOR_DEG_REL: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];
const MINOR_DEG_REL: [i32; 7] = [0, 2, 3, 5, 7, 8, 10];

fn degree_rel(minor: bool, degree: usize) -> i32 {
    if minor {
        MINOR_DEG_REL[degree]
    } else {
        MAJOR_DEG_REL[degree]
    }
}

/// Grado y peso de `chord` dentro de `key`, si pertenece a su escala armónica.
fn fit_weight(chord: Chord, key: Key) -> Option<(usize, f32)> {
    use Quality::*;
    let rel = (chord.root as i32 - key.tonic as i32).rem_euclid(12);
    let rels = if key.minor {
        &MINOR_DEG_REL
    } else {
        &MAJOR_DEG_REL
    };
    let deg = rels.iter().position(|&r| r == rel)?;
    let w = if !key.minor {
        match (deg, chord.quality) {
            (0, Major | Maj7) => 1.0,
            (1, Minor | Min7) => 1.0,
            (2, Minor | Min7) => 1.0,
            (3, Major | Maj7) => 1.0,
            (4, Major | Dom7) => 1.0,
            (5, Minor | Min7) => 1.0,
            (6, Dim) => 1.0,
            _ => return None,
        }
    } else {
        match (deg, chord.quality) {
            (0, Minor | Min7) => 1.0,
            (1, Dim) => 1.0,
            (2, Major | Maj7) => 1.0,
            (3, Minor | Min7) => 1.0,
            (4, Major | Dom7) => 1.0,
            (4, Minor | Min7) => 0.55, // v natural
            (5, Major | Maj7) => 1.0,
            (6, Major | Dom7) => 0.9,
            _ => return None,
        }
    };
    Some((deg, w))
}

/// Estima la tonalidad que mejor explica la secuencia (encaje diatónico,
/// funciones de resolución y pesos crecientes hacia el acorde más reciente).
pub fn infer_key(context: &[Chord]) -> Option<Key> {
    if context.is_empty() {
        return None;
    }
    let n = context.len();
    let mut best: Option<(f32, Key)> = None;
    for minor in [false, true] {
        for tonic in 0..12u8 {
            let key = Key { tonic, minor };
            let mut score = 0.0f32;
            for (i, &c) in context.iter().enumerate() {
                let recency = if n > 1 {
                    1.0 + 0.25 * i as f32 / (n - 1) as f32
                } else {
                    1.0
                };
                match fit_weight(c, key) {
                    Some((_, w)) => score += 3.0 * w * recency,
                    None => score -= 1.5 * recency,
                }
            }
            let degs: Vec<Option<usize>> = context
                .iter()
                .map(|&c| fit_weight(c, key).map(|(d, _)| d))
                .collect();
            for pair in degs.windows(2) {
                if let [Some(a), Some(b)] = *pair {
                    score += match (a, b) {
                        (4, 0) => 1.5, // V -> I / i
                        (3, 0) => {
                            if minor {
                                0.5
                            } else {
                                0.6
                            }
                        } // IV/iv -> I/i
                        (1, 4) => 0.5, // ii -> V
                        (5, 4) => {
                            if minor {
                                0.5
                            } else {
                                0.6
                            }
                        } // vi/VI -> V
                        (4, 5) => 0.4, // cadencia rota V -> vi/VI
                        (6, 0) if !minor => 0.8, // vii° -> I
                        _ => 0.0,
                    };
                }
            }
            if degs.first() == Some(&Some(0)) {
                score += 0.4;
            }
            if degs.last() == Some(&Some(4)) {
                score += 0.3;
            }
            if best.map_or(true, |(bs, _)| score > bs + 1e-4) {
                best = Some((score, key));
            }
        }
    }
    best.map(|(_, k)| k)
}

/// Acorde diatónico (tríada) del grado `degree` en `key`. En menor armónica el
/// grado 4 (dominante) es mayor.
fn diatonic_chord(key: Key, degree: usize) -> Chord {
    use Quality::*;
    let rel = degree_rel(key.minor, degree);
    let q = if key.minor {
        match degree {
            0 | 3 => Minor,
            1 => Dim,
            4 => Major,
            _ => Major,
        }
    } else {
        match degree {
            0 | 3 | 4 => Major,
            1 | 2 | 5 => Minor,
            _ => Dim,
        }
    };
    Chord::new(pc(key.tonic as i32 + rel), q)
}

/// Fórmulas de continuación por grado (destino, peso, etiqueta).
fn next_table(minor: bool, degree: usize) -> &'static [(usize, f32, &'static str)] {
    if !minor {
        match degree {
            0 => &[
                (3, 1.0, "subdominante (I->IV)"),
                (4, 1.0, "dominante (I->V)"),
                (5, 0.85, "relativa menor (I->vi)"),
                (1, 0.6, "superdominante (I->ii)"),
            ],
            1 => &[
                (4, 1.0, "dominante (ii->V)"),
                (0, 0.45, "tónica (ii->I)"),
                (3, 0.3, "subdominante (ii->IV)"),
            ],
            2 => &[
                (5, 0.9, "relativa menor (iii->vi)"),
                (3, 0.7, "subdominante (iii->IV)"),
                (4, 0.45, "dominante (iii->V)"),
            ],
            3 => &[
                (4, 1.0, "dominante (IV->V)"),
                (0, 0.8, "cadencia plagal (IV->I)"),
                (1, 0.5, "superdominante (IV->ii)"),
                (5, 0.35, "relativa menor (IV->vi)"),
            ],
            4 => &[
                (0, 1.2, "resuelve a tónica (V->I)"),
                (5, 0.75, "cadencia rota (V->vi)"),
                (3, 0.25, "subdominante (V->IV)"),
            ],
            5 => &[
                (1, 0.9, "superdominante (vi->ii)"),
                (3, 0.8, "subdominante (vi->IV)"),
                (4, 0.75, "dominante (vi->V)"),
                (0, 0.3, "tónica (vi->I)"),
            ],
            _ => &[
                (0, 1.0, "resuelve a tónica (vii°->I)"),
                (3, 0.4, "subdominante (vii°->IV)"),
            ],
        }
    } else {
        match degree {
            0 => &[
                (3, 1.0, "subdominante (i->iv)"),
                (4, 1.0, "dominante (i->V)"),
                (5, 0.85, "relativa mayor (i->VI)"),
                (6, 0.5, "subtónica (i->VII)"),
                (2, 0.45, "mediante (i->III)"),
            ],
            1 => &[(4, 1.0, "dominante (ii°->V)"), (0, 0.4, "tónica (ii°->i)")],
            2 => &[
                (5, 0.9, "relativa mayor (III->VI)"),
                (3, 0.75, "subdominante (III->iv)"),
                (6, 0.6, "subtónica (III->VII)"),
                (4, 0.5, "dominante (III->V)"),
            ],
            3 => &[
                (4, 1.0, "dominante (iv->V)"),
                (0, 0.8, "resuelve a tónica (iv->i)"),
                (6, 0.5, "subtónica (iv->VII)"),
            ],
            4 => &[
                (0, 1.2, "resuelve a tónica (V->i)"),
                (5, 0.8, "cadencia rota (V->VI)"),
                (3, 0.3, "subdominante (V->iv)"),
            ],
            5 => &[
                (2, 0.85, "mediante (VI->III)"),
                (3, 0.8, "subdominante (VI->iv)"),
                (4, 0.8, "dominante (VI->V)"),
                (1, 0.5, "superdominante (VI->ii°)"),
            ],
            _ => &[
                (0, 0.95, "resuelve a tónica (VII->i)"),
                (2, 0.7, "mediante (VII->III)"),
                (5, 0.55, "relativa mayor (VII->VI)"),
            ],
        }
    }
}

/// Sugerencias para el acorde **siguiente** mirando la secuencia anterior:
/// infiere la tonalidad y propone funciones que encajan después del último.
pub fn next_in_context(context: &[Chord]) -> Vec<Suggestion> {
    let Some(&last) = context.last() else {
        return Vec::new();
    };
    let Some(key) = infer_key(context) else {
        return relations(last);
    };
    let Some((deg, _)) = fit_weight(last, key) else {
        return relations(last);
    };
    let mut out: Vec<Suggestion> = Vec::new();
    for &(target, _, label) in next_table(key.minor, deg) {
        let chord = diatonic_chord(key, target);
        if !out.iter().any(|s| s.chord == chord) {
            out.push(sug(label, chord));
        }
        if out.len() >= 4 {
            break;
        }
    }
    if out.is_empty() {
        relations(last)
    } else {
        out
    }
}

fn majorish(q: Quality) -> bool {
    matches!(
        q,
        Quality::Major | Quality::Maj7 | Quality::Dom7 | Quality::Aug
    )
}

fn minorish(q: Quality) -> bool {
    matches!(q, Quality::Minor | Quality::Min7 | Quality::Dim)
}

/// Puntuación de `c` como puente `last -> c -> first` para cerrar el bucle.
fn closing_score(c: Chord, last: Chord, first: Chord, key: Option<Key>) -> f32 {
    let mut s = 0.0f32;
    let dr = (c.root as i32 - first.root as i32).rem_euclid(12);
    let dl = (c.root as i32 - last.root as i32).rem_euclid(12);
    let first_major = majorish(first.quality);
    let first_minor = minorish(first.quality);

    // llegada al primer acorde
    match (dr, c.quality) {
        (7, Quality::Major) => s += 2.8, // V -> I
        (7, Quality::Dom7) => s += 3.1,  // V7 -> I
        (7, Quality::Maj7) => s += 1.2,
        (11, Quality::Dim) => s += 2.3, // vii° -> I
        (1, Quality::Dom7) => s += 2.1, // sustituto tritonal (bII7 -> I)
        _ => {}
    }
    if first_major && dr == 9 && minorish(c.quality) {
        s += 1.6; // relativa menor del primero
    }
    if first_minor && dr == 3 && majorish(c.quality) {
        s += 1.5; // relativa mayor del primero
    }
    if dr == 5
        && matches!(
            first.quality,
            Quality::Major | Quality::Minor | Quality::Maj7 | Quality::Min7
        )
    {
        let qok = if first_major {
            c.quality == Quality::Major
        } else {
            c.quality == Quality::Minor
        };
        if qok {
            s += 0.7; // subdominante del primero
        }
    }
    if dr == 0 && c != first && c.root == first.root {
        s += 0.35; // paralela del primero
    }

    // salida del último acorde: el puente debe seguir una progresión reconocible
    if dl == 5 && matches!(last.quality, Quality::Major | Quality::Dom7 | Quality::Maj7) {
        // el último es dominante de c (V -> I)
        if matches!(
            c.quality,
            Quality::Major | Quality::Minor | Quality::Maj7 | Quality::Min7
        ) {
            s += 1.2;
        }
    }
    if dl == 7 {
        s += 0.35; // último -> subdominante de c
    }
    if dl == 2 || dl == 10 {
        s += 0.2; // movimiento de tono
    }
    if dl == 9 {
        s += 0.25; // caída de tercera menor
    }
    // ii -> V -> I del primero: el último es su superdominante y c su dominante
    if (last.root as i32 - first.root as i32).rem_euclid(12) == 2
        && dr == 7
        && matches!(c.quality, Quality::Major | Quality::Dom7)
    {
        s += 0.9;
    }

    // encaje tonal del puente con la tonalidad de la cinta
    if let Some(k) = key {
        if let Some((deg_c, w)) = fit_weight(c, k) {
            s += 0.6 * w;
            if let Some((deg_l, _)) = fit_weight(last, k) {
                if next_table(k.minor, deg_l)
                    .iter()
                    .any(|(t, _, _)| *t == deg_c)
                {
                    s += 0.7;
                }
            }
        } else {
            s -= 0.2;
        }
    }
    s += match c.quality {
        Quality::Major => 0.25,
        Quality::Dom7 => 0.22,
        Quality::Minor => 0.2,
        Quality::Min7 => 0.12,
        Quality::Maj7 => 0.08,
        Quality::Dim => 0.05,
        _ => 0.0,
    };
    s
}

fn closing_label(c: Chord, last: Chord, first: Chord) -> String {
    let dr = (c.root as i32 - first.root as i32).rem_euclid(12);
    let dl = (c.root as i32 - last.root as i32).rem_euclid(12);
    if dr == 7 && matches!(c.quality, Quality::Major | Quality::Dom7) {
        return if c.quality == Quality::Dom7 {
            format!("dominante 7 de {}", first.name())
        } else {
            format!("dominante de {}", first.name())
        };
    }
    if dr == 11 && c.quality == Quality::Dim {
        return format!("sensible de {}", first.name());
    }
    if dr == 1 && c.quality == Quality::Dom7 {
        return format!("sustituto tritonal de {}", first.name());
    }
    if majorish(first.quality) && dr == 9 && minorish(c.quality) {
        return format!("relativa de {}", first.name());
    }
    if minorish(first.quality) && dr == 3 && majorish(c.quality) {
        return format!("relativa de {}", first.name());
    }
    if dr == 5
        && matches!(
            first.quality,
            Quality::Major | Quality::Minor | Quality::Maj7 | Quality::Min7
        )
    {
        return format!("subdominante de {}", first.name());
    }
    if dr == 0 && c.root == first.root {
        return format!("paralela de {}", first.name());
    }
    if dl == 5 && matches!(last.quality, Quality::Major | Quality::Dom7 | Quality::Maj7) {
        return format!("resuelve {} (V->I)", last.name());
    }
    format!("puente {} -> {}", last.name(), first.name())
}

/// Acordes de cierre para el bucle: puentes `último -> puente -> primero`.
/// Se tienen en cuenta ambos extremos y la tonalidad del bucle.
pub fn closing_in_context(loop_chords: &[Chord]) -> Vec<Suggestion> {
    // un cierre necesita al menos dos acordes (último distinto del primero)
    if loop_chords.len() < 2 {
        return Vec::new();
    }
    let Some(&first) = loop_chords.first() else {
        return Vec::new();
    };
    let Some(&last) = loop_chords.last() else {
        return Vec::new();
    };
    let key = infer_key(loop_chords);
    let mut cands: Vec<(f32, Chord)> = Vec::new();
    for c in Chord::catalog() {
        if c == last || c == first {
            continue;
        }
        let score = closing_score(c, last, first, key);
        if score > 0.0 {
            cands.push((score, c));
        }
    }
    cands.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    let mut out: Vec<Suggestion> = Vec::new();
    for (_, c) in cands {
        let label = closing_label(c, last, first);
        // no repetir la misma función (p. ej. C y Cmaj7 como «relativa de Am»)
        if out.iter().any(|s| s.label == label) {
            continue;
        }
        out.push(Suggestion { label, chord: c });
        if out.len() >= 4 {
            break;
        }
    }
    out
}

/// Puerto de consejo armónico: la app no conoce las reglas, solo este contrato.
pub trait TheoryGuide {
    fn suggestions(&self, chord: Chord) -> Vec<Suggestion>;
    fn catalog(&self, mood: Option<Mood>) -> Vec<Chord>;
    /// Nombre de la tonalidad estimada para un contexto (opcional para dobles).
    fn key_label(&self, _context: &[Chord]) -> Option<String> {
        None
    }
    /// Siguiente acorde según los acordes anteriores.
    fn next_suggestions(&self, context: &[Chord]) -> Vec<Suggestion> {
        context
            .last()
            .map(|&c| self.suggestions(c))
            .unwrap_or_default()
    }
    /// Acordes para cerrar el bucle: último -> cierre -> primero.
    fn closing_suggestions(&self, loop_chords: &[Chord]) -> Vec<Suggestion> {
        loop_chords
            .last()
            .map(|&c| self.suggestions(c))
            .unwrap_or_default()
    }
}

/// Única implementación de producción: las reglas de `relations`, `catalog_for`
/// y la armonía contextual de la cinta.
pub struct BasicTheory;

impl TheoryGuide for BasicTheory {
    fn suggestions(&self, chord: Chord) -> Vec<Suggestion> {
        relations(chord)
    }

    fn catalog(&self, mood: Option<Mood>) -> Vec<Chord> {
        catalog_for(mood)
    }

    fn key_label(&self, context: &[Chord]) -> Option<String> {
        infer_key(context).map(|k| k.name())
    }

    fn next_suggestions(&self, context: &[Chord]) -> Vec<Suggestion> {
        next_in_context(context)
    }

    fn closing_suggestions(&self, loop_chords: &[Chord]) -> Vec<Suggestion> {
        closing_in_context(loop_chords)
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
        let rel = relations(Chord::new(0, Quality::Major));
        let c: Vec<(&str, String)> = rel
            .iter()
            .map(|s| (s.label.as_str(), s.chord.name()))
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
        let rel = relations(Chord::new(9, Quality::Minor));
        let a: Vec<(&str, String)> = rel
            .iter()
            .map(|s| (s.label.as_str(), s.chord.name()))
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
        let rel = relations(Chord::new(2, Quality::Sus4));
        let d: Vec<(&str, String)> = rel
            .iter()
            .map(|s| (s.label.as_str(), s.chord.name()))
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
                vec![sug("fija", Chord::new(0, Quality::Major))]
            }
            fn catalog(&self, _m: Option<Mood>) -> Vec<Chord> {
                Vec::new()
            }
        }
        let g2: Box<dyn TheoryGuide> = Box::new(Fixed);
        assert_eq!(g2.suggestions(c)[0].label, "fija");
        assert!(g2.catalog(None).is_empty());
        // los dobles sin reglas propias caen a `suggestions`
        assert_eq!(g2.next_suggestions(&[c])[0].label, "fija");
        assert_eq!(g2.closing_suggestions(&[c])[0].label, "fija");
        assert!(g2.next_suggestions(&[]).is_empty());
        assert_eq!(g2.key_label(&[c]), None);
    }

    #[test]
    fn tonalidad_se_infiere_por_los_acordes_anteriores() {
        let ch = Chord::new;
        // Am F C G -> se explica mejor en C mayor (G es V)
        let ctx = vec![
            ch(9, Quality::Minor),
            ch(5, Quality::Major),
            ch(0, Quality::Major),
            ch(7, Quality::Major),
        ];
        let k = infer_key(&ctx).unwrap();
        assert_eq!((k.tonic, k.minor), (0, false));
        assert_eq!(k.name(), "C mayor");
        // Am Dm E -> A menor (E es la dominante armónica)
        let ctx2 = vec![
            ch(9, Quality::Minor),
            ch(2, Quality::Minor),
            ch(4, Quality::Major),
        ];
        let k2 = infer_key(&ctx2).unwrap();
        assert_eq!((k2.tonic, k2.minor), (9, true));
        assert_eq!(k2.name(), "A menor");
        assert_eq!(
            infer_key(&[ch(9, Quality::Minor)]).unwrap().name(),
            "A menor"
        );
        assert_eq!(
            infer_key(&[ch(5, Quality::Major)]).unwrap().name(),
            "F mayor"
        );
        assert!(infer_key(&[]).is_none());
        let bt = BasicTheory;
        assert_eq!(bt.key_label(&ctx).as_deref(), Some("C mayor"));
        assert_eq!(bt.key_label(&[]), None);
    }

    #[test]
    fn siguiente_acorde_toma_en_cuenta_los_anteriores() {
        // C F G en C mayor: tras G lo natural es C (V->I) y luego Am (cadencia rota)
        let ctx = vec![
            Chord::new(0, Quality::Major),
            Chord::new(5, Quality::Major),
            Chord::new(7, Quality::Major),
        ];
        let s = next_in_context(&ctx);
        let names: Vec<String> = s.iter().map(|x| x.chord.name()).collect();
        assert_eq!(names, vec!["C", "Am", "F"]);
        assert!(s[0].label.contains("V->I"), "{}", s[0].label);
        assert!(s[1].label.contains("cadencia rota"), "{}", s[1].label);
        // Tras C en C mayor: F (subdominante), G (dominante), Am (relativa), Dm (superdominante)
        let s2 = next_in_context(&[Chord::new(0, Quality::Major)]);
        let names2: Vec<String> = s2.iter().map(|x| x.chord.name()).collect();
        assert_eq!(names2, vec!["F", "G", "Am", "Dm"]);
        assert!(s2[0].label.contains("subdominante"), "{}", s2[0].label);
        assert!(s2[1].label.contains("dominante"), "{}", s2[1].label);
        // En A menor tras Am: Dm, E (mayor armónica), F, G
        let s3 = next_in_context(&[
            Chord::new(9, Quality::Minor),
            Chord::new(2, Quality::Minor),
            Chord::new(4, Quality::Major),
            Chord::new(9, Quality::Minor),
        ]);
        let names3: Vec<String> = s3.iter().map(|x| x.chord.name()).collect();
        assert_eq!(names3, vec!["Dm", "E", "F", "G"]);
        assert!(s3[1].label.contains("dominante (i->V)"), "{}", s3[1].label);
        // una secuencia ajena a la escala cae a las relaciones simples
        let raro = [Chord::new(0, Quality::Aug)];
        assert_eq!(
            next_in_context(&raro)
                .iter()
                .map(|x| x.chord.name())
                .collect::<Vec<_>>(),
            relations(Chord::new(0, Quality::Aug))
                .iter()
                .map(|x| x.chord.name())
                .collect::<Vec<_>>()
        );
        assert!(next_in_context(&[]).is_empty());
        // contexto distinto -> propuestas distintas (toma en cuenta los anteriores)
        let a = next_in_context(&[Chord::new(7, Quality::Major)]);
        let b = next_in_context(&[Chord::new(2, Quality::Minor), Chord::new(7, Quality::Major)]);
        let na: Vec<String> = a.iter().map(|x| x.chord.name()).collect();
        let nb: Vec<String> = b.iter().map(|x| x.chord.name()).collect();
        assert_ne!(na, nb);
        assert_eq!(nb[0], "C"); // Dm -> G -> C (ii–V–I)
    }

    #[test]
    fn acordes_de_cierre_tienen_en_cuenta_ultimo_y_primero() {
        // Bucle Am F C G -> vuelta a Am: puentes G -> ? -> Am
        let loop_chords = vec![
            Chord::new(9, Quality::Minor),
            Chord::new(5, Quality::Major),
            Chord::new(0, Quality::Major),
            Chord::new(7, Quality::Major),
        ];
        let s = closing_in_context(&loop_chords);
        assert_eq!(s.len(), 4);
        let names: Vec<String> = s.iter().map(|x| x.chord.name()).collect();
        assert_eq!(names, vec!["C", "E7", "E", "G#dim"]);
        assert_eq!(s[0].label, "relativa de Am");
        assert_eq!(s[1].label, "dominante 7 de Am");
        assert_eq!(s[2].label, "dominante de Am");
        assert_eq!(s[3].label, "sensible de Am");
        // Bucle C F G Am -> vuelta a C: los primeros cierres son dominantes de C
        let loop2 = vec![
            Chord::new(0, Quality::Major),
            Chord::new(5, Quality::Major),
            Chord::new(7, Quality::Major),
            Chord::new(9, Quality::Minor),
        ];
        let s2 = closing_in_context(&loop2);
        let names2: Vec<String> = s2.iter().map(|x| x.chord.name()).collect();
        assert_eq!(&names2[..2], &["G7", "G"]);
        assert_eq!(s2[0].label, "dominante 7 de C");
        assert_eq!(s2[1].label, "dominante de C");
        // nunca propone el último ni el primero como puente
        for ch in &s2 {
            assert_ne!(ch.chord.name(), "Am");
            assert_ne!(ch.chord.name(), "C");
        }
        assert!(closing_in_context(&[]).is_empty());
        assert!(closing_in_context(&[Chord::new(9, Quality::Minor)]).is_empty());
        assert!(
            closing_in_context(&[Chord::new(9, Quality::Minor), Chord::new(7, Quality::Major)])
                .len()
                >= 1
        );
        let bt = BasicTheory;
        assert_eq!(bt.closing_suggestions(&loop_chords).len(), 4);
    }
}
