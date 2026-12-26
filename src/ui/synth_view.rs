use std::ops::RangeInclusive;

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Layout, Pos2, Rect, Sense, Stroke, StrokeKind,
    UiBuilder,
};

use crate::files;
use crate::sound::{self, lfo_shape, lookup, Envelope, Lfo, LfoTarget, LFO_WAVES};

use super::App;

const CH_COLORS: [Color32; 3] = [
    Color32::from_rgb(160, 175, 255),
    Color32::from_rgb(255, 200, 110),
    Color32::from_rgb(120, 225, 170),
];
const CH_NAMES: [&str; 3] = ["A", "B", "C"];
const TEAL: Color32 = Color32::from_rgb(90, 220, 200);
const PURPLE: Color32 = Color32::from_rgb(190, 150, 255);
const TEXT: Color32 = Color32::from_rgb(232, 237, 246);
const MUTED: Color32 = Color32::from_rgb(126, 136, 156);
const CARD_BG: Color32 = Color32::from_rgb(22, 25, 34);
const CARD_LINE: Color32 = Color32::from_rgb(40, 45, 60);
const WELL_BG: Color32 = Color32::from_rgb(15, 18, 25);
const WHITE_KEY: Color32 = Color32::from_rgb(238, 241, 248);
const INK: Color32 = Color32::from_rgb(18, 22, 30);

/// Teclado de dos octavas: Do3 (48) .. Si4 (71).
const KB_LO: i32 = 48;
const KB_HI: i32 = 71;
const KB_WHITES: usize = 14;

fn solfege(semi: i32) -> &'static str {
    match semi {
        0 => "Do",
        2 => "Re",
        4 => "Mi",
        5 => "Fa",
        7 => "Sol",
        9 => "La",
        11 => "Si",
        _ => "",
    }
}

fn is_black(midi: i32) -> bool {
    matches!(midi % 12, 1 | 3 | 6 | 8 | 10)
}

/// Tarjeta estilo Vital: fondo oscuro, borde fino, punto de acento y título.
fn card<R>(
    ui: &mut egui::Ui,
    rect: Rect,
    accent: Color32,
    title: &str,
    subtitle: &str,
    body: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let p = ui.painter_at(rect);
    p.rect_filled(rect, CornerRadius::same(12), CARD_BG);
    p.rect_stroke(
        rect,
        CornerRadius::same(12),
        Stroke::new(1.0, CARD_LINE),
        StrokeKind::Inside,
    );
    p.circle_filled(
        egui::pos2(rect.left() + 19.0, rect.top() + 18.0),
        5.0,
        accent,
    );
    p.text(
        egui::pos2(rect.left() + 32.0, rect.top() + 18.0),
        Align2::LEFT_CENTER,
        title,
        FontId::proportional(15.0),
        TEXT,
    );
    if !subtitle.is_empty() {
        p.text(
            egui::pos2(rect.right() - 14.0, rect.top() + 18.0),
            Align2::RIGHT_CENTER,
            subtitle,
            FontId::proportional(11.0),
            Color32::from_gray(140),
        );
    }
    let inner = Rect::from_min_max(
        egui::pos2(rect.left() + 14.0, rect.top() + 34.0),
        egui::pos2(rect.right() - 14.0, rect.bottom() - 10.0),
    );
    let mut child = ui.new_child(
        UiBuilder::new()
            .id_salt(title)
            .max_rect(inner)
            .layout(Layout::top_down(egui::Align::Min)),
    );
    child.set_clip_rect(inner);
    body(&mut child)
}

/// Etiqueta + valor + deslizador corto (el "mando" del panel).
fn mini_slider(
    ui: &mut egui::Ui,
    w: f32,
    label: &str,
    v: &mut f32,
    range: RangeInclusive<f32>,
    unit: &str,
    decimals: usize,
) {
    ui.allocate_ui_with_layout(
        egui::vec2(w, 34.0),
        Layout::top_down(egui::Align::Min),
        |ui| {
            ui.spacing_mut().item_spacing = egui::vec2(2.0, 1.0);
            ui.spacing_mut().interact_size.y = 15.0;
            ui.spacing_mut().slider_width = (w - 10.0).max(24.0);
            ui.label(
                egui::RichText::new(format!("{label} {:.*}{unit}", decimals, *v))
                    .size(10.0)
                    .color(MUTED),
            );
            ui.add(egui::Slider::new(v, range).show_value(false));
        },
    );
}

fn step_wave(current: &str, names: &[String], dir: i32) -> Option<String> {
    if names.is_empty() {
        return None;
    }
    let i = names.iter().position(|n| n == current).unwrap_or(0) as i32;
    let n = names.len() as i32;
    names.get((i + dir).rem_euclid(n) as usize).cloned()
}

fn step_lfo(current: &str, dir: i32) -> String {
    let i = LFO_WAVES.iter().position(|n| *n == current).unwrap_or(0) as i32;
    let n = LFO_WAVES.len() as i32;
    LFO_WAVES[(i + dir).rem_euclid(n) as usize].to_string()
}

impl App {
    /// Pestaña 1: sintetizador de 3 canales + envolvente + LFO, estilo Vital.
    pub(super) fn synth_tab(&mut self, ui: &mut egui::Ui) {
        let mut changed = false;
        let mut import_clicked: Option<usize> = None;
        let mut do_import: Option<(usize, String)> = None;
        let snap = self.session.sound();
        let wave_names: Vec<String> = snap.all_tables().into_iter().map(|t| t.name).collect();

        // --- barra superior: sonidos de partida y pista del WAV ---
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("SONIDO DE PARTIDA")
                    .size(10.0)
                    .color(MUTED),
            );
            for (name, patch) in sound::presets() {
                if ui
                    .add(
                        egui::Button::new(egui::RichText::new(name).size(12.0).color(TEXT))
                            .fill(Color32::from_rgb(30, 34, 46)),
                    )
                    .on_hover_text(
                        "cambia los 3 canales de golpe (se oye al momento si la cinta suena)",
                    )
                    .clicked()
                {
                    self.session.apply_preset(patch);
                }
            }
            ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new("arrastra un .wav a la ventana o usa «WAV…» en un canal")
                        .size(11.0)
                        .color(Color32::from_gray(118)),
                );
            });
        });
        ui.add_space(6.0);

        // --- columnas: canales (izq) | envolvente + LFO (der) ---
        let avail = ui.available_size();
        let (area, _) =
            ui.allocate_exact_size(egui::vec2(avail.x, avail.y.max(220.0)), Sense::hover());
        let gap = 8.0;
        let right_w = (area.width() * 0.34).clamp(300.0, 420.0);
        let left_w = (area.width() - right_w - gap).max(240.0);
        let left = Rect::from_min_size(area.min, egui::vec2(left_w, area.height()));
        let right = Rect::from_min_max(egui::pos2(left.right() + gap, area.top()), area.max);
        let card_h = ((area.height() - 2.0 * gap) / 3.0).max(96.0);
        for ch in 0..3 {
            let rect = Rect::from_min_size(
                egui::pos2(left.left(), left.top() + ch as f32 * (card_h + gap)),
                egui::vec2(left_w, card_h),
            );
            self.osc_card(ui, ch, rect, &wave_names, &mut import_clicked, &mut changed);
        }
        let env_h = ((area.height() - gap) * 0.55).max(150.0);
        let env_rect = Rect::from_min_size(right.min, egui::vec2(right.width(), env_h));
        let lfo_rect =
            Rect::from_min_max(egui::pos2(right.left(), env_rect.bottom() + gap), right.max);
        self.env_card(ui, env_rect, &mut changed);
        if let Some(layer) = self.import_layer {
            self.browser_card(ui, lfo_rect, layer, &mut do_import);
        } else {
            self.lfo_card(ui, lfo_rect, &mut changed);
        }

        if let Some(ch) = import_clicked {
            self.import_layer = Some(ch);
            self.focus_channel = ch;
            self.browser_dir = files::browser_start();
        }
        if let Some(path) = dropped_wav(ui.ctx()) {
            do_import = Some((self.focus_channel, path));
        }
        if changed {
            self.session.synth_changed();
        }
        if let Some((layer, path)) = do_import {
            self.load_wav_into(layer, &path);
        }
    }

    fn osc_card(
        &mut self,
        ui: &mut egui::Ui,
        ch: usize,
        rect: Rect,
        wave_names: &[String],
        import_clicked: &mut Option<usize>,
        changed: &mut bool,
    ) {
        let orig = self.session.state.score.synth.layers[ch].clone();
        let mut layer = orig.clone();
        let snap = self.session.sound();
        let table = snap.find_table(&layer.wave).map(|t| t.data);
        let subtitle = if self.focus_channel == ch {
            "destino WAV"
        } else {
            ""
        };
        let color = CH_COLORS[ch];
        card(
            ui,
            rect,
            color,
            &format!("Canal {}", CH_NAMES[ch]),
            subtitle,
            |ui| {
                let inner_h = ui.available_height();
                ui.spacing_mut().item_spacing = egui::vec2(6.0, 2.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(4.0, 2.0);
                    // columna izquierda: onda, nivel, octava, WAV
                    ui.allocate_ui_with_layout(
                        egui::vec2(138.0, inner_h),
                        Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            ui.spacing_mut().interact_size.y = 17.0;
                            ui.horizontal(|ui| {
                                if ui.small_button("<").clicked() {
                                    if let Some(n) = step_wave(&layer.wave, wave_names, -1) {
                                        layer.wave = n;
                                        layer.import = None;
                                    }
                                }
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(&layer.wave).size(13.0).color(TEXT),
                                    )
                                    .truncate(),
                                );
                                if ui.small_button(">").clicked() {
                                    if let Some(n) = step_wave(&layer.wave, wave_names, 1) {
                                        layer.wave = n;
                                        layer.import = None;
                                    }
                                }
                            });
                            mini_slider(ui, 130.0, "nivel", &mut layer.level, 0.0..=1.0, "", 2);
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new("octava").size(10.0).color(MUTED));
                                if ui.small_button("-").clicked() {
                                    layer.octave = (layer.octave - 1).clamp(-2, 2);
                                }
                                ui.label(
                                    egui::RichText::new(format!("{:+.0}", layer.octave))
                                        .size(12.0)
                                        .color(TEXT),
                                );
                                if ui.small_button("+").clicked() {
                                    layer.octave = (layer.octave + 1).clamp(-2, 2);
                                }
                                if ui
                                    .small_button("WAV…")
                                    .on_hover_text("cargar un WAV en este canal")
                                    .clicked()
                                {
                                    *import_clicked = Some(ch);
                                }
                            });
                        },
                    );
                    // panel central: forma de onda
                    let wave_h = inner_h.max(36.0);
                    let wave_w = (ui.available_width() - 150.0).max(80.0);
                    let (wrect, _) =
                        ui.allocate_exact_size(egui::vec2(wave_w, wave_h), Sense::hover());
                    paint_osc_wave(ui.painter(), wrect, table.as_deref().map(|v| &v[..]), color);
                    ui.add_space(2.0);
                    // columna derecha: unísono
                    ui.allocate_ui_with_layout(
                        egui::vec2(140.0, inner_h),
                        Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            ui.spacing_mut().interact_size.y = 16.0;
                            ui.spacing_mut().slider_width = 56.0;
                            ui.label(egui::RichText::new("UNÍSONO").size(9.5).color(MUTED));
                            ui.add(
                                egui::Slider::new(&mut layer.voices, 1..=8)
                                    .text("voces")
                                    .integer(),
                            );
                            ui.add(egui::Slider::new(&mut layer.detune, 0.0..=60.0).text("desaf."));
                            ui.add(egui::Slider::new(&mut layer.spread, 0.0..=1.0).text("apert."));
                        },
                    );
                });
            },
        );
        if layer != orig {
            self.session.state.score.synth.layers[ch] = layer;
            self.focus_channel = ch;
            *changed = true;
        }
    }

    fn env_card(&mut self, ui: &mut egui::Ui, rect: Rect, changed: &mut bool) {
        let orig = self.session.state.score.synth.env;
        let mut env = orig;
        card(ui, rect, TEAL, "Envolvente", "ADSR", |ui| {
            let h = ui.available_height();
            let graph_h = (h - 46.0).max(28.0);
            let (g, _) =
                ui.allocate_exact_size(egui::vec2(ui.available_width(), graph_h), Sense::hover());
            paint_env_graph(ui.painter(), g, &env, TEAL);
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let cw = ((ui.available_width() - 18.0) / 4.0).max(42.0);
                mini_slider(ui, cw, "ataque", &mut env.attack, 0.001..=1.5, "s", 2);
                mini_slider(ui, cw, "caída", &mut env.decay, 0.005..=1.5, "s", 2);
                mini_slider(ui, cw, "sostén", &mut env.sustain, 0.0..=1.0, "", 2);
                mini_slider(ui, cw, "cola", &mut env.release, 0.01..=2.0, "s", 2);
            });
        });
        if env != orig {
            self.session.state.score.synth.env = env;
            *changed = true;
        }
    }

    fn lfo_card(&mut self, ui: &mut egui::Ui, rect: Rect, changed: &mut bool) {
        let orig = self.session.state.score.synth.lfo.clone();
        let mut lfo = orig.clone();
        card(ui, rect, PURPLE, "LFO", "vibración lenta", |ui| {
            let h = ui.available_height();
            // deja sitio para la fila de onda/destino, los dos mandos y sus asas
            let graph_h = (h - 68.0).max(24.0);
            let (g, _) =
                ui.allocate_exact_size(egui::vec2(ui.available_width(), graph_h), Sense::hover());
            paint_lfo_graph(ui.painter(), g, &lfo, PURPLE);
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(5.0, 2.0);
                ui.spacing_mut().interact_size.y = 16.0;
                if ui.small_button("<").clicked() {
                    lfo.wave = step_lfo(&lfo.wave, -1);
                }
                ui.add(
                    egui::Label::new(egui::RichText::new(&lfo.wave).size(13.0).color(TEXT))
                        .truncate(),
                );
                if ui.small_button(">").clicked() {
                    lfo.wave = step_lfo(&lfo.wave, 1);
                }
                ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                    for t in [LfoTarget::Volumen, LfoTarget::Afinacion] {
                        if ui
                            .selectable_label(
                                lfo.target == t,
                                egui::RichText::new(t.label()).size(11.0),
                            )
                            .clicked()
                        {
                            lfo.target = t;
                        }
                    }
                });
            });
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let cw = ((ui.available_width() - 10.0) / 2.0).max(60.0);
                mini_slider(ui, cw, "velocidad", &mut lfo.rate, 0.05..=20.0, " Hz", 1);
                mini_slider(ui, cw, "profundidad", &mut lfo.depth, 0.0..=1.0, "", 2);
            });
        });
        if lfo != orig {
            self.session.state.score.synth.lfo = lfo;
            *changed = true;
        }
    }

    fn browser_card(
        &mut self,
        ui: &mut egui::Ui,
        rect: Rect,
        layer: usize,
        out: &mut Option<(usize, String)>,
    ) {
        let mut close = false;
        card(
            ui,
            rect,
            CH_COLORS[layer],
            "Cargar WAV",
            &format!("canal {}", CH_NAMES[layer]),
            |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(self.browser_dir.display().to_string())
                            .size(10.5)
                            .color(Color32::from_gray(140)),
                    );
                    ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("cerrar").clicked() {
                            close = true;
                        }
                    });
                });
                let list_h = (ui.available_height() - 18.0).max(60.0);
                egui::ScrollArea::vertical()
                    .id_salt("navegador_wav")
                    .max_height(list_h)
                    .show(ui, |ui| {
                        for e in files::list_dir(&self.browser_dir) {
                            let label = if e.is_dir {
                                format!("{}/", e.name)
                            } else {
                                e.name.clone()
                            };
                            if ui.selectable_label(false, label).clicked() {
                                if e.is_dir {
                                    self.browser_dir = std::path::PathBuf::from(&e.path);
                                } else {
                                    *out = Some((layer, e.path));
                                    close = true;
                                }
                            }
                        }
                    });
                ui.label(
                    egui::RichText::new(
                        "solo .wav · una vuelta entre dos cruces por cero → 2048 muestras",
                    )
                    .size(10.0)
                    .color(Color32::from_gray(120)),
                );
            },
        );
        if close {
            self.import_layer = None;
        }
    }

    fn load_wav_into(&mut self, layer: usize, path: &str) {
        match files::wav_table(path) {
            Ok((name, data)) => {
                self.session
                    .load_wave(layer, name.clone(), data, path.to_string());
                self.session.state.status =
                    format!("onda cargada en el canal {}: {name}", CH_NAMES[layer]);
                self.focus_channel = layer;
            }
            Err(e) => {
                self.session.state.status = format!("no se pudo cargar el WAV: {e}");
            }
        }
    }

    /// Panel inferior fijo: pista + teclado de prueba, siempre pegado abajo.
    pub(super) fn keyboard_panel(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("teclado de prueba (Do3–Si4): mantén pulsada una tecla · los cambios se oyen en caliente")
                    .size(11.5)
                    .color(Color32::from_gray(128)),
            );
            ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(&self.session.state.status)
                        .size(11.5)
                        .color(Color32::from_gray(110)),
                );
            });
        });
        ui.add_space(3.0);
        self.keyboard_ui(ui, 96.0);
    }

    fn keyboard_ui(&mut self, ui: &mut egui::Ui, height: f32) {
        let (rect, resp) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), height),
            Sense::click_and_drag(),
        );
        let painter = ui.painter_at(rect);
        let white_w = rect.width() / KB_WHITES as f32;
        let bw = white_w * 0.62;
        let bh = rect.height() * 0.62;

        // si el puntero se mueve con el botón pulsado, manda dónde se empezó la pulsación
        // (y si el puntero se sale, la nota sigue hasta soltar)
        let pressed = if resp.is_pointer_button_down_on() {
            let origin = resp.ctx.input(|i| i.pointer.press_origin());
            origin
                .or_else(|| resp.interact_pointer_pos())
                .and_then(|p| key_at(rect, p))
                .or(self.held_note)
        } else {
            None
        };
        if pressed != self.held_note {
            if let Some(old) = self.held_note.take() {
                self.session.key_up(old);
            }
            if let Some(m) = pressed {
                self.session.key_down(m);
                self.held_note = Some(m);
            }
        }

        // teclas blancas
        let mut wi = 0usize;
        for m in KB_LO..=KB_HI {
            if !is_black(m) {
                let r = Rect::from_min_max(
                    egui::pos2(rect.left() + wi as f32 * white_w, rect.top()),
                    egui::pos2(rect.left() + (wi + 1) as f32 * white_w - 1.0, rect.bottom()),
                );
                let down = self.held_note == Some(m);
                painter.rect_filled(
                    r,
                    CornerRadius::same(4),
                    if down { CH_COLORS[0] } else { WHITE_KEY },
                );
                let name = if m % 12 == 0 {
                    format!("{}{}", solfege(m % 12), m / 12 - 1)
                } else {
                    solfege(m % 12).to_string()
                };
                painter.text(
                    egui::pos2(r.center().x, r.bottom() - 6.0),
                    Align2::CENTER_BOTTOM,
                    name,
                    FontId::proportional(10.5),
                    INK,
                );
                wi += 1;
            }
        }
        // teclas negras
        let mut whites_before = 0usize;
        for m in KB_LO..=KB_HI {
            if is_black(m) {
                let cx = rect.left() + whites_before as f32 * white_w;
                let r = Rect::from_min_max(
                    egui::pos2(cx - bw * 0.5, rect.top()),
                    egui::pos2(cx + bw * 0.5, rect.top() + bh),
                );
                let down = self.held_note == Some(m);
                painter.rect_filled(
                    r,
                    CornerRadius::same(4),
                    if down {
                        CH_COLORS[1]
                    } else {
                        Color32::from_rgb(20, 22, 30)
                    },
                );
            } else {
                whites_before += 1;
            }
        }
    }
}

/// Qué tecla hay bajo `p` (las negras tienen prioridad).
fn key_at(rect: Rect, p: Pos2) -> Option<i32> {
    if !rect.contains(p) {
        return None;
    }
    let white_w = rect.width() / KB_WHITES as f32;
    let bw = white_w * 0.62;
    let bh = rect.height() * 0.62;
    let mut whites_before = 0usize;
    for m in KB_LO..=KB_HI {
        if is_black(m) {
            let cx = rect.left() + whites_before as f32 * white_w;
            if (p.x - cx).abs() <= bw * 0.5 && p.y <= rect.top() + bh {
                return Some(m);
            }
        } else {
            whites_before += 1;
        }
    }
    let wi =
        (((p.x - rect.left()) / white_w).floor() as i32).clamp(0, KB_WHITES as i32 - 1) as usize;
    (KB_LO..=KB_HI).filter(|&m| !is_black(m)).nth(wi)
}

/// Panel de onda del canal: rejilla + curva con resplandor.
fn paint_osc_wave(p: &egui::Painter, rect: Rect, table: Option<&[f32]>, color: Color32) {
    p.rect_filled(rect, CornerRadius::same(8), WELL_BG);
    p.rect_stroke(
        rect,
        CornerRadius::same(8),
        Stroke::new(1.0, Color32::from_rgb(32, 36, 48)),
        StrokeKind::Inside,
    );
    for k in 1..4 {
        let x = rect.left() + rect.width() * k as f32 / 4.0;
        p.line_segment(
            [
                egui::pos2(x, rect.top() + 4.0),
                egui::pos2(x, rect.bottom() - 4.0),
            ],
            Stroke::new(1.0, Color32::from_rgb(27, 31, 42)),
        );
    }
    let mid = rect.center().y;
    p.line_segment(
        [
            egui::pos2(rect.left() + 4.0, mid),
            egui::pos2(rect.right() - 4.0, mid),
        ],
        Stroke::new(1.0, Color32::from_rgb(27, 31, 42)),
    );
    let Some(table) = table else { return };
    let n = 200usize;
    let pts: Vec<Pos2> = (0..=n)
        .map(|k| {
            let t = k as f32 / n as f32;
            let v = lookup(table, t);
            egui::pos2(
                rect.left() + 6.0 + (rect.width() - 12.0) * t,
                mid - v * rect.height() * 0.36,
            )
        })
        .collect();
    p.line(
        pts.clone(),
        Stroke::new(
            4.0,
            Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 45),
        ),
    );
    p.line(pts, Stroke::new(1.8, color));
}

fn env_level(v: f32) -> f32 {
    v.clamp(0.0, 1.0)
}

/// Gráfica de la envolvente ADSR con relleno, curva y nodos.
fn paint_env_graph(p: &egui::Painter, rect: Rect, env: &Envelope, color: Color32) {
    p.rect_filled(rect, CornerRadius::same(8), WELL_BG);
    p.rect_stroke(
        rect,
        CornerRadius::same(8),
        Stroke::new(1.0, Color32::from_rgb(32, 36, 48)),
        StrokeKind::Inside,
    );
    let l = rect.left() + 8.0;
    let r = rect.right() - 8.0;
    let t = rect.top() + 8.0;
    let b = rect.bottom() - 8.0;
    let a = env.attack.max(0.001);
    let d = env.decay.max(0.005);
    let rel = env.release.max(0.01);
    let hold = 0.3 * (a + d + rel);
    let total = a + d + hold + rel;
    let wa = (r - l) * a / total;
    let wd = (r - l) * d / total;
    let wh = (r - l) * hold / total;
    let wr = (r - l) * rel / total;
    let (x0, x1, x2, x3, x4) = (l, l + wa, l + wa + wd, l + wa + wd + wh, r);
    let s = env.sustain.clamp(0.0, 1.0);
    let e4 = (-4.0f32).exp();
    let e5 = (-5.0f32).exp();
    let value_at = |x: f32| -> f32 {
        if x <= x1 {
            let u = ((x - x0) / wa.max(0.001)).clamp(0.0, 1.0);
            u * u * (3.0 - 2.0 * u)
        } else if x <= x2 {
            let u = ((x - x1) / wd.max(0.001)).clamp(0.0, 1.0);
            s + (1.0 - s) * ((u * -4.0).exp() - e4) / (1.0 - e4)
        } else if x <= x3 {
            s
        } else {
            let u = ((x - x3) / wr.max(0.001)).clamp(0.0, 1.0);
            s * ((u * -5.0).exp() - e5) / (1.0 - e5)
        }
    };
    let cols = 120usize;
    for i in 0..cols {
        let cx0 = l + (r - l) * i as f32 / cols as f32;
        let cx1 = l + (r - l) * (i + 1) as f32 / cols as f32;
        let v = value_at((cx0 + cx1) * 0.5);
        let y = b - (b - t) * env_level(v);
        p.rect_filled(
            Rect::from_min_max(egui::pos2(cx0, y), egui::pos2(cx1, b)),
            CornerRadius::ZERO,
            Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 34),
        );
    }
    let n = 160usize;
    let pts: Vec<Pos2> = (0..=n)
        .map(|k| {
            let x = l + (r - l) * k as f32 / n as f32;
            let y = b - (b - t) * env_level(value_at(x));
            egui::pos2(x, y)
        })
        .collect();
    p.line(pts, Stroke::new(2.0, color));
    // nodos
    for (nx, ny) in [
        (x1, t),
        (x2, b - (b - t) * s),
        (x3, b - (b - t) * s),
        (x4, b),
    ] {
        p.circle_filled(egui::pos2(nx, ny), 3.6, color);
    }
    // rejilla vertical de fases
    for x in [x1, x2, x3] {
        p.line_segment(
            [
                egui::pos2(x, rect.top() + 4.0),
                egui::pos2(x, rect.bottom() - 4.0),
            ],
            Stroke::new(1.0, Color32::from_rgb(27, 31, 42)),
        );
    }
}

/// Gráfica del LFO: dos ciclos con la amplitud que marca la profundidad.
fn paint_lfo_graph(p: &egui::Painter, rect: Rect, lfo: &Lfo, color: Color32) {
    p.rect_filled(rect, CornerRadius::same(8), WELL_BG);
    p.rect_stroke(
        rect,
        CornerRadius::same(8),
        Stroke::new(1.0, Color32::from_rgb(32, 36, 48)),
        StrokeKind::Inside,
    );
    let l = rect.left() + 8.0;
    let r = rect.right() - 8.0;
    let mid = rect.center().y;
    let amp = (rect.height() * 0.5 - 8.0) * (0.25 + 0.65 * lfo.depth.clamp(0.0, 1.0));
    for k in 1..4 {
        let x = l + (r - l) * k as f32 / 4.0;
        p.line_segment(
            [
                egui::pos2(x, rect.top() + 4.0),
                egui::pos2(x, rect.bottom() - 4.0),
            ],
            Stroke::new(1.0, Color32::from_rgb(27, 31, 42)),
        );
    }
    p.line_segment(
        [egui::pos2(l, mid), egui::pos2(r, mid)],
        Stroke::new(1.0, Color32::from_rgb(27, 31, 42)),
    );
    let v_at = |t: f32| lfo_shape(&lfo.wave, t * 2.0);
    let cols = 140usize;
    for i in 0..cols {
        let cx0 = l + (r - l) * i as f32 / cols as f32;
        let cx1 = l + (r - l) * (i + 1) as f32 / cols as f32;
        let v = v_at(((i as f32 + 0.5) / cols as f32).min(1.0));
        let y = mid - v * amp;
        let (top, bottom) = if y < mid { (y, mid) } else { (mid, y) };
        p.rect_filled(
            Rect::from_min_max(egui::pos2(cx0, top), egui::pos2(cx1, bottom)),
            CornerRadius::ZERO,
            Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 30),
        );
    }
    let n = 180usize;
    let pts: Vec<Pos2> = (0..=n)
        .map(|k| {
            let t = k as f32 / n as f32;
            let x = l + (r - l) * t;
            let y = mid - v_at(t) * amp;
            egui::pos2(x, y)
        })
        .collect();
    p.line(pts, Stroke::new(1.8, color));
}

fn dropped_wav(ctx: &egui::Context) -> Option<String> {
    ctx.input(|i| {
        i.raw
            .dropped_files
            .iter()
            .map(|f| f.path().to_string_lossy().to_string())
            .find(|p| p.to_lowercase().ends_with(".wav"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn teclado_cubre_dos_octavas_con_catorce_blancas() {
        assert_eq!((KB_LO..=KB_HI).filter(|&m| !is_black(m)).count(), KB_WHITES);
        assert_eq!((KB_LO..=KB_HI).filter(|&m| is_black(m)).count(), 10);
        assert_eq!(solfege(0), "Do");
        assert_eq!(solfege(11), "Si");
        assert_eq!(KB_LO / 12 - 1, 3);
    }

    #[test]
    fn los_selectores_de_onda_dan_la_vuelta() {
        let names: Vec<String> = vec!["seno".into(), "sierra".into(), "vidrio".into()];
        assert_eq!(step_wave("seno", &names, -1).as_deref(), Some("vidrio"));
        assert_eq!(step_wave("seno", &names, 1).as_deref(), Some("sierra"));
        assert_eq!(step_wave("no-existe", &names, 1).as_deref(), Some("sierra"));
        assert_eq!(step_wave("x", &[], 1), None);
        assert_eq!(step_lfo("seno", -1), "cuadrada");
        assert_eq!(step_lfo("cuadrada", 1), "seno");
        assert_eq!(step_lfo("seno", 1), "triángulo");
    }

    #[test]
    fn las_teclas_negras_tienen_prioridad_y_las_blancas_siguen_el_orden() {
        let rect = Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(14.0 * 100.0, 100.0));
        let white_w = 100.0f32;
        // Do3 (48) centro de la primera blanca
        assert_eq!(key_at(rect, egui::pos2(50.0, 80.0)), Some(48));
        // Do#3 (49): negra en el borde entre la 1ª y la 2ª blanca, arriba
        assert_eq!(key_at(rect, egui::pos2(100.0, 20.0)), Some(49));
        // Do4 (60): octava, blanca índice 7
        assert_eq!(key_at(rect, egui::pos2(7.4 * white_w, 80.0)), Some(60));
        // fuera del teclado (debajo de la zona negra, misma x del borde: es blanca D3=50)
        assert_eq!(key_at(rect, egui::pos2(100.0, 80.0)), Some(50));
        assert_eq!(key_at(rect, egui::pos2(-5.0, 50.0)), None);
        assert_eq!(key_at(rect, egui::pos2(17.0 * white_w, 50.0)), None);
        // Si4 (71): última blanca
        assert_eq!(key_at(rect, egui::pos2(13.5 * white_w, 80.0)), Some(71));
    }

    #[test]
    fn la_tabla_de_onda_se_puede_dibujar() {
        let t = vec![0.0f32; crate::sound::TABLE_LEN];
        let w = 100.0f32;
        let _pts: Vec<Pos2> = (0..=4)
            .map(|k| egui::pos2(k as f32 / 4.0 * w, lookup(&t, k as f32 / 4.0)))
            .collect();
    }
}
