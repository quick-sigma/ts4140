use std::cell::RefCell;
use std::fmt;
use std::path::{Path, PathBuf};

use crate::score::Score;

#[derive(Debug, Clone, PartialEq)]
pub enum StoreError {
    Io(String),
    Parse(String),
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StoreError::Io(e) => write!(f, "no se pudo leer/escribir: {e}"),
            StoreError::Parse(e) => write!(f, "partitura ilegible: {e}"),
        }
    }
}

/// Puerto de persistencia de la partitura.
/// `load` devuelve `Ok(None)` cuando no hay nada guardado todavía (primera vez).
pub trait ScoreStore {
    fn load(&self) -> Result<Option<Score>, StoreError>;
    fn save(&self, score: &Score) -> Result<(), StoreError>;
}

/// Adaptador JSON en fichero.
pub struct JsonFileStore {
    path: PathBuf,
}

impl JsonFileStore {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        JsonFileStore { path: path.into() }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl ScoreStore for JsonFileStore {
    fn load(&self) -> Result<Option<Score>, StoreError> {
        if !self.path.exists() {
            return Ok(None);
        }
        let text =
            std::fs::read_to_string(&self.path).map_err(|e| StoreError::Io(e.to_string()))?;
        serde_json::from_str(&text)
            .map(Some)
            .map_err(|e| StoreError::Parse(e.to_string()))
    }

    fn save(&self, score: &Score) -> Result<(), StoreError> {
        let text =
            serde_json::to_string_pretty(score).map_err(|e| StoreError::Parse(e.to_string()))?;
        std::fs::write(&self.path, text).map_err(|e| StoreError::Io(e.to_string()))
    }
}

/// Adaptador en memoria (tests y modo sin disco).
#[derive(Default)]
pub struct MemoryStore {
    slot: RefCell<Option<Score>>,
}

impl MemoryStore {
    pub fn new() -> Self {
        Self::default()
    }
}

impl ScoreStore for MemoryStore {
    fn load(&self) -> Result<Option<Score>, StoreError> {
        Ok(self.slot.borrow().clone())
    }

    fn save(&self, score: &Score) -> Result<(), StoreError> {
        *self.slot.borrow_mut() = Some(score.clone());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn tmp(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("ts4140_{}_{}.json", name, std::process::id()))
    }

    #[test]
    fn cargar_sin_archivo_devuelve_none() {
        let path = tmp("no_existe");
        let _ = std::fs::remove_file(&path);
        let store = JsonFileStore::new(&path);
        assert_eq!(store.load(), Ok(None));
    }

    #[test]
    fn guardar_y_cargar_ida_y_vuelta() {
        let path = tmp("ida_vuelta");
        let store = JsonFileStore::new(&path);
        let s = Score::default();
        store.save(&s).unwrap();
        let back = store.load().unwrap();
        std::fs::remove_file(&path).unwrap();
        assert_eq!(back, Some(s));
        assert_eq!(store.path(), path.as_path());
    }

    #[test]
    fn json_invalido_es_error_de_parseo() {
        let path = tmp("roto");
        std::fs::write(&path, "{ esto no es json").unwrap();
        let store = JsonFileStore::new(&path);
        let err = store.load().unwrap_err();
        std::fs::remove_file(&path).unwrap();
        assert!(matches!(err, StoreError::Parse(_)), "{err:?}");
        assert!(format!("{err}").contains("ilegible"));
    }

    #[test]
    fn memory_store_guarda_en_memoria() {
        let store = MemoryStore::new();
        assert_eq!(store.load(), Ok(None));
        let s = Score::default();
        store.save(&s).unwrap();
        assert_eq!(store.load(), Ok(Some(s)));
    }
}
