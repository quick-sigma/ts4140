use std::f32::consts::TAU;
use std::sync::{Arc, OnceLock};

use serde::{Deserialize, Serialize};

/// Muestras por vuelta de las tablas de onda (una tabal = 2048 puntos).
pub const TABLE_LEN: usize = 2048;
/// Voces de unísono máximas por canal.
pub const MAX_UNISON: usize = 8;
/// Canales del sintetizador.
pub const LAYERS: usize = 3;

/// Una forma de onda periódica (una vuelta) de la que se leen muestras.
#[derive(Clone, Debug)]
pub struct WaveTable {
    pub name: String,
    pub data: Arc<Vec<f32>>,
    /// Ruta del WAV del que salió, si vino de archivo.
    pub origin: Option<String>,
}

impl WaveTable {
    pub fn new(name: impl Into<String>, data: Vec<f32>) -> Self {
        WaveTable {
            name: name.into(),
            data: Arc::new(data),
            origin: None,
        }
    }

    pub fn with_origin(mut self, origin: Option<String>) -> Self {
        self.origin = origin;
        self
    }

    /// Muestra de la onda en una fase (cualquier número real; solo importa la parte fraccionaria).
    pub fn at(&self, phase: f32) -> f32 {
        lookup(&self.data, phase)
    }
}

/// Lee la tabla con interpolación lineal. `phase` puede ser 0..1 o cualquier otro valor.
pub fn lookup(data: &[f32], phase: f32) -> f32 {
    let n = data.len();
    if n == 0 {
        return 0.0;
    }
    let p = phase.rem_euclid(1.0) * n as f32;
    let i = (p.floor() as usize) % n;
    let j = (i + 1) % n;
    let f = p - p.floor();
    data[i] + (data[j] - data[i]) * f
}

fn normalize(mut v: Vec<f32>) -> Vec<f32> {
    let peak = v.iter().fold(0.0f32, |a, &x| a.max(x.abs()));
    if peak > 1e-9 {
        for x in &mut v {
            *x /= peak;
        }
    }
    v
}

fn from_fn(f: impl Fn(f32) -> f32) -> Vec<f32> {
    normalize(
        (0..TABLE_LEN)
            .map(|i| f(i as f32 / TABLE_LEN as f32))
            .collect(),
    )
}

/// Suma de armónicos: (armónico, amplitud, fase en ciclos).
fn harmonics(parts: &[(u32, f32, f32)]) -> Vec<f32> {
    from_fn(|t| {
        parts
            .iter()
            .map(|&(k, a, ph)| a * (TAU * (k as f32 * t + ph)).sin())
            .sum()
    })
}

/// Quita la continua y filtra armónicos por DFT directa (para pulsos y ondas con saltos).
fn bandlimit(raw: &[f32], partials: usize) -> Vec<f32> {
    let n = TABLE_LEN;
    let mean = raw.iter().sum::<f32>() / n as f32;
    let (mut ca, mut cb) = (vec![0.0f32; partials + 1], vec![0.0f32; partials + 1]);
    for k in 1..=partials {
        let (mut sa, mut sb) = (0.0f32, 0.0f32);
        for (i, &x) in raw.iter().enumerate() {
            let th = TAU * k as f32 * i as f32 / n as f32;
            sa += (x - mean) * th.cos();
            sb += (x - mean) * th.sin();
        }
        ca[k] = 2.0 * sa / n as f32;
        cb[k] = 2.0 * sb / n as f32;
    }
    let mut out = vec![0.0f32; n];
    for i in 0..n {
        let mut s = 0.0f32;
        for k in 1..=partials {
            let th = TAU * k as f32 * i as f32 / n as f32;
            s += ca[k] * th.cos() + cb[k] * th.sin();
        }
        out[i] = s;
    }
    normalize(out)
}

static BUILTINS: OnceLock<Vec<WaveTable>> = OnceLock::new();

/// Ocho formas de onda de ejemplo listas para canalizar (una vuelta = 2048 muestras).
pub fn builtin_waves() -> Vec<WaveTable> {
    BUILTINS
        .get_or_init(|| {
            let sine = from_fn(|t| (TAU * t).sin());
            let triangle = harmonics(
                &(1..=9u32)
                    .step_by(2)
                    .map(|k| {
                        let sign = if ((k - 1) / 2) % 2 == 0 { 1.0 } else { -1.0 };
                        (k, sign / (k * k) as f32, 0.0)
                    })
                    .collect::<Vec<_>>(),
            );
            let saw = harmonics(
                &(1..=64u32)
                    .map(|k| (k, 1.0 / k as f32, 0.0))
                    .collect::<Vec<_>>(),
            );
            let square = harmonics(
                &(1..=63u32)
                    .step_by(2)
                    .map(|k| (k, 1.0 / k as f32, 0.0))
                    .collect::<Vec<_>>(),
            );
            let raw_pulse: Vec<f32> = (0..TABLE_LEN)
                .map(|i| {
                    if (i as f32 / TABLE_LEN as f32) < 0.25 {
                        1.0
                    } else {
                        -1.0
                    }
                })
                .collect();
            let pulse = bandlimit(&raw_pulse, 64);
            let organ = harmonics(&[
                (1, 1.0, 0.0),
                (2, 0.55, 0.0),
                (3, 0.42, 0.0),
                (4, 0.28, 0.0),
                (6, 0.2, 0.0),
                (8, 0.14, 0.0),
            ]);
            let glass = harmonics(&[
                (1, 1.0, 0.0),
                (3, 0.42, 0.25),
                (4, 0.3, 0.5),
                (7, 0.22, 0.1),
                (11, 0.14, 0.35),
            ]);
            let voice = harmonics(
                &(1..=12u32)
                    .map(|k| {
                        let w = (1.0 / (k as f32).powf(1.05))
                            * (1.0 + 2.4 * (-(((k as f32 - 4.0) / 1.9).powi(2))).exp());
                        (k, w, k as f32 * 0.13)
                    })
                    .collect::<Vec<_>>(),
            );
            // --- wavetables inventados ---
            // cuerda: armónicos con peine (como una cuerda pulsada)
            let cuerda = harmonics(
                &(1..=28u32)
                    .map(|k| {
                        let w = (1.0 / k as f32) * (0.5 + 0.5 * (k as f32 * 0.9).cos()).max(0.0);
                        (k, w, 0.0)
                    })
                    .collect::<Vec<_>>(),
            );
            // brillo: agudos fuertes y fases repartidas
            let brillo = harmonics(
                &(1..=40u32)
                    .map(|k| {
                        let w = (1.0 / (k as f32).powf(0.65))
                            * (0.4 + 0.6 * (k as f32 * 1.7).sin().abs());
                        (k, w, k as f32 * 0.05)
                    })
                    .collect::<Vec<_>>(),
            );
            // campana: parciales salteados y fases raras
            let campana = harmonics(&[
                (1, 1.0, 0.0),
                (2, 0.35, 0.2),
                (4, 0.55, 0.4),
                (5, 0.3, 0.1),
                (8, 0.22, 0.5),
                (11, 0.16, 0.3),
                (13, 0.1, 0.7),
            ]);
            // coral: dos formantes (armónicos 3 y 8 reforzados)
            let coral = harmonics(
                &(1..=24u32)
                    .map(|k| {
                        let kf = k as f32;
                        let w = (1.0 / kf.powf(0.85))
                            * (0.25
                                + (-((kf - 3.0) / 1.4).powi(2)).exp()
                                + 0.7 * (-((kf - 8.0) / 1.8).powi(2)).exp());
                        (k, w, kf * 0.07)
                    })
                    .collect::<Vec<_>>(),
            );
            // viento: 32 armónicos con amplitudes y fases pseudoaleatorias
            let viento = harmonics(
                &(1..=32u32)
                    .map(|k| {
                        let kf = k as f32;
                        let w = (1.0 / kf.powf(1.1)) * (0.5 + 0.5 * (kf * 2.3).cos());
                        (k, w.abs(), (kf * 0.618_034).fract())
                    })
                    .collect::<Vec<_>>(),
            );
            vec![
                WaveTable::new("seno", sine),
                WaveTable::new("triángulo", triangle),
                WaveTable::new("sierra", saw),
                WaveTable::new("cuadrada", square),
                WaveTable::new("pulso 25%", pulse),
                WaveTable::new("órgano", organ),
                WaveTable::new("vidrio", glass),
                WaveTable::new("voz", voice),
                WaveTable::new("cuerda", cuerda),
                WaveTable::new("brillo", brillo),
                WaveTable::new("campana", campana),
                WaveTable::new("coral", coral),
                WaveTable::new("viento", viento),
            ]
        })
        .clone()
}

/// Categorías de ondas de ejemplo. La cuarta («Tus WAV») son las importadas.
pub const CATEGORIAS: [(&str, &[&str]); 3] = [
    (
        "Ondas base",
        &["seno", "triángulo", "sierra", "cuadrada", "pulso 25%"],
    ),
    ("Ondas compuestas", &["órgano", "vidrio", "voz"]),
    (
        "Wavetables inventados",
        &["cuerda", "brillo", "campana", "coral", "viento"],
    ),
];
pub const CATEGORIA_TUS_WAV: &str = "Tus WAV";

/// Nombre con el que se guarda una tabla importada de un WAV.
pub fn wave_name_for_path(path: &str) -> String {
    let base = path.rsplit('/').next().unwrap_or(path);
    format!("WAV · {base}")
}

/// Ajustes de un canal del sintetizador.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OscLayer {
    /// Onda de ejemplo («sierra», «vidrio»...) o tabla importada («WAV · archivo.wav»).
    pub wave: String,
    /// Volumen del canal, 0..1.
    pub level: f32,
    /// Osciladores desafinados por nota, 1..8.
    pub voices: u32,
    /// Desafinado máximo en cents (0..100).
    pub detune: f32,
    /// Apertura 0..1: atenúa las voces más desafinadas (estrecha el unísono).
    pub spread: f32,
    /// Octava: -2..2.
    pub octave: i32,
    /// Ruta del WAV del que salió esta onda, si vino de archivo.
    pub import: Option<String>,
}

impl Default for OscLayer {
    fn default() -> Self {
        OscLayer {
            wave: "sierra".into(),
            level: 0.6,
            voices: 4,
            detune: 14.0,
            spread: 0.5,
            octave: 0,
            import: None,
        }
    }
}

/// Envolvente de amplitud de las notas (en segundos salvo `sustain`, que es nivel 0..1).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Envelope {
    pub attack: f32,
    pub decay: f32,
    pub sustain: f32,
    pub release: f32,
}

impl Default for Envelope {
    fn default() -> Self {
        Envelope {
            attack: 0.01,
            decay: 0.25,
            sustain: 0.65,
            release: 0.25,
        }
    }
}

/// A qué afecta el LFO.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LfoTarget {
    Afinacion,
    Volumen,
}

impl LfoTarget {
    pub const ALL: [LfoTarget; 2] = [LfoTarget::Afinacion, LfoTarget::Volumen];

    pub fn label(self) -> &'static str {
        match self {
            LfoTarget::Afinacion => "afinación",
            LfoTarget::Volumen => "volumen",
        }
    }
}

/// Ondas disponibles para el LFO.
pub const LFO_WAVES: [&str; 4] = ["seno", "triángulo", "sierra", "cuadrada"];

/// Vibración lenta: sube y baja la afinación (± `depth` × 100 cents) o el volumen (trémolo).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Lfo {
    pub wave: String,
    /// Hz (0.02..40).
    pub rate: f32,
    /// 0..1: en afinación son 0..100 cents y en volumen 0..100 % de trémolo.
    pub depth: f32,
    pub target: LfoTarget,
}

impl Default for Lfo {
    fn default() -> Self {
        Lfo {
            wave: "seno".into(),
            rate: 4.5,
            depth: 0.0,
            target: LfoTarget::Afinacion,
        }
    }
}

/// Valor del LFO (-1..1) en una fase 0..1.
pub fn lfo_shape(wave: &str, phase: f32) -> f32 {
    let p = phase.rem_euclid(1.0);
    match wave {
        "triángulo" => 1.0 - 4.0 * (p - 0.5).abs(),
        "sierra" => 2.0 * p - 1.0,
        "cuadrada" => {
            if p < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
        _ => (TAU * p).sin(),
    }
}

/// Los tres canales mezclados que forman el sonido del instrumento,
/// más su envolvente y su LFO.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SynthPatch {
    pub layers: [OscLayer; LAYERS],
    pub env: Envelope,
    pub lfo: Lfo,
}

impl Default for SynthPatch {
    fn default() -> Self {
        SynthPatch {
            layers: [
                OscLayer {
                    wave: "sierra".into(),
                    level: 0.62,
                    voices: 5,
                    detune: 16.0,
                    spread: 0.6,
                    octave: 0,
                    import: None,
                },
                OscLayer {
                    wave: "cuadrada".into(),
                    level: 0.22,
                    voices: 3,
                    detune: 10.0,
                    spread: 0.5,
                    octave: -1,
                    import: None,
                },
                OscLayer {
                    wave: "seno".into(),
                    level: 0.25,
                    voices: 3,
                    detune: 8.0,
                    spread: 0.4,
                    octave: 1,
                    import: None,
                },
            ],
            env: Envelope::default(),
            lfo: Lfo::default(),
        }
    }
}

/// Sonidos de partida para no empezar de cero («inicial», «gigante», «cristal», «bajo»).
pub fn presets() -> Vec<(&'static str, SynthPatch)> {
    let layer =
        |wave: &str, level: f32, voices: u32, detune: f32, spread: f32, octave: i32| OscLayer {
            wave: wave.into(),
            level,
            voices,
            detune,
            spread,
            octave,
            import: None,
        };
    let mk = |a: OscLayer, b: OscLayer, c: OscLayer| SynthPatch {
        layers: [a, b, c],
        env: Envelope::default(),
        lfo: Lfo::default(),
    };
    let mut crystal = mk(
        layer("vidrio", 0.55, 5, 12.0, 0.8, 0),
        layer("voz", 0.28, 3, 8.0, 0.6, 1),
        layer("seno", 0.24, 2, 4.0, 0.3, 2),
    );
    crystal.lfo = Lfo {
        wave: "seno".into(),
        rate: 5.2,
        depth: 0.1,
        target: LfoTarget::Afinacion,
    };
    vec![
        ("inicial", SynthPatch::default()),
        (
            "gigante",
            mk(
                layer("sierra", 0.66, 8, 26.0, 0.55, 0),
                layer("cuadrada", 0.24, 5, 14.0, 0.5, -1),
                layer("sierra", 0.2, 4, 12.0, 0.5, 1),
            ),
        ),
        ("cristal", crystal),
        (
            "bajo",
            mk(
                layer("cuadrada", 0.68, 3, 7.0, 0.25, -1),
                layer("sierra", 0.34, 2, 9.0, 0.4, -1),
                layer("seno", 0.3, 1, 0.0, 0.0, -2),
            ),
        ),
    ]
}

/// Lo que suena: el parche de 3 canales más las tablas importadas de WAV.
#[derive(Clone, Debug)]
pub struct Sound {
    pub patch: SynthPatch,
    pub extra: Vec<WaveTable>,
}

impl Default for Sound {
    fn default() -> Self {
        Sound {
            patch: SynthPatch::default(),
            extra: Vec::new(),
        }
    }
}

impl Sound {
    pub fn new(patch: SynthPatch) -> Self {
        Sound {
            patch,
            extra: Vec::new(),
        }
    }

    pub fn find_table(&self, name: &str) -> Option<WaveTable> {
        if let Some(t) = self.extra.iter().find(|t| t.name == name) {
            return Some(t.clone());
        }
        builtin_waves().into_iter().find(|t| t.name == name)
    }

    /// Todas las ondas disponibles: las 13 de ejemplo y las importadas.
    pub fn all_tables(&self) -> Vec<WaveTable> {
        let mut all = builtin_waves();
        all.extend(self.extra.iter().cloned());
        all
    }

    /// Categorías para el selector: tres de ejemplo y «Tus WAV» al final.
    pub fn tables_by_category(&self) -> Vec<(&'static str, Vec<WaveTable>)> {
        let builtins = builtin_waves();
        let mut out: Vec<(&'static str, Vec<WaveTable>)> = CATEGORIAS
            .iter()
            .map(|(title, names)| {
                (
                    *title,
                    names
                        .iter()
                        .filter_map(|n| builtins.iter().find(|t| t.name == *n).cloned())
                        .collect(),
                )
            })
            .collect();
        out.push((CATEGORIA_TUS_WAV, self.extra.clone()));
        out
    }

    /// Categoría en la que cae una onda (0..3 para las de ejemplo; 3 = Tus WAV).
    pub fn category_index(&self, wave: &str) -> usize {
        for (i, (_, names)) in CATEGORIAS.iter().enumerate() {
            if names.contains(&wave) {
                return i;
            }
        }
        if self.extra.iter().any(|t| t.name == wave) {
            3
        } else {
            0
        }
    }

    pub fn add_table(&mut self, table: WaveTable) {
        if let Some(t) = self.extra.iter_mut().find(|t| t.name == table.name) {
            *t = table;
        } else {
            self.extra.push(table);
        }
    }

    /// Resuelve la onda de un canal; si el nombre no existe, cae a «seno».
    pub fn resolve(&self) -> ResolvedSound {
        let builtins = builtin_waves();
        let find = |name: &str| -> Arc<Vec<f32>> {
            self.extra
                .iter()
                .find(|t| t.name == name)
                .or_else(|| builtins.iter().find(|t| t.name == name))
                .or_else(|| builtins.iter().find(|t| t.name == "seno"))
                .map(|t| t.data.clone())
                .unwrap_or_else(|| Arc::new(vec![0.0; TABLE_LEN]))
        };
        let layers = [0, 1, 2].map(|i| {
            let l = &self.patch.layers[i];
            let voices = l.voices.clamp(1, MAX_UNISON as u32) as usize;
            let detune = l.detune.clamp(0.0, 100.0);
            let spread = l.spread.clamp(0.0, 1.0);
            let mut ratios = [1.0f32; MAX_UNISON];
            let mut amps = [1.0f32; MAX_UNISON];
            for v in 0..voices {
                let t = if voices == 1 {
                    0.0
                } else {
                    v as f32 / (voices - 1) as f32 * 2.0 - 1.0
                };
                ratios[v] = 2.0_f32.powf(t * detune / 1200.0);
                amps[v] = 1.0 - spread * t.abs() * 0.5;
            }
            ResolvedLayer {
                table: find(&l.wave),
                level: l.level.clamp(0.0, 1.5),
                voices,
                detune,
                spread,
                ratio: 2.0_f32.powf(l.octave.clamp(-2, 2) as f32),
                ratios,
                amps,
                norm: 1.0 / (voices as f32).sqrt(),
            }
        });
        ResolvedSound { layers }
    }
}

/// Canal listo para sintetizar: onda ya cargada y valores ya acotados.
#[derive(Clone, Debug)]
pub struct ResolvedLayer {
    pub table: Arc<Vec<f32>>,
    pub level: f32,
    pub voices: usize,
    pub detune: f32,
    pub spread: f32,
    pub ratio: f32,
    /// Multiplicador de frecuencia de cada voz de unísono (ya desafinada).
    pub ratios: [f32; MAX_UNISON],
    /// Peso de cada voz según lo desafinada que esté (apertura).
    pub amps: [f32; MAX_UNISON],
    /// Normalización de energía del unísono (1/sqrt(voces)).
    pub norm: f32,
}

/// El parche convertido en datos calientes para el hilo de audio.
#[derive(Clone, Debug)]
pub struct ResolvedSound {
    pub layers: [ResolvedLayer; LAYERS],
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hay_trece_ondas_de_ejemplo_en_tres_categorias() {
        let w = builtin_waves();
        assert_eq!(w.len(), 13);
        let names: Vec<&str> = w.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(
            names,
            vec![
                "seno",
                "triángulo",
                "sierra",
                "cuadrada",
                "pulso 25%",
                "órgano",
                "vidrio",
                "voz",
                "cuerda",
                "brillo",
                "campana",
                "coral",
                "viento"
            ]
        );
        for t in &w {
            assert_eq!(t.data.len(), TABLE_LEN, "{}", t.name);
            let peak = t.data.iter().fold(0.0f32, |a, &x| a.max(x.abs()));
            assert!(peak > 0.99 && peak <= 1.0001, "{} pico {peak}", t.name);
            assert!(t.data.iter().any(|&x| x > 0.15), "{}", t.name);
            assert!(t.data.iter().any(|&x| x < -0.15), "{}", t.name);
            assert!(t.data.iter().all(|x| x.is_finite()), "{}", t.name);
            assert!(t.origin.is_none());
        }
        // las categorías cubren todas las ondas de ejemplo, sin repetir
        let mut vistos: Vec<&str> = Vec::new();
        for (_, list) in CATEGORIAS {
            for n in list {
                assert!(names.contains(n), "categoría con onda desconocida: {n}");
                assert!(!vistos.contains(n), "onda repetida en categorías: {n}");
                vistos.push(n);
            }
        }
        assert_eq!(vistos.len(), w.len());
        assert_eq!(CATEGORIAS[0].0, "Ondas base");
        assert_eq!(CATEGORIAS[1].0, "Ondas compuestas");
        assert_eq!(CATEGORIAS[2].0, "Wavetables inventados");
        assert_eq!(CATEGORIAS[2].1.len(), 5);
    }

    #[test]
    fn las_categorias_de_un_sonido_traen_tus_wav_aparte() {
        let mut s = Sound::default();
        let cats = s.tables_by_category();
        assert_eq!(cats.len(), 4);
        assert_eq!(cats[0].0, "Ondas base");
        assert_eq!(cats[0].1.len(), 5);
        assert_eq!(cats[1].1.len(), 3);
        assert_eq!(cats[2].1.len(), 5);
        assert!(cats[3].1.is_empty());
        assert_eq!(cats[3].0, "Tus WAV");
        s.add_table(WaveTable::new("WAV · x.wav", vec![0.5; TABLE_LEN]));
        let cats = s.tables_by_category();
        assert_eq!(cats[3].1.len(), 1);
        assert_eq!(cats[3].1[0].name, "WAV · x.wav");
        assert_eq!(s.category_index("seno"), 0);
        assert_eq!(s.category_index("vidrio"), 1);
        assert_eq!(s.category_index("campana"), 2);
        assert_eq!(s.category_index("WAV · x.wav"), 3);
        assert_eq!(s.category_index("desconocida"), 0);
    }

    #[test]
    fn lookup_interpola_y_da_la_vuelta() {
        let d = vec![0.0, 1.0, 0.0, 0.0];
        assert!((lookup(&d, 0.125) - 0.5).abs() < 1e-6);
        assert!((lookup(&d, 1.125) - 0.5).abs() < 1e-6);
        assert!((lookup(&d, -0.875) - 0.5).abs() < 1e-6);
        assert_eq!(lookup(&d, -0.375), 0.0);
        assert_eq!(lookup(&[], 0.5), 0.0);
    }

    #[test]
    fn patch_por_defecto_tres_canales_con_unison() {
        let p = SynthPatch::default();
        assert_eq!(p.layers.len(), LAYERS);
        assert!(p.layers.iter().all(|l| (1..=8).contains(&l.voices)));
        assert!(p.layers.iter().any(|l| l.voices > 1 && l.detune > 0.0));
        assert!(p.layers[0].level > p.layers[1].level);
    }

    #[test]
    fn resolve_cae_a_seno_si_la_onda_no_existe() {
        let mut s = Sound::default();
        s.patch.layers[0].wave = "no existe".into();
        let r = s.resolve();
        let sine = builtin_waves()
            .into_iter()
            .find(|t| t.name == "seno")
            .unwrap();
        assert_eq!(r.layers[0].table.as_ref(), sine.data.as_ref());
        assert_eq!(r.layers.len(), LAYERS);
    }

    #[test]
    fn resuelve_limites_y_octavas() {
        let mut s = Sound::default();
        s.patch.layers[0].voices = 99;
        s.patch.layers[0].octave = 9;
        s.patch.layers[0].detune = -5.0;
        let r = s.resolve();
        assert_eq!(r.layers[0].voices, MAX_UNISON);
        assert!((r.layers[0].ratio - 4.0).abs() < 1e-5);
        assert_eq!(r.layers[0].detune, 0.0);
    }

    #[test]
    fn tabla_importada_se_encuentra_por_nombre() {
        let mut s = Sound::default();
        s.add_table(WaveTable::new("WAV · x.wav", vec![0.5; TABLE_LEN]));
        let t = s.find_table("WAV · x.wav").unwrap();
        assert!((t.at(0.3) - 0.5).abs() < 1e-6);
        assert!(s.find_table("nada").is_none());
        assert_eq!(s.all_tables().len(), 14);
        s.add_table(WaveTable::new("WAV · x.wav", vec![0.25; TABLE_LEN]));
        assert_eq!(s.all_tables().len(), 14);
        assert_eq!(s.find_table("WAV · x.wav").unwrap().at(0.3), 0.25);
    }

    #[test]
    fn presets_listos() {
        let ps = presets();
        assert_eq!(ps.len(), 4);
        assert_eq!(ps[0].0, "inicial");
        assert!(ps.iter().any(|(n, _)| *n == "gigante"));
        assert!(ps
            .iter()
            .all(|(_, p)| p.layers.iter().all(|l| l.voices <= 8)));
    }

    #[test]
    fn el_json_del_parche_da_la_vuelta_y_aguanta_campos_nuevos() {
        let p = presets()[1].1.clone();
        let j = serde_json::to_string(&p).unwrap();
        let back: SynthPatch = serde_json::from_str(&j).unwrap();
        assert_eq!(p, back);
        let old: SynthPatch = serde_json::from_str("{}").unwrap();
        assert_eq!(old, SynthPatch::default());
    }
}
