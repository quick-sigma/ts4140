use crate::audio::AudioOut;
use crate::engine;
use crate::score::{Score, TapeEdit, MAX_SLOTS};
use crate::sound::{Sound, SynthPatch, WaveTable};
use crate::store::ScoreStore;
use crate::theory::{Chord, Mood, Suggestion, TheoryGuide};

/// Datos de la aplicación que la vista lee y pinta. Sin egui ni cpal.
pub struct AppState {
    pub score: Score,
    pub mood: Option<Mood>,
    pub first_run: bool,
    pub status: String,
    /// Tablas de onda importadas de WAV que no viven en el JSON de la partitura.
    pub extra: Vec<WaveTable>,
}

/// Servicio de aplicación: dueño de los tres puertos y de todas las acciones con efecto.
pub struct Session {
    pub state: AppState,
    audio: Box<dyn AudioOut>,
    store: Box<dyn ScoreStore>,
    theory: Box<dyn TheoryGuide>,
    dirty: bool,
}

impl Session {
    pub fn new(
        state: AppState,
        audio: Box<dyn AudioOut>,
        store: Box<dyn ScoreStore>,
        theory: Box<dyn TheoryGuide>,
    ) -> Self {
        let s = Session {
            state,
            audio,
            store,
            theory,
            dirty: false,
        };
        s.push_program();
        s.push_sound();
        s
    }

    fn push_program(&self) {
        self.audio.set_program(engine::compile(&self.state.score));
    }

    /// Sonido actual (parche de 3 canales + ondas importadas).
    pub fn sound(&self) -> Sound {
        Sound {
            patch: self.state.score.synth.clone(),
            extra: self.state.extra.clone(),
        }
    }

    fn push_sound(&self) {
        self.audio.set_sound(&self.sound());
    }

    /// El sonido cambió: se manda al audio (en caliente) y queda pendiente de guardar.
    pub fn synth_changed(&mut self) {
        self.dirty = true;
        self.push_sound();
    }

    pub fn apply_preset(&mut self, patch: SynthPatch) {
        self.state.score.synth = patch;
        self.synth_changed();
    }

    /// Guarda una onda importada de un WAV y la asigna al canal indicado.
    pub fn load_wave(&mut self, layer: usize, name: String, data: Vec<f32>, path: String) {
        self.state.extra.retain(|t| t.name != name);
        self.state.extra.push(WaveTable::new(name.clone(), data));
        if let Some(l) = self.state.score.synth.layers.get_mut(layer) {
            l.wave = name;
            l.import = Some(path);
        }
        self.synth_changed();
    }

    // --- teclado de prueba ---
    pub fn key_down(&mut self, midi: i32) {
        self.audio.note_on(midi);
    }

    pub fn key_up(&mut self, midi: i32) {
        self.audio.note_off(midi);
    }

    // --- transporte ---
    pub fn playing(&self) -> bool {
        self.audio.playing()
    }

    pub fn toggle_play(&mut self) {
        let now = self.playing();
        self.audio.set_playing(!now);
    }

    pub fn step(&self) -> u64 {
        self.audio.step()
    }

    // --- edición de la cinta ---
    /// Aplica una edición; si cambia algo, recompila y manda el programa al audio.
    pub fn apply(&mut self, edit: TapeEdit) -> bool {
        let needs_room = matches!(edit, TapeEdit::Append(_) | TapeEdit::Insert { .. });
        let changed = self.state.score.edit(edit);
        if changed {
            self.dirty = true;
            self.push_program();
        } else if needs_room && self.state.score.slots.len() >= MAX_SLOTS {
            self.state.status = format!("la cinta está llena ({} acordes)", MAX_SLOTS);
        }
        changed
    }

    pub fn add_chord(&mut self, chord: Chord) -> bool {
        self.apply(TapeEdit::Append(chord))
    }

    pub fn insert_chord(&mut self, chord: Chord, index: usize) -> bool {
        self.apply(TapeEdit::Insert { index, chord })
    }

    pub fn remove_at(&mut self, index: usize) -> bool {
        self.apply(TapeEdit::Remove(index))
    }

    pub fn move_slot(&mut self, from: usize, to_without: usize) -> bool {
        self.apply(TapeEdit::Move { from, to_without })
    }

    pub fn set_beats(&mut self, index: usize, beats: u32) -> bool {
        self.apply(TapeEdit::SetBeats { index, beats })
    }

    pub fn next_style(&mut self, index: usize) -> bool {
        self.apply(TapeEdit::NextStyle(index))
    }

    pub fn set_head(&mut self, start: usize, len: usize) -> bool {
        self.apply(TapeEdit::SetHead { start, len })
    }

    // --- ajustes de vista ---
    pub fn set_mood(&mut self, mood: Option<Mood>) {
        self.state.mood = mood;
    }

    pub fn dismiss_help(&mut self) {
        self.state.first_run = false;
        // Darse por enterado también cuenta como cambio: así el primer arranque ya
        // deja ts4140.json y la tarjeta no vuelve a salir la próxima vez.
        self.dirty = true;
    }

    /// Guarda si hubo cambios. La vista lo llama cuando no hay ningún arrastre en curso.
    pub fn save_if_dirty(&mut self) {
        if !self.dirty {
            return;
        }
        match self.store.save(&self.state.score) {
            Ok(()) => self.dirty = false,
            Err(e) => self.state.status = format!("no se pudo guardar: {e}"),
        }
    }

    // --- lectura para la vista ---
    pub fn catalog(&self) -> Vec<Chord> {
        self.theory.catalog(self.state.mood)
    }

    /// Acorde de referencia para "combina con": el que suena bajo el cabezal si está
    /// reproduciendo; si no, el último del bucle. `loop_step` es el paso dentro del bucle.
    pub fn reference_chord(&self, loop_step: u32) -> Option<Chord> {
        let (hs, hl) = engine::head_range(&self.state.score);
        if hl == 0 {
            return None;
        }
        if self.playing() {
            let mut acc = 0u32;
            for k in 0..hl {
                let sp = self.state.score.slots[hs + k].span();
                if loop_step >= acc && loop_step < acc + sp {
                    return Some(self.state.score.slots[hs + k].chord);
                }
                acc += sp;
            }
        }
        Some(self.state.score.slots[hs + hl - 1].chord)
    }

    pub fn suggestions(&self, loop_step: u32) -> Vec<Suggestion> {
        match self.reference_chord(loop_step) {
            Some(c) => self.theory.suggestions(c),
            None => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Program;
    use crate::score::Style;
    use crate::store::StoreError;
    use crate::theory::{Quality, Suggestion};
    use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
    use std::sync::{Arc, Mutex};

    #[derive(Default)]
    struct FakeAudioState {
        playing: AtomicBool,
        pushes: AtomicU32,
        sounds: AtomicU32,
        notes: Mutex<Vec<(i32, bool)>>,
        program: Mutex<Option<Program>>,
        step: AtomicU64,
    }

    struct FakeAudio(Arc<FakeAudioState>);

    impl AudioOut for FakeAudio {
        fn set_program(&self, p: Program) {
            *self.0.program.lock().unwrap() = Some(p);
            self.0.pushes.fetch_add(1, Ordering::Relaxed);
        }
        fn set_playing(&self, v: bool) {
            self.0.playing.store(v, Ordering::Relaxed);
        }
        fn playing(&self) -> bool {
            self.0.playing.load(Ordering::Relaxed)
        }
        fn step(&self) -> u64 {
            self.0.step.load(Ordering::Relaxed)
        }
        fn set_sound(&self, _sound: &Sound) {
            self.0.sounds.fetch_add(1, Ordering::Relaxed);
        }
        fn note_on(&self, midi: i32) {
            self.0.notes.lock().unwrap().push((midi, true));
        }
        fn note_off(&self, midi: i32) {
            self.0.notes.lock().unwrap().push((midi, false));
        }
    }

    #[derive(Default)]
    struct MemStore {
        saved: Mutex<Vec<Score>>,
    }

    struct SharedStore(Arc<MemStore>);

    impl ScoreStore for SharedStore {
        fn load(&self) -> Result<Option<Score>, StoreError> {
            Ok(None)
        }
        fn save(&self, s: &Score) -> Result<(), StoreError> {
            self.0.saved.lock().unwrap().push(s.clone());
            Ok(())
        }
    }

    struct StubTheory;

    impl TheoryGuide for StubTheory {
        fn suggestions(&self, c: Chord) -> Vec<Suggestion> {
            vec![Suggestion {
                label: "stub",
                chord: Chord::new((c.root + 7) % 12, Quality::Major),
            }]
        }
        fn catalog(&self, mood: Option<Mood>) -> Vec<Chord> {
            if mood.is_none() {
                vec![Chord::new(0, Quality::Major)]
            } else {
                vec![]
            }
        }
    }

    fn session(score: Score) -> (Session, Arc<FakeAudioState>, Arc<MemStore>) {
        let a = Arc::new(FakeAudioState::default());
        let m = Arc::new(MemStore::default());
        let state = AppState {
            score,
            mood: None,
            first_run: false,
            status: String::new(),
            extra: Vec::new(),
        };
        let s = Session::new(
            state,
            Box::new(FakeAudio(a.clone())),
            Box::new(SharedStore(m.clone())),
            Box::new(StubTheory),
        );
        (s, a, m)
    }

    #[test]
    fn nueva_sesion_manda_el_programa_y_no_guarda() {
        let (_s, a, m) = session(Score::default());
        assert_eq!(a.pushes.load(Ordering::Relaxed), 1);
        assert!(m.saved.lock().unwrap().is_empty());
    }

    #[test]
    fn anadir_recompila_y_guarda_solo_al_hacer_save_if_dirty() {
        let (mut s, a, m) = session(Score::default());
        assert!(s.add_chord(Chord::new(2, Quality::Minor))); // Dm
        assert_eq!(a.pushes.load(Ordering::Relaxed), 2);
        assert!(m.saved.lock().unwrap().is_empty());
        s.save_if_dirty();
        assert_eq!(m.saved.lock().unwrap().len(), 1);
        s.save_if_dirty();
        assert_eq!(m.saved.lock().unwrap().len(), 1); // nada nuevo: no reescribe
        assert_eq!(s.state.score.slots.last().unwrap().chord.name(), "Dm");
    }

    #[test]
    fn cinta_llena_avisa_y_no_toca_el_audio() {
        let (mut s, a, _m) = session(Score::default());
        while s.state.score.slots.len() < MAX_SLOTS {
            assert!(s.add_chord(Chord::new(0, Quality::Major)));
        }
        let pushes = a.pushes.load(Ordering::Relaxed);
        assert!(!s.add_chord(Chord::new(0, Quality::Major)));
        assert!(s.state.status.contains("llena"));
        assert_eq!(a.pushes.load(Ordering::Relaxed), pushes);
    }

    #[test]
    fn ediciones_de_estilo_duracion_y_cabezal() {
        let (mut s, a, _m) = session(Score::default());
        assert!(s.next_style(0));
        assert_eq!(s.state.score.slots[0].style, Style::Nota); // el 0 de la demo es Am en Arpegio
        assert!(s.set_beats(0, 99));
        assert_eq!(s.state.score.slots[0].beats, 8);
        assert!(s.set_head(1, 2));
        assert_eq!((s.state.score.head_start, s.state.score.head_len), (1, 2));
        assert!(!s.remove_at(99));
        assert!(s.remove_at(0));
        assert_eq!(s.state.score.slots.len(), 4);
        assert_eq!(a.pushes.load(Ordering::Relaxed), 5); // inicial + 3 cambios válidos + el borrado
    }

    #[test]
    fn transporte_y_acorde_de_referencia() {
        let (mut s, _a, _m) = session(Score::default());
        assert!(!s.playing());
        s.toggle_play();
        assert!(s.playing());
        s.toggle_play();
        assert!(!s.playing());
        // Parado: la referencia es el último acorde del bucle (G, bucle 0..4 de 5).
        assert_eq!(s.reference_chord(0).unwrap().name(), "G");
        let sug = s.suggestions(0);
        assert_eq!(sug.len(), 1);
        assert_eq!(sug[0].label, "stub");
        // Reproduciendo: manda el acorde bajo el paso del bucle.
        s.toggle_play();
        assert_eq!(s.reference_chord(0).unwrap().name(), "Am");
        assert_eq!(s.reference_chord(16).unwrap().name(), "F");
        assert_eq!(s.reference_chord(32).unwrap().name(), "C");
        assert_eq!(s.reference_chord(48).unwrap().name(), "G");
    }

    #[test]
    fn mood_filtra_el_catalogo_y_la_ayuda_se_descarta() {
        let (mut s, _a, _m) = session(Score::default());
        assert_eq!(s.catalog().len(), 1); // stub sin filtro
        s.set_mood(Some(Mood::Triste));
        assert_eq!(s.catalog().len(), 0); // stub con filtro
        s.state.first_run = true;
        s.dismiss_help();
        assert!(!s.state.first_run);
    }

    #[test]
    fn el_sintetizador_se_manda_al_audio_y_se_guarda() {
        let (mut s, a, m) = session(Score::default());
        assert_eq!(a.sounds.load(Ordering::Relaxed), 1); // sonido inicial
        assert!(m.saved.lock().unwrap().is_empty());
        s.state.score.synth.layers[0].voices = 7;
        s.synth_changed();
        assert_eq!(a.sounds.load(Ordering::Relaxed), 2);
        assert!(m.saved.lock().unwrap().is_empty());
        s.save_if_dirty();
        let saved = m.saved.lock().unwrap();
        assert_eq!(saved.len(), 1);
        assert_eq!(saved[0].synth.layers[0].voices, 7);
    }

    #[test]
    fn el_teclado_reenvia_notas() {
        let (mut s, a, _m) = session(Score::default());
        s.key_down(60);
        s.key_down(64);
        s.key_up(60);
        assert_eq!(
            &*a.notes.lock().unwrap(),
            &[(60, true), (64, true), (60, false)]
        );
    }

    #[test]
    fn importar_una_onda_la_asigna_al_canal_y_al_sonido() {
        let (mut s, a, _m) = session(Score::default());
        s.load_wave(
            1,
            "WAV · x.wav".into(),
            vec![0.25; crate::sound::TABLE_LEN],
            "/tmp/x.wav".into(),
        );
        assert_eq!(s.state.score.synth.layers[1].wave, "WAV · x.wav");
        assert_eq!(
            s.state.score.synth.layers[1].import.as_deref(),
            Some("/tmp/x.wav")
        );
        assert_eq!(s.state.extra.len(), 1);
        assert!(s.sound().find_table("WAV · x.wav").is_some());
        assert_eq!(a.sounds.load(Ordering::Relaxed), 2);
    }

    #[test]
    fn presets_cambian_el_parche_y_avisan_al_audio() {
        let (mut s, a, _m) = session(Score::default());
        let (_, patch) = crate::sound::presets().into_iter().nth(1).unwrap();
        s.apply_preset(patch.clone());
        assert_eq!(s.state.score.synth, patch);
        assert_eq!(a.sounds.load(Ordering::Relaxed), 2);
    }
}
