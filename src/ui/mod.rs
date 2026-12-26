mod geom;
mod paint;
mod synth_view;

use std::path::PathBuf;
use std::time::Duration;

use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Rect, Sense};

use crate::app::{AppState, Session};
use crate::audio;
use crate::engine;
use crate::files;
use crate::score::{Score, Slot, TapeEdit};
use crate::store::JsonFileStore;
use crate::theory::{BasicTheory, Chord, Mood};

use geom::*;
use paint::*;

const AUTOSAVE: &str = "ts4140.json";

/// Las dos pestañas del instrumento: primero el sintetizador, después las cintas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Tab {
    Synth,
    Cintas,
}

pub fn run(score: Score, first_run: bool) -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1060.0, 720.0]),
        ..Default::default()
    };
    eframe::run_native(
        "TS-4140",
        options,
        Box::new(move |cc| {
            cc.egui_ctx.set_visuals(egui::Visuals::dark());
            Ok(Box::new(App::new(score, first_run)))
        }),
    )
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum DragKind {
    Bank {
        chord: Chord,
    },
    Beats {
        index: usize,
        start_beats: u32,
        start_x: f32,
    },
    Move {
        index: usize,
    },
    HeadLeft,
    HeadRight,
    HeadBody {
        grab: usize,
    },
}

pub struct App {
    pub(super) session: Session,
    drag: Option<DragKind>,
    tape_rect: Rect,
    pps: f32,
    pub(super) tab: Tab,
    pub(super) focus_channel: usize,
    pub(super) held_note: Option<i32>,
    pub(super) import_layer: Option<usize>,
    pub(super) browser_dir: PathBuf,
    /// Selector de ondas abierto: (canal, categoría, posición de anclaje).
    pub(super) wave_menu: Option<(usize, usize, egui::Pos2)>,
}

impl App {
    pub fn new(score: Score, first_run: bool) -> Self {
        let program = engine::compile(&score);
        let sound = files::sound_from_score(&score);
        let (audio_out, notice) = audio::open(program, &sound);
        let state = AppState {
            score,
            mood: None,
            first_run,
            status: notice.unwrap_or_else(|| "audio listo".to_string()),
            extra: sound.extra.clone(),
        };
        let session = Session::new(
            state,
            audio_out,
            Box::new(JsonFileStore::new(AUTOSAVE)),
            Box::new(BasicTheory),
        );
        App {
            session,
            drag: None,
            tape_rect: Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(0.0, 0.0)),
            pps: 8.0,
            tab: if first_run { Tab::Cintas } else { Tab::Synth },
            focus_channel: 0,
            held_note: None,
            import_layer: None,
            browser_dir: files::browser_start(),
            wave_menu: None,
        }
    }

    fn onboarding(&mut self, ui: &mut egui::Ui) {
        let screen = ui.max_rect();
        let card = Rect::from_center_size(screen.center(), egui::vec2(700.0, 380.0));
        let painter = ui.painter().clone();
        painter.rect_filled(
            screen,
            CornerRadius::ZERO,
            Color32::from_rgba_unmultiplied(6, 8, 12, 205),
        );
        painter.rect_filled(card, CornerRadius::same(16), Color32::from_rgb(28, 32, 44));

        let x = card.left() + 26.0;
        let top = card.top() + 22.0;
        painter.text(
            egui::pos2(x, top),
            Align2::LEFT_TOP,
            "Esto es una cinta de acordes: se toca sola, en bucle.",
            FontId::proportional(19.0),
            Color32::from_rgb(240, 244, 250),
        );
        let body = [
            "1 · Arriba están los acordes (Am, F, C...). Arrastra uno a la cinta,",
            "     o tócalo para ponerlo al final.",
            "2 · Toca un acorde de la cinta para cambiar cómo suena: entero, en",
            "     arpegio o una sola nota. Tira de su borde derecho para alargarlo;",
            "     clic derecho para quitarlo. Arrástralo para moverlo.",
            "3 · El corchete claro de arriba es el bucle: lo que queda dentro se",
            "     repite. Mueve sus asas para elegir qué trozo suena.",
            "4 · Pulsa el botón redondo y escucha. Si no sabes qué acorde va",
            "     después, mira «Siguiente» (según lo anterior) y «Cierre» (último -> primero).",
        ];
        for (n, line) in body.iter().enumerate() {
            painter.text(
                egui::pos2(x, top + 50.0 + n as f32 * 21.0),
                Align2::LEFT_TOP,
                *line,
                FontId::proportional(14.0),
                Color32::from_gray(200),
            );
        }
        painter.text(
            egui::pos2(x, top + 50.0 + 9.0 * 21.0 + 12.0),
            Align2::LEFT_TOP,
            "Prueba ya: pulsa el botón redondo. Luego arrastra un acorde y vuelve a escuchar.",
            FontId::proportional(14.0),
            Color32::from_rgb(150, 220, 130),
        );

        let btn = Rect::from_min_size(
            egui::pos2(card.right() - 140.0, card.bottom() - 44.0),
            egui::vec2(114.0, 30.0),
        );
        let resp = ui.interact(btn, egui::Id::unique("onboarding_ok"), Sense::click());
        painter.rect_filled(btn, CornerRadius::same(8), Color32::from_rgb(150, 220, 130));
        painter.text(
            btn.center(),
            Align2::CENTER_CENTER,
            "vale, a jugar",
            FontId::proportional(14.0),
            Color32::from_rgb(14, 16, 22),
        );
        if resp.clicked() {
            self.session.dismiss_help();
        }
    }
}

fn transport_button(ui: &mut egui::Ui, playing: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(44.0, 44.0), Sense::click());
    let painter = ui.painter();
    let base = if playing {
        Color32::from_rgb(255, 120, 80)
    } else {
        Color32::from_rgb(150, 220, 130)
    };
    let bg = if resp.hovered() {
        let add = |c: u8| (c as u16 + 22).min(255) as u8;
        Color32::from_rgb(add(base.r()), add(base.g()), add(base.b()))
    } else {
        base
    };
    painter.circle_filled(rect.center(), rect.width() * 0.5, bg);
    let ink = Color32::from_rgb(14, 16, 22);
    if playing {
        let s = rect.width() * 0.17;
        painter.rect_filled(
            Rect::from_center_size(rect.center(), egui::vec2(s * 2.0, s * 2.0)),
            CornerRadius::same(2),
            ink,
        );
    } else {
        let c = rect.center();
        let r = rect.width() * 0.2;
        let pts = vec![
            egui::pos2(c.x - r * 0.8, c.y - r),
            egui::pos2(c.x + r, c.y),
            egui::pos2(c.x - r * 0.8, c.y + r),
        ];
        painter.add(egui::Shape::convex_polygon(pts, ink, egui::Stroke::NONE));
    }
    resp
}

fn head_text(score: &Score) -> String {
    let (hs, hl) = engine::head_range(score);
    let steps: u32 = score.slots.iter().skip(hs).take(hl).map(|s| s.span()).sum();
    format!("bucle · {} acordes · {} tiempos", hl, steps / 4)
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        // teclado
        if ctx.input(|i| i.key_pressed(egui::Key::Space)) {
            self.session.toggle_play();
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Backspace)) && self.tab == Tab::Cintas {
            let n = self.session.state.score.slots.len();
            if n > 0 {
                self.session.apply(TapeEdit::Remove(n - 1));
            }
        }

        // soltar arrastres desde la biblioteca o de mover acorde
        let pointer = ctx.pointer_latest_pos();
        let released = ctx.input(|i| i.pointer.any_released());
        if released {
            if let Some(d) = self.drag.take() {
                match d {
                    DragKind::Bank { chord } => {
                        if let Some(p) = pointer {
                            if self.tape_rect.contains(p) {
                                let idx = insert_index(
                                    &self.session.state.score.slots,
                                    p.x - self.tape_rect.left(),
                                    self.pps,
                                );
                                self.session.insert_chord(chord, idx);
                            }
                        }
                    }
                    DragKind::Move { index } => {
                        if let Some(p) = pointer {
                            if self.tape_rect.contains(p) {
                                let others: Vec<Slot> = self
                                    .session
                                    .state
                                    .score
                                    .slots
                                    .iter()
                                    .enumerate()
                                    .filter(|(i, _)| *i != index)
                                    .map(|(_, s)| *s)
                                    .collect();
                                let target =
                                    insert_index(&others, p.x - self.tape_rect.left(), self.pps)
                                        .min(others.len());
                                self.session.move_slot(index, target);
                            }
                        }
                    }
                    _ => {} // Beats y asas ya aplican mientras se arrastra
                }
            }
        }

        let playing = self.session.playing();
        let step = self.session.step();
        let prog = engine::compile(&self.session.state.score);
        let loop_step = if playing {
            (step % prog.period.max(1) as u64) as u32
        } else {
            0
        };
        let (hs, hl) = engine::head_range(&self.session.state.score);

        // teclado de prueba siempre pegado abajo en la pestaña del sintetizador
        if self.tab == Tab::Synth {
            egui::Panel::bottom("teclado_synth")
                .show_separator_line(false)
                .frame(
                    egui::Frame::new()
                        .fill(Color32::from_rgb(14, 16, 22))
                        .inner_margin(egui::Margin::symmetric(10, 6)),
                )
                .show(ui, |ui| {
                    self.keyboard_panel(ui);
                });
        }

        egui::CentralPanel::default().show(ui, |ui| {
            ui.painter().rect_filled(ui.max_rect(), CornerRadius::ZERO, Color32::from_rgb(16, 18, 24));

            // cabecera
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("TS-4140").size(24.0).strong().color(Color32::from_rgb(235, 240, 250)));
                ui.label(
                    egui::RichText::new(match self.tab {
                        Tab::Synth => "sintetizador",
                        Tab::Cintas => "acordes",
                    })
                    .size(13.0)
                    .color(Color32::from_rgb(120, 130, 150)),
                );
                ui.add_space(10.0);
                let resp = transport_button(ui, playing)
                    .on_hover_text(if playing { "parar (espacio)" } else { "tocar (espacio)" });
                if resp.clicked() {
                    self.session.toggle_play();
                }
                ui.add_space(6.0);
                ui.add(egui::Slider::new(&mut self.session.state.score.bpm, 50.0..=200.0).text("velocidad"));
            });

            // pestañas: 1 · sintetizador, 2 · cintas de acordes
            ui.horizontal(|ui| {
                for (tab, label) in [(Tab::Synth, "1 · Sintetizador"), (Tab::Cintas, "2 · Cintas de acordes")] {
                    if ui
                        .selectable_label(self.tab == tab, egui::RichText::new(label).size(15.0))
                        .clicked()
                    {
                        if let Some(m) = self.held_note.take() {
                            self.session.key_up(m);
                        }
                        self.wave_menu = None;
                        self.tab = tab;
                    }
                }
            });
            ui.separator();

            if self.tab == Tab::Cintas {
            ui.add_space(6.0);

            // atmósferas
            ui.horizontal(|ui| {
                if ui.selectable_label(self.session.state.mood.is_none(), "todos").clicked() {
                    self.session.set_mood(None);
                }
                let cur = self.session.state.mood;
                for m in Mood::ALL {
                    if ui.selectable_label(cur == Some(m), m.label()).clicked() {
                        self.session.set_mood(Some(m));
                    }
                }
            });
            ui.add_space(4.0);

            // biblioteca de acordes: exactamente 3 filas visibles (el resto se desplaza)
            let gap = ui.spacing().item_spacing.y;
            let bank_h = 3.0 * 54.0 + 2.0 * gap + 1.0;
            egui::ScrollArea::vertical().id_salt("banco").max_height(bank_h).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for chord in self.session.catalog() {
                        let (rect, resp) = ui.allocate_exact_size(egui::vec2(78.0, 54.0), Sense::click_and_drag());
                        paint_bank_card(ui.painter(), rect, chord, resp.hovered());
                        let resp = resp.on_hover_text(format!(
                            "{} · {} · notas: {}\ntoca para añadir al final, o arrástralo a la cinta",
                            chord.name(),
                            chord.mood().label(),
                            crate::theory::note_list(chord)
                        ));
                        if resp.clicked() {
                            self.session.add_chord(chord);
                        }
                        if resp.drag_started() {
                            self.drag = Some(DragKind::Bank { chord });
                        }
                        ui.add_space(4.0);
                    }
                });
            });
            ui.add_space(6.0);

            // sugerencias en dos columnas: «Siguiente» (según los acordes anteriores)
            // y «Cierre» (último -> primero; solo si el bucle tiene al menos 2 acordes)
            let next_ctx = self.session.next_context(loop_step);
            let next_sugs = self.session.next_suggestions(loop_step);
            let next_key = self.session.next_key_label(&next_ctx);
            let close_eps = self.session.closing_endpoints();
            let close_sugs = self.session.closing_suggestions();
            let mut add_next: Option<Chord> = None;
            let mut add_close: Option<Chord> = None;
            ui.columns(2, |cols| {
                if let Some(r) = next_ctx.last().copied() {
                    let head = match &next_key {
                        Some(k) => format!("Siguiente · tras {} (en {}):", r.name(), k),
                        None => format!("{} combina con:", r.name()),
                    };
                    cols[0].label(
                        egui::RichText::new(head)
                            .size(12.5)
                            .color(Color32::from_gray(170)),
                    );
                    cols[0].add_space(2.0);
                    cols[0].horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(5.0, 4.0);
                        for sug in &next_sugs {
                            let fill = mix(
                                mood_color(sug.chord.mood()),
                                Color32::from_rgb(16, 18, 24),
                                0.35,
                            );
                            let btn = egui::Button::new(
                                egui::RichText::new(format!(
                                    "{}  {}",
                                    sug.chord.name(),
                                    sug.label
                                ))
                                .size(12.0)
                                .color(Color32::from_rgb(240, 244, 250)),
                            )
                            .fill(fill);
                            if ui
                                .add(btn)
                                .on_hover_text(format!(
                                    "añade {} al final de la cinta (según los acordes anteriores)",
                                    sug.chord.name()
                                ))
                                .clicked()
                            {
                                add_next = Some(sug.chord);
                            }
                        }
                    });
                }
                if let Some((last, first)) = close_eps {
                    cols[1].label(
                        egui::RichText::new(format!(
                            "Cierre · {} -> {} (pasa por):",
                            last.name(),
                            first.name()
                        ))
                        .size(12.5)
                        .color(Color32::from_rgb(168, 196, 226)),
                    );
                    cols[1].add_space(2.0);
                    cols[1].horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(5.0, 4.0);
                        for sug in &close_sugs {
                            let fill = mix(
                                mood_color(sug.chord.mood()),
                                Color32::from_rgb(16, 18, 24),
                                0.35,
                            );
                            let btn = egui::Button::new(
                                egui::RichText::new(format!(
                                    "{}  {}",
                                    sug.chord.name(),
                                    sug.label
                                ))
                                .size(12.0)
                                .color(Color32::from_rgb(240, 244, 250)),
                            )
                            .fill(fill);
                            if ui
                                .add(btn)
                                .on_hover_text(format!(
                                    "inserta {} al final del bucle para cerrar hacia {}",
                                    sug.chord.name(),
                                    first.name()
                                ))
                                .clicked()
                            {
                                add_close = Some(sug.chord);
                            }
                        }
                    });
                }
            });
            if let Some(c) = add_next {
                self.session.add_chord(c);
            }
            if let Some(c) = add_close {
                self.session.add_closing(c);
            }
            ui.add_space(6.0);

            // --- la cinta ---
            let area_h = TAPE_H + HEAD_BAR_H + 6.0;
            let (resp, painter) = ui.allocate_painter(egui::vec2(ui.available_width(), area_h), Sense::click_and_drag());
            let geom = TapeGeom::from_area(resp.rect, &self.session.state.score.slots);
            let tape = geom.tape;
            let pps = geom.pps;
            self.tape_rect = tape;
            self.pps = pps;

            painter.rect_filled(tape, CornerRadius::same(10), Color32::from_rgb(24, 27, 36));
            if self.session.state.score.slots.is_empty() {
                painter.text(
                    tape.center(),
                    Align2::CENTER_CENTER,
                    "la cinta está vacía: añade acordes desde arriba",
                    FontId::proportional(14.0),
                    Color32::from_gray(130),
                );
            }

            // rejilla por tiempos
            let mut s = 0u32;
            while s <= geom.total {
                if s % 4 == 0 {
                    let gx = geom.x(s as f32);
                    if gx > tape.right() + 0.5 {
                        break;
                    }
                    let c = if s % 16 == 0 { Color32::from_rgb(50, 56, 72) } else { Color32::from_rgb(34, 38, 50) };
                    painter.rect_filled(
                        Rect::from_min_max(egui::pos2(gx, tape.top() + 4.0), egui::pos2(gx + 1.0, tape.bottom() - 4.0)),
                        CornerRadius::ZERO,
                        c,
                    );
                }
                s += 1;
            }

            // fichas de acorde
            let hs_steps = cum_steps(&self.session.state.score.slots, hs);
            let active_midi = if playing { prog.trace.get(loop_step as usize).copied() } else { None };
            let mut acc_x = 0.0f32;
            let mut acc_steps = 0u32;
            for i in 0..self.session.state.score.slots.len() {
                let slot = self.session.state.score.slots[i];
                let w = slot.span() as f32 * pps;
                let tile = Rect::from_min_max(
                    egui::pos2(tape.left() + acc_x + 1.0, tape.top() + 4.0),
                    egui::pos2(tape.left() + acc_x + w - 1.0, tape.bottom() - 4.0),
                );
                let in_loop = i >= hs && i < hs + hl;
                let local = hs_steps + loop_step;
                let active = if playing && in_loop && local >= acc_steps && local < acc_steps + slot.span() {
                    active_midi
                } else {
                    None
                };
                paint_slot(&painter, &slot, tile, in_loop, active);
                acc_x += w;
                acc_steps += slot.span();
            }

            // corchete del bucle y banda que barre
            if hl > 0 {
                let bx0 = geom.x(cum_steps(&self.session.state.score.slots, hs) as f32);
                let bx1 = geom.x(cum_steps(&self.session.state.score.slots, hs + hl) as f32);
                paint_head_bar(&painter, bx0, bx1, tape.top() - HEAD_BAR_H - 2.0, &head_text(&self.session.state.score));
                let play_x = geom.x(hs_steps as f32 + loop_step as f32);
                let alpha = if playing { 46 } else { 18 };
                painter.rect_filled(
                    Rect::from_min_max(egui::pos2(play_x, tape.top() + 2.0), egui::pos2(play_x + pps, tape.bottom() - 2.0)),
                    CornerRadius::same(2),
                    Color32::from_rgba_unmultiplied(255, 255, 255, alpha),
                );
            }

            // ayuda emergente sobre una ficha
            if let Some(p) = resp.hover_pos() {
                if p.y >= tape.top() {
                    if let Some(i) = slot_at_x(&self.session.state.score.slots, p.x - tape.left(), pps) {
                        let sl = self.session.state.score.slots[i];
                        let tip = format!(
                            "{} · {} · {} · {} tiempos",
                            sl.chord.name(),
                            sl.chord.mood().label(),
                            sl.style.hint(),
                            sl.beats
                        );
                        paint_bubble(&painter, p + egui::vec2(14.0, 18.0), &tip);
                    }
                }
            }

            // --- interacciones con la cinta ---
            if resp.drag_started() {
                if let Some(p) = resp.interact_pointer_pos() {
                    let x = p.x - tape.left();
                    let n = self.session.state.score.slots.len();
                    if p.y < tape.top() && n > 0 {
                        let (hs2, hl2) = engine::head_range(&self.session.state.score);
                        let bx0 = cum_steps(&self.session.state.score.slots, hs2) as f32 * pps;
                        let bx1 = cum_steps(&self.session.state.score.slots, hs2 + hl2) as f32 * pps;
                        if x >= bx0 - 6.0 && x <= bx1 + 6.0 {
                            self.drag = Some(if (x - bx0).abs() <= 12.0 {
                                DragKind::HeadLeft
                            } else if (x - bx1).abs() <= 12.0 {
                                DragKind::HeadRight
                            } else {
                                let under = slot_at_x(&self.session.state.score.slots, x, pps).unwrap_or(hs2);
                                DragKind::HeadBody { grab: under.saturating_sub(hs2) }
                            });
                        }
                    } else if p.y >= tape.top() {
                        if let Some(i) = slot_at_x(&self.session.state.score.slots, x, pps) {
                            let s = self.session.state.score.slots[i];
                            let left = cum_steps(&self.session.state.score.slots, i) as f32 * pps;
                            let right = left + s.span() as f32 * pps;
                            if (right - x).abs() <= EDGE_PX {
                                self.drag = Some(DragKind::Beats { index: i, start_beats: s.beats, start_x: x });
                            } else {
                                self.drag = Some(DragKind::Move { index: i });
                            }
                        }
                    }
                }
            }
            if resp.dragged() {
                if let Some(p) = resp.interact_pointer_pos() {
                    let x = p.x - tape.left();
                    match self.drag {
                        Some(DragKind::Beats { index, start_beats, start_x }) => {
                            let nb = drag_beats(start_beats, x - start_x, pps);
                            if self.session.set_beats(index, nb) {
                                let txt = format!("{} tiempos", self.session.state.score.slots[index].beats);
                                paint_bubble(&painter, p + egui::vec2(14.0, 18.0), &txt);
                            }
                        }
                        Some(DragKind::Move { index }) => {
                            let others: Vec<Slot> = self
                                .session
                                .state
                                .score
                                .slots
                                .iter()
                                .enumerate()
                                .filter(|(i, _)| *i != index)
                                .map(|(_, s)| *s)
                                .collect();
                            let target = insert_index(&others, x, pps);
                            let cx = tape.left() + cum_steps(&others, target) as f32 * pps;
                            painter.rect_filled(
                                Rect::from_min_max(egui::pos2(cx - 1.5, tape.top()), egui::pos2(cx + 1.5, tape.bottom())),
                                CornerRadius::same(1),
                                Color32::from_rgb(240, 244, 250),
                            );
                        }
                        Some(DragKind::HeadLeft) => {
                            let n = self.session.state.score.slots.len();
                            let end = self.session.state.score.head_start + self.session.state.score.head_len;
                            if n > 0 && end > 0 {
                                let b = nearest_boundary(&self.session.state.score.slots, x, pps).min(end - 1);
                                self.session.set_head(b, end - b);
                            }
                            let txt = head_text(&self.session.state.score);
                            paint_bubble(&painter, p + egui::vec2(14.0, 18.0), &txt);
                        }
                        Some(DragKind::HeadRight) => {
                            let n = self.session.state.score.slots.len();
                            let start = self.session.state.score.head_start;
                            if n > 0 {
                                let b = nearest_boundary(&self.session.state.score.slots, x, pps).clamp(start + 1, n);
                                self.session.set_head(start, b - start);
                            }
                            let txt = head_text(&self.session.state.score);
                            paint_bubble(&painter, p + egui::vec2(14.0, 18.0), &txt);
                        }
                        Some(DragKind::HeadBody { grab }) => {
                            let n = self.session.state.score.slots.len();
                            let hl_now = self.session.state.score.head_len;
                            if n > 0 && hl_now > 0 {
                                let under = slot_at_x(&self.session.state.score.slots, x, pps)
                                    .unwrap_or_else(|| if x < 0.0 { 0 } else { n - 1 });
                                let new_start = under.saturating_sub(grab).min(n.saturating_sub(hl_now));
                                self.session.set_head(new_start, hl_now);
                            }
                            let txt = head_text(&self.session.state.score);
                            paint_bubble(&painter, p + egui::vec2(14.0, 18.0), &txt);
                        }
                        _ => {}
                    }
                }
            }
            // clic: entero -> arpegio -> una nota
            if resp.clicked() {
                if let Some(p) = resp.interact_pointer_pos() {
                    if p.y >= tape.top() {
                        if let Some(i) = slot_at_x(&self.session.state.score.slots, p.x - tape.left(), pps) {
                            self.session.next_style(i);
                        }
                    }
                }
            }
            // clic derecho: quitar
            if resp.secondary_clicked() {
                if let Some(p) = resp.interact_pointer_pos() {
                    if p.y >= tape.top() {
                        if let Some(i) = slot_at_x(&self.session.state.score.slots, p.x - tape.left(), pps) {
                            self.session.remove_at(i);
                        }
                    }
                }
            }

            ui.add_space(8.0);
            ui.label(
                egui::RichText::new("arrastra acordes a la cinta · clic en un acorde = cómo suena (entero / arpegio / una nota) · borde derecho = lo que dura · clic derecho = quitar · Espacio = tocar/parar")
                    .size(12.0)
                    .color(Color32::from_gray(130)),
            );
            ui.label(egui::RichText::new(&self.session.state.status).size(12.0).color(Color32::from_gray(110)));
            } else {
                self.synth_tab(ui);
            }

            if self.session.state.first_run {
                self.onboarding(ui);
            }
        });

        // selector de ondas (dos columnas: categorías | ondas) por encima de todo
        if self.tab == Tab::Synth {
            self.wave_menu_popup(&ctx);
        }

        // fantasma de la ficha que viaja de la biblioteca a la cinta
        if let Some(DragKind::Bank { chord }) = self.drag {
            if let Some(p) = pointer {
                let layer = ctx.layer_painter(egui::LayerId::new(
                    egui::Order::Foreground,
                    egui::Id::unique("fantasma_acorde"),
                ));
                let r = Rect::from_center_size(p, egui::vec2(82.0, 56.0));
                layer.rect_filled(r, CornerRadius::same(10), mood_color(chord.mood()));
                layer.text(
                    r.center(),
                    Align2::CENTER_CENTER,
                    chord.name(),
                    FontId::proportional(19.0),
                    Color32::from_rgb(12, 14, 18),
                );
            }
        }

        if self.drag.is_none() && !ctx.egui_is_using_pointer() {
            self.session.save_if_dirty();
        }
        if self.session.playing() || self.held_note.is_some() {
            ctx.request_repaint_after(Duration::from_millis(30));
        }
    }
}
