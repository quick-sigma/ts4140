use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Pos2, Rect};

use super::geom::pitch_y;
use crate::score::{Slot, Style};
use crate::theory::{Chord, Mood};

pub fn mood_color(m: Mood) -> Color32 {
    match m {
        Mood::Feliz => Color32::from_rgb(255, 205, 100),
        Mood::Triste => Color32::from_rgb(105, 145, 230),
        Mood::Tensa => Color32::from_rgb(240, 110, 95),
        Mood::Sonadora => Color32::from_rgb(195, 140, 255),
        Mood::Abierta => Color32::from_rgb(125, 215, 170),
        Mood::Misteriosa => Color32::from_rgb(120, 185, 205),
    }
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let f = |x: u8, y: u8| (x as f32 * (1.0 - t) + y as f32 * t).round() as u8;
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}

fn ink_on(mood: Mood, bright_tile: bool) -> Color32 {
    if bright_tile {
        Color32::from_rgb(12, 14, 18)
    } else {
        mix(mood_color(mood), Color32::from_rgb(150, 156, 170), 0.75)
    }
}

/// Ficha de la biblioteca: nombre + notas como puntos a la derecha.
pub fn paint_bank_card(painter: &egui::Painter, rect: Rect, chord: Chord, hot: bool) {
    let base = mood_color(chord.mood());
    let fill = if hot {
        base
    } else {
        mix(base, Color32::from_rgb(16, 18, 24), 0.18)
    };
    painter.rect_filled(rect, CornerRadius::same(9), fill);
    let ink = Color32::from_rgb(12, 14, 18);
    painter.text(
        egui::pos2(rect.left() + 8.0, rect.top() + 18.0),
        Align2::LEFT_CENTER,
        chord.name(),
        FontId::proportional(16.0),
        ink,
    );
    for (k, _m) in chord.midi_notes().iter().enumerate() {
        let x = rect.left() + 10.0 + k as f32 * 8.0;
        painter.circle_filled(
            egui::pos2(x, rect.bottom() - 12.0),
            2.4,
            Color32::from_rgba_unmultiplied(12, 14, 18, 190),
        );
    }
}

/// Pictograma del estilo: entero = 3 puntos en columna; arpegio = 3 en diagonal;
/// una nota = un punto grande.
pub fn paint_style_glyph(painter: &egui::Painter, style: Style, c: Pos2, ink: Color32) {
    match style {
        Style::Acorde => {
            for dy in [-5.0, 0.0, 5.0] {
                painter.circle_filled(egui::pos2(c.x, c.y + dy), 3.0, ink);
            }
        }
        Style::Arpegio => {
            painter.circle_filled(egui::pos2(c.x - 5.0, c.y + 5.0), 2.7, ink);
            painter.circle_filled(egui::pos2(c.x, c.y), 2.7, ink);
            painter.circle_filled(egui::pos2(c.x + 5.0, c.y - 5.0), 2.7, ink);
        }
        Style::Nota => {
            painter.circle_filled(c, 5.0, ink);
        }
    }
}

/// Ficha en la cinta. `in_loop = false` la deja apagada (no suena).
/// `active_note`: MIDI de la nota que está sonando ahora mismo en este acorde.
pub fn paint_slot(
    painter: &egui::Painter,
    slot: &Slot,
    rect: Rect,
    in_loop: bool,
    active_note: Option<i32>,
) {
    let base = mood_color(slot.chord.mood());
    let fill = if in_loop {
        base
    } else {
        mix(base, Color32::from_rgb(24, 27, 36), 0.62)
    };
    painter.rect_filled(rect, CornerRadius::same(10), fill);
    let ink = ink_on(slot.chord.mood(), in_loop);

    painter.text(
        egui::pos2(rect.left() + 9.0, rect.top() + 19.0),
        Align2::LEFT_CENTER,
        slot.chord.name(),
        FontId::proportional(17.0),
        ink,
    );
    paint_style_glyph(
        painter,
        slot.style,
        egui::pos2(rect.left() + 16.0, rect.bottom() - 18.0),
        ink,
    );

    for m in slot.chord.midi_notes() {
        let p = egui::pos2(rect.right() - 16.0, pitch_y(m, rect));
        painter.circle_filled(
            p,
            3.6,
            Color32::from_rgba_unmultiplied(ink.r(), ink.g(), ink.b(), 200),
        );
        if active_note == Some(m) {
            painter.circle_filled(p, 4.9, Color32::from_rgb(250, 250, 255));
        }
    }
}

/// Corchete del bucle (cabezal): barra con asa a cada extremo y su texto.
pub fn paint_head_bar(painter: &egui::Painter, x0: f32, x1: f32, top: f32, label: &str) {
    let w = (x1 - x0).max(18.0);
    let bar = Rect::from_min_size(egui::pos2(x0, top), egui::vec2(w, 16.0));
    painter.rect_filled(
        bar,
        CornerRadius::same(6),
        Color32::from_rgba_unmultiplied(120, 190, 255, 70),
    );
    let hl = Rect::from_min_size(bar.min, egui::vec2(9.0, 16.0));
    let hr = Rect::from_min_size(
        egui::pos2(bar.right() - 9.0, bar.top()),
        egui::vec2(9.0, 16.0),
    );
    painter.rect_filled(
        hl,
        CornerRadius::same(4),
        Color32::from_rgba_unmultiplied(150, 205, 255, 230),
    );
    painter.rect_filled(
        hr,
        CornerRadius::same(4),
        Color32::from_rgba_unmultiplied(150, 205, 255, 230),
    );
    let clip = painter.with_clip_rect(bar);
    clip.text(
        bar.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(11.0),
        Color32::from_rgb(10, 14, 20),
    );
}

/// Globo de texto (ayuda al pasar el ratón y cifras solo mientras se arrastra).
pub fn paint_bubble(painter: &egui::Painter, at: Pos2, text: &str) {
    let w = 14.0 + text.chars().count() as f32 * 6.6;
    let r = Rect::from_min_size(at, egui::vec2(w, 20.0));
    painter.rect_filled(r, CornerRadius::same(6), Color32::from_rgb(8, 10, 16));
    painter.text(
        at + egui::vec2(7.0, 10.0),
        Align2::LEFT_CENTER,
        text,
        FontId::proportional(12.0),
        Color32::from_rgb(235, 240, 250),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mezcla_de_colores() {
        let black = Color32::from_rgb(0, 0, 0);
        let white = Color32::from_rgb(255, 255, 255);
        assert_eq!(mix(black, white, 0.5), Color32::from_rgb(128, 128, 128));
        assert_eq!(mix(white, black, 0.0), white);
        assert_eq!(mix(white, black, 1.0), black);
    }
}
