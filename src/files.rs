use std::path::{Path, PathBuf};

use crate::sound::{wave_name_for_path, Sound, WaveTable};

/// Sonido de una partitura: su parche más las tablas importadas que aún se puedan leer.
pub fn sound_from_score(score: &crate::score::Score) -> Sound {
    let mut sound = Sound::new(score.synth.clone());
    for l in &score.synth.layers {
        if let Some(path) = &l.import {
            if let Ok(t) = load_table(path) {
                sound.add_table(t);
            }
        }
    }
    sound
}

/// Entrada de un navegador de archivos muy simple (solo carpetas y `.wav`).
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub name: String,
    pub is_dir: bool,
    pub path: String,
}

/// Carga un WAV y lo convierte en tabla de una vuelta. Devuelve (nombre, 2048 muestras).
pub fn wav_table(path: &str) -> Result<(String, Vec<f32>), String> {
    let bytes = std::fs::read(path).map_err(|e| format!("no se pudo leer {path}: {e}"))?;
    let table = crate::wav::wav_to_table(&bytes).map_err(|e| format!("{path}: {e}"))?;
    Ok((wave_name_for_path(path), table))
}

/// Igual que `wav_table` pero ya empaquetada como `WaveTable`.
pub fn load_table(path: &str) -> Result<WaveTable, String> {
    let (name, data) = wav_table(path)?;
    Ok(WaveTable::new(name, data).with_origin(Some(path.to_string())))
}

/// Carpeta por defecto del navegador: `assets/ondas` si existe, si no la carpeta actual.
pub fn browser_start() -> PathBuf {
    let demo = PathBuf::from("assets/ondas");
    if demo.is_dir() {
        return demo;
    }
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

/// Lista carpetas y WAV de un directorio; incluye `..` para subir.
pub fn list_dir(dir: &Path) -> Vec<Entry> {
    let mut dirs = Vec::new();
    let mut files = Vec::new();
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let path = e.path();
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with('.') {
                continue;
            }
            if path.is_dir() {
                dirs.push(Entry {
                    name,
                    is_dir: true,
                    path: path.to_string_lossy().to_string(),
                });
            } else if name.to_lowercase().ends_with(".wav") {
                files.push(Entry {
                    name,
                    is_dir: false,
                    path: path.to_string_lossy().to_string(),
                });
            }
        }
    }
    dirs.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    files.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    let mut out = Vec::new();
    if let Some(parent) = dir.parent() {
        if !parent.as_os_str().is_empty() {
            out.push(Entry {
                name: "..".into(),
                is_dir: true,
                path: parent.to_string_lossy().to_string(),
            });
        }
    }
    out.extend(dirs);
    out.extend(files);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cargar_una_onda_wav_real() {
        let t = load_table("assets/ondas/vidrio.wav").expect("assets/ondas/vidrio.wav");
        assert_eq!(t.name, "WAV · vidrio.wav");
        assert_eq!(t.data.len(), crate::sound::TABLE_LEN);
        let peak = t.data.iter().fold(0.0f32, |a, &x| a.max(x.abs()));
        assert!((peak - 1.0).abs() < 1e-3, "pico {peak}");
        let err = load_table("assets/ondas/no_existe.wav").unwrap_err();
        assert!(err.contains("no se pudo leer"), "{err}");
    }

    #[test]
    fn nombre_de_onda_desde_ruta() {
        assert_eq!(
            wave_name_for_path("/home/x/ondas/vidrio.wav"),
            "WAV · vidrio.wav"
        );
        assert_eq!(wave_name_for_path("bajo.wav"), "WAV · bajo.wav");
    }

    #[test]
    fn list_dir_muestra_wav_y_carpetas() {
        let dir = std::env::temp_dir().join(format!("ts4140_dir_{}", std::process::id()));
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join("b.wav"), b"x").unwrap();
        std::fs::write(dir.join("a.WAV"), b"x").unwrap();
        std::fs::write(dir.join("notas.txt"), b"x").unwrap();
        let list = list_dir(&dir);
        let names: Vec<&str> = list.iter().map(|e| e.name.as_str()).collect();
        assert!(names.contains(&".."));
        assert!(names.contains(&"sub"));
        assert!(names.contains(&"a.WAV"));
        assert!(names.contains(&"b.wav"));
        assert!(!names.contains(&"notas.txt"));
        assert!(list.iter().all(|e| std::path::Path::new(&e.path).exists()));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
