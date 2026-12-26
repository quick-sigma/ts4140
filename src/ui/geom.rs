use eframe::egui::{self, Rect};

use crate::score::{Slot, MAX_BEATS};

pub const PITCH_LO: i32 = 48;
pub const PITCH_HI: i32 = 71;
pub const TAPE_H: f32 = 128.0;
pub const HEAD_BAR_H: f32 = 18.0;
pub const EDGE_PX: f32 = 10.0;

/// Pasos acumulados antes del acorde `index` (acotado a la cinta).
pub fn cum_steps(slots: &[Slot], index: usize) -> u32 {
    slots
        .iter()
        .take(index.min(slots.len()))
        .map(|s| s.span())
        .sum()
}

pub fn total_steps(slots: &[Slot]) -> u32 {
    cum_steps(slots, slots.len())
}

pub fn slot_at_x(slots: &[Slot], x: f32, pps: f32) -> Option<usize> {
    if x < 0.0 {
        return None;
    }
    let mut acc = 0.0;
    for (i, s) in slots.iter().enumerate() {
        let w = s.span() as f32 * pps;
        if x < acc + w {
            return Some(i);
        }
        acc += w;
    }
    None
}

/// Posición de inserción (0..=len) según los puntos medios de cada acorde.
pub fn insert_index(slots: &[Slot], x: f32, pps: f32) -> usize {
    let mut acc = 0.0;
    for (i, s) in slots.iter().enumerate() {
        let w = s.span() as f32 * pps;
        if x < acc + w * 0.5 {
            return i;
        }
        acc += w;
    }
    slots.len()
}

/// Frontera entre acordes (0..=len) más cercana a x.
pub fn nearest_boundary(slots: &[Slot], x: f32, pps: f32) -> usize {
    let mut acc = 0.0f32;
    let mut best = 0usize;
    let mut best_d = f32::INFINITY;
    for i in 0..=slots.len() {
        let d = (x - acc * pps).abs();
        if d < best_d {
            best_d = d;
            best = i;
        }
        if i < slots.len() {
            acc += slots[i].span() as f32;
        }
    }
    best
}

/// Arrastrar el borde derecho: cada `pps*4` px = un tiempo (negra), 1..=8.
pub fn drag_beats(start: u32, dx: f32, pps: f32) -> u32 {
    let nb = start as f32 + dx / (pps * 4.0).max(1.0);
    (nb.round() as i32).clamp(1, MAX_BEATS as i32) as u32
}

/// Altura visual de una nota MIDI dentro de una ficha (más agudo = más arriba).
pub fn pitch_y(midi: i32, rect: Rect) -> f32 {
    let k = ((midi - PITCH_LO) as f32 / (PITCH_HI - PITCH_LO) as f32).clamp(0.0, 1.0);
    rect.bottom() - 12.0 - k * (rect.height() - 24.0).max(0.0)
}

/// Geometría de un fotograma de la cinta: rectángulo de fichas, escala y pasos totales.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TapeGeom {
    pub tape: Rect,
    pub pps: f32,
    pub total: u32,
}

impl TapeGeom {
    /// `area` es el rectángulo reservado completo (barra del bucle + 6 px + cinta).
    pub fn from_area(area: Rect, slots: &[Slot]) -> Self {
        let total = total_steps(slots).max(16);
        let pps = (area.width() / total as f32).max(4.0);
        let tape = Rect::from_min_max(
            egui::pos2(area.left(), area.top() + HEAD_BAR_H + 6.0),
            area.max,
        );
        TapeGeom { tape, pps, total }
    }

    /// Coordenada x (de pantalla) de un paso, que puede ser fraccionario.
    pub fn x(&self, step: f32) -> f32 {
        self.tape.left() + step * self.pps
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::score::Style;
    use crate::theory::{Chord, Quality};

    fn slots(beats: &[u32]) -> Vec<Slot> {
        beats
            .iter()
            .map(|&b| Slot {
                chord: Chord::new(0, Quality::Major),
                beats: b,
                style: Style::Acorde,
            })
            .collect()
    }

    #[test]
    fn cum_y_slot_at_x() {
        let s = slots(&[2, 3]); // spans 8 y 12 pasos; pps=10 -> x: 0..80 y 80..200
        assert_eq!(cum_steps(&s, 0), 0);
        assert_eq!(cum_steps(&s, 1), 8);
        assert_eq!(cum_steps(&s, 2), 20);
        assert_eq!(cum_steps(&s, 9), 20);
        assert_eq!(total_steps(&s), 20);
        assert_eq!(slot_at_x(&s, -1.0, 10.0), None);
        assert_eq!(slot_at_x(&s, 0.0, 10.0), Some(0));
        assert_eq!(slot_at_x(&s, 79.9, 10.0), Some(0));
        assert_eq!(slot_at_x(&s, 80.0, 10.0), Some(1));
        assert_eq!(slot_at_x(&s, 199.0, 10.0), Some(1));
        assert_eq!(slot_at_x(&s, 200.0, 10.0), None);
    }

    #[test]
    fn insert_index_por_puntos_medios() {
        let s = slots(&[2, 3]); // puntos medios en 40 y 140 px
        assert_eq!(insert_index(&s, -5.0, 10.0), 0);
        assert_eq!(insert_index(&s, 39.0, 10.0), 0);
        assert_eq!(insert_index(&s, 41.0, 10.0), 1);
        assert_eq!(insert_index(&s, 139.0, 10.0), 1);
        assert_eq!(insert_index(&s, 141.0, 10.0), 2);
        assert_eq!(insert_index(&s, 999.0, 10.0), 2);
        assert_eq!(insert_index(&[], 50.0, 10.0), 0);
    }

    #[test]
    fn nearest_boundary_usa_las_fronteras() {
        let s = slots(&[2, 3]); // fronteras en 0, 80 y 200 px
        assert_eq!(nearest_boundary(&s, -10.0, 10.0), 0);
        assert_eq!(nearest_boundary(&s, 30.0, 10.0), 0);
        assert_eq!(nearest_boundary(&s, 50.0, 10.0), 1);
        assert_eq!(nearest_boundary(&s, 135.0, 10.0), 1);
        assert_eq!(nearest_boundary(&s, 145.0, 10.0), 2);
        assert_eq!(nearest_boundary(&s, 999.0, 10.0), 2);
    }

    #[test]
    fn drag_beats_ajusta_duracion() {
        assert_eq!(drag_beats(4, 0.0, 10.0), 4);
        assert_eq!(drag_beats(4, 60.0, 10.0), 6); // 60/40 = 1.5 -> 2
        assert_eq!(drag_beats(4, 1000.0, 10.0), 8);
        assert_eq!(drag_beats(1, -50.0, 10.0), 1);
    }

    #[test]
    fn pitch_y_mapea_los_extremos_visuales() {
        let r = Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(100.0, 100.0));
        assert_eq!(pitch_y(48, r), 88.0);
        assert_eq!(pitch_y(71, r), 12.0);
        assert_eq!(pitch_y(0, r), 88.0);
        assert_eq!(pitch_y(99, r), 12.0);
    }

    #[test]
    fn tape_geom_escala_y_coordenadas() {
        let area = Rect::from_min_size(egui::pos2(10.0, 20.0), egui::vec2(400.0, 152.0));
        let s = slots(&[2, 3]); // 20 pasos -> pps = 400/20 = 20
        let g = TapeGeom::from_area(area, &s);
        assert_eq!(g.total, 20);
        assert_eq!(g.pps, 20.0);
        assert_eq!(g.tape.left(), 10.0);
        assert_eq!(g.tape.top(), 20.0 + 18.0 + 6.0);
        assert_eq!(g.tape.bottom(), area.bottom());
        assert_eq!(g.x(0.0), 10.0);
        assert_eq!(g.x(20.0), 410.0);
        // Cinta vacía: se usan 16 pasos como mínimo para escalar.
        let e = TapeGeom::from_area(area, &[]);
        assert_eq!(e.total, 16);
        assert_eq!(e.pps, 400.0 / 16.0);
    }
}
