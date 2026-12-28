//! Reliefs et flèches de Motif, dessinés au pixel près : arêtes du haut et
//! de gauche d'une couleur, du bas et de droite d'une autre.

use eframe::egui::{Color32, Mesh, Painter, Rect, Shape, pos2};

/// Relief : épaisseur, arêtes du haut et de gauche, du bas et de droite.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bevel {
    pub width: u8,
    pub top_left: Color32,
    pub bottom_right: Color32,
}

impl Bevel {
    /// Le même relief, en creux s'il était en saillie.
    pub const fn inverted(self) -> Self {
        Self {
            width: self.width,
            top_left: self.bottom_right,
            bottom_right: self.top_left,
        }
    }
}

/// Peint le relief à l'intérieur de `rect`, un cadre d'un pixel par pixel
/// d'épaisseur. Les coins opposés vont à l'arête du haut et de gauche.
pub fn paint(painter: &Painter, rect: Rect, bevel: Bevel) {
    for inset in 0..bevel.width {
        let r = rect.shrink(f32::from(inset));
        let fill = |min: (f32, f32), max: (f32, f32), color| {
            let edge = Rect::from_min_max(pos2(min.0, min.1), pos2(max.0, max.1));
            painter.rect_filled(edge, 0.0, color);
        };
        let (lit, dark) = (bevel.top_left, bevel.bottom_right);
        fill((r.left(), r.top()), (r.right(), r.top() + 1.0), lit);
        fill((r.left(), r.top()), (r.left() + 1.0, r.bottom()), lit);
        fill(
            (r.left() + 1.0, r.bottom() - 1.0),
            (r.right(), r.bottom()),
            dark,
        );
        fill(
            (r.right() - 1.0, r.top() + 1.0),
            (r.right(), r.bottom()),
            dark,
        );
    }
}

/// Sens d'une flèche.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

impl Direction {
    /// Axe de la flèche : 0 horizontal, 1 vertical.
    fn axis(self) -> usize {
        match self {
            Self::Left | Self::Right => 0,
            Self::Up | Self::Down => 1,
        }
    }

    /// Pointe vers le haut ou la gauche.
    fn back(self) -> bool {
        matches!(self, Self::Up | Self::Left)
    }
}

/// Flèche de Motif (barre de défilement, sous-menu) au centre de `rect` :
/// triangle plein de `fill`, aux arêtes de `bevel`, éclairées si elles
/// regardent vers le haut ou la gauche.
pub fn arrow(painter: &Painter, rect: Rect, direction: Direction, fill: Color32, bevel: Bevel) {
    // Maillage sans anticrénelage : egui n'affiche pas un `rect_filled`
    // d'un pixel sur un pixel (son lissage le réduit à rien).
    let mut mesh = Mesh::default();
    for (pixels, color) in arrow_pixels(rect, direction, fill, bevel) {
        mesh.add_colored_rect(pixels, color);
    }
    painter.add(Shape::mesh(mesh));
}

/// Rectangle d'un pixel de large le long de `axis` (`along`), étendu en
/// travers de `from` à `to`.
fn line_rect(axis: usize, along: f32, from: f32, to: f32) -> Rect {
    if axis == 0 {
        Rect::from_min_max(pos2(along, from), pos2(along + 1.0, to))
    } else {
        Rect::from_min_max(pos2(from, along), pos2(to, along + 1.0))
    }
}

/// Rectangles d'un pixel d'épaisseur qui dessinent la flèche, dans l'ordre.
fn arrow_pixels(
    rect: Rect,
    direction: Direction,
    fill: Color32,
    bevel: Bevel,
) -> Vec<(Rect, Color32)> {
    let axis = direction.axis();
    let back = direction.back();
    let center = rect.center();
    let (along, across) = (center[axis].floor(), center[1 - axis].floor());
    let (lit, dark) = (bevel.top_left, bevel.bottom_right);
    let mut out = Vec::new();
    let mut put = |along: f32, from: f32, to: f32, color: Color32| {
        out.push((line_rect(axis, along, from, to), color));
    };
    // Hauteur : la moitié du côté ; la base fait deux fois la hauteur moins un.
    let height = (rect.width().min(rect.height()) * 0.5).round().max(3.0) as i32;
    let half = (height / 2) as f32;
    let tip = if back { along - half } else { along + half };
    for r in 0..height {
        let last = r + 1 == height;
        let r = r as f32;
        let row = if back { tip + r } else { tip - r };
        let (from, to) = (across - r, across + r + 1.0);
        if last {
            // La base regarde vers le bas ou la droite (sombre) si la flèche
            // monte ou va à gauche ; vers le haut ou la gauche sinon.
            put(row, from, to, if back { dark } else { lit });
            continue;
        }
        put(row, from, to, fill);
        put(row, from, from + 1.0, lit);
        if r > 0.0 {
            put(row, to - 1.0, to, dark);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_arrow_is_a_shaded_triangle() {
        let (lit, dark, face) = (Color32::WHITE, Color32::BLACK, Color32::RED);
        let bevel = Bevel {
            width: 1,
            top_left: lit,
            bottom_right: dark,
        };
        let rect = Rect::from_min_size(pos2(100.0, 100.0), eframe::egui::vec2(11.0, 11.0));
        let pixels = arrow_pixels(rect, Direction::Right, face, bevel);
        let at = |x: f32, y: f32| {
            pixels
                .iter()
                .rev()
                .find(|(r, _)| r.contains(pos2(x + 0.5, y + 0.5)))
                .map(|(_, c)| *c)
        };
        // Centre (105, 105), hauteur 6 : pointe en x = 108, base en x = 103.
        assert_eq!(at(108.0, 105.0), Some(lit));
        assert_eq!(at(103.0, 100.0), Some(lit));
        assert_eq!(at(103.0, 110.0), Some(lit));
        assert_eq!(at(105.0, 102.0), Some(lit), "arête du haut");
        assert_eq!(at(105.0, 108.0), Some(dark), "arête du bas");
        assert_eq!(at(105.0, 105.0), Some(face));
        assert_eq!(at(109.0, 105.0), None);
    }
}
