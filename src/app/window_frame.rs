//! Cadre de la fenêtre, celui du gestionnaire de fenêtres de CDE (dtwm) :
//! bordure en relief entaillée aux angles, barre de titre avec le bouton du
//! menu de la fenêtre à gauche, ceux qui réduisent et agrandissent à droite.
//! Il remplace la décoration du bureau (`with_decorations(false)`), à qui
//! l'on confie le déplacement et le redimensionnement une fois commencés.
//!
//! Dimensions relevées au pixel près sur le CDE de Solaris ; couleurs dans
//! `cde.rs`.

use eframe::egui::viewport::ResizeDirection;
use eframe::egui::{
    Align2, Context, CursorIcon, Event, FontId, Id, Modifiers, Painter, PointerButton, Pos2,
    RawInput, Rect, Response, Sense, Ui, Vec2, ViewportCommand, pos2, vec2,
};

use super::bevel;
use super::cde::{self, Surface};
use super::menu;

/// Épaisseur de la bordure.
const BORDER: f32 = 5.0;
/// Hauteur de la barre de titre, et côté de ses boutons.
const TITLE: f32 = 19.0;
/// Côté des angles, qui redimensionnent dans les deux sens.
const CORNER: f32 = BORDER + TITLE;
/// Taille du titre.
const FONT_SIZE: f32 = 13.0;

/// Ce que demandent les boutons et le menu de la fenêtre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Minimize,
    /// Agrandir, ou restaurer.
    ToggleMaximized,
    Close,
}

/// État du cadre d'une image à l'autre.
#[derive(Default)]
pub struct WindowFrame {
    /// Intérieur du cadre à la dernière image.
    inside: Option<Rect>,
    /// Le bureau a pris la souris (déplacement, redimensionnement) : egui
    /// n'en verra pas le bouton relâché.
    handed_over: bool,
    /// Champ qui avait le clavier quand on a cliqué sur le cadre.
    focused: Option<Id>,
}

impl WindowFrame {
    /// `pos` est sur le cadre.
    pub fn contains(&self, pos: Pos2) -> bool {
        self.inside.is_some_and(|r| !r.contains(pos))
    }

    /// Avant l'image : relâche pour egui le bouton que le bureau a pris.
    pub fn release_pointer(&mut self, ctx: &Context, input: &mut RawInput) {
        if !std::mem::take(&mut self.handed_over) {
            return;
        }
        if let Some(pos) = ctx.input(|i| i.pointer.latest_pos()) {
            input.events.push(Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            });
        }
    }

    /// Dessine le cadre autour de `ui` ; rend la place qu'il laisse, et vrai
    /// si l'on demande à fermer la fenêtre. En plein écran, pas de cadre.
    pub fn show(&mut self, ui: &mut Ui, title: &str) -> (Rect, bool) {
        let ctx = ui.ctx().clone();
        let outer = ui.max_rect();
        let (active, maximized, fullscreen) = ctx.input(|i| {
            let viewport = i.viewport();
            (
                i.focused,
                viewport.maximized.unwrap_or(false),
                viewport.fullscreen.unwrap_or(false),
            )
        });
        if fullscreen {
            self.inside = None;
            return (outer, false);
        }
        let parts = Parts::new(outer);
        self.inside = Some(parts.inside);

        // Un clic sur le cadre ne prend pas le clavier au document.
        let on_frame = ctx.input(|i| {
            (i.pointer.any_pressed() || i.pointer.any_released())
                && i.pointer.interact_pos().is_some_and(|p| self.contains(p))
        });
        if on_frame {
            self.focused = ctx.memory(|m| m.focused());
        }

        let colors = cde::palette(&ctx).frame(active);
        paint_border(ui.painter(), &parts, colors);
        if !maximized {
            self.resize(ui, &parts);
        }

        let bar = interact(ui, parts.title, "title");
        let menu_button = interact(ui, parts.menu, "menu");
        let minimize = interact(ui, parts.minimize, "minimize");
        let maximize = interact(ui, parts.maximize, "maximize");

        let painter = ui.painter();
        paint_title(painter, parts.title, title, colors);
        for (button, symbol, down) in [
            (&menu_button, vec2(11.0, 4.0), false),
            (&minimize, vec2(4.0, 4.0), false),
            // Reste enfoncé tant que la fenêtre est agrandie.
            (&maximize, vec2(11.0, 11.0), maximized),
        ] {
            let held = button.is_pointer_button_down_on() && button.contains_pointer();
            paint_button(painter, button.rect, symbol, colors, down || held);
        }

        let mut action = menu::window(&menu_button, maximized);
        if menu_button.double_clicked() {
            action = Some(Action::Close);
        } else if minimize.clicked() {
            action = Some(Action::Minimize);
        } else if maximize.clicked() || bar.double_clicked() {
            action = Some(Action::ToggleMaximized);
        } else if bar.drag_started_by(PointerButton::Primary) {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
            self.hand_over(&ctx);
        }
        match action {
            Some(Action::Minimize) => ctx.send_viewport_cmd(ViewportCommand::Minimized(true)),
            Some(Action::ToggleMaximized) => {
                ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
            }
            Some(Action::Close) | None => {}
        }
        (parts.inside, action == Some(Action::Close))
    }

    /// Après l'image : rend le clavier au champ qui l'a perdu par un clic
    /// sur le cadre.
    pub fn settle_focus(&mut self, ctx: &Context) {
        if let Some(id) = self.focused.take() {
            ctx.memory_mut(|m| {
                if m.focused().is_none() {
                    m.request_focus(id);
                }
            });
        }
    }

    /// Bords et angles, à saisir pour redimensionner.
    fn resize(&mut self, ui: &Ui, parts: &Parts) {
        for (i, edge) in parts.edges().into_iter().enumerate() {
            let response = ui.interact(edge, ui.scope_id().with(("window-edge", i)), Sense::DRAG);
            let Some(pos) = ui.input(|i| i.pointer.interact_pos()) else {
                continue;
            };
            // egui rapproche un clic de l'élément voisin : seul compte ce
            // qui tombe sur la bordure même.
            let Some(direction) = parts.resize_direction(pos) else {
                continue;
            };
            if response.hovered() {
                ui.ctx().set_cursor_icon(resize_cursor(direction));
            }
            if response.drag_started_by(PointerButton::Primary) {
                ui.ctx()
                    .send_viewport_cmd(ViewportCommand::BeginResize(direction));
                self.hand_over(ui.ctx());
            }
        }
    }

    fn hand_over(&mut self, ctx: &Context) {
        self.handed_over = true;
        ctx.request_repaint();
    }
}

/// Découpage du cadre.
#[derive(Debug, PartialEq)]
struct Parts {
    outer: Rect,
    menu: Rect,
    title: Rect,
    minimize: Rect,
    maximize: Rect,
    inside: Rect,
}

impl Parts {
    fn new(outer: Rect) -> Self {
        let inner = outer.shrink(BORDER);
        let bar = |left: f32, right: f32| {
            Rect::from_min_max(pos2(left, inner.top()), pos2(right, inner.top() + TITLE))
        };
        let (left, right) = (inner.left(), inner.right());
        Self {
            outer,
            menu: bar(left, left + TITLE),
            title: bar(left + TITLE, right - 2.0 * TITLE),
            minimize: bar(right - 2.0 * TITLE, right - TITLE),
            maximize: bar(right - TITLE, right),
            inside: Rect::from_min_max(pos2(left, inner.top() + TITLE), inner.max),
        }
    }

    /// Les quatre côtés de la bordure : haut, bas, gauche, droite.
    fn edges(&self) -> [Rect; 4] {
        let r = self.outer;
        [
            Rect::from_min_size(r.min, vec2(r.width(), BORDER)),
            Rect::from_min_size(pos2(r.left(), r.bottom() - BORDER), vec2(r.width(), BORDER)),
            Rect::from_min_size(r.min, vec2(BORDER, r.height())),
            Rect::from_min_size(pos2(r.right() - BORDER, r.top()), vec2(BORDER, r.height())),
        ]
    }

    /// Sens du redimensionnement en `pos` ; `None` hors de la bordure.
    fn resize_direction(&self, pos: Pos2) -> Option<ResizeDirection> {
        use ResizeDirection as D;
        let r = self.outer;
        if !r.contains(pos) || r.shrink(BORDER).contains(pos) {
            return None;
        }
        let side = |pos: f32, min: f32, max: f32| {
            if pos < min + CORNER {
                -1
            } else if pos >= max - CORNER {
                1
            } else {
                0
            }
        };
        let x = side(pos.x, r.left(), r.right());
        let y = side(pos.y, r.top(), r.bottom());
        Some(match (x, y) {
            (-1, -1) => D::NorthWest,
            (1, -1) => D::NorthEast,
            (-1, 1) => D::SouthWest,
            (1, 1) => D::SouthEast,
            (-1, _) => D::West,
            (1, _) => D::East,
            (_, -1) => D::North,
            _ => D::South,
        })
    }
}

fn resize_cursor(direction: ResizeDirection) -> CursorIcon {
    match direction {
        ResizeDirection::North => CursorIcon::ResizeNorth,
        ResizeDirection::South => CursorIcon::ResizeSouth,
        ResizeDirection::East => CursorIcon::ResizeEast,
        ResizeDirection::West => CursorIcon::ResizeWest,
        ResizeDirection::NorthEast => CursorIcon::ResizeNorthEast,
        ResizeDirection::SouthEast => CursorIcon::ResizeSouthEast,
        ResizeDirection::NorthWest => CursorIcon::ResizeNorthWest,
        ResizeDirection::SouthWest => CursorIcon::ResizeSouthWest,
    }
}

/// Zone cliquable de la barre de titre ; jamais atteinte par Tab.
fn interact(ui: &Ui, rect: Rect, name: &str) -> Response {
    let id = ui.scope_id().with(("window-frame", name));
    ui.interact(rect, id, Sense::CLICK | Sense::DRAG)
}

/// Bordure : relief de deux pixels à l'extérieur, d'un pixel à l'intérieur,
/// et une entaille de part et d'autre de chaque angle.
fn paint_border(painter: &Painter, parts: &Parts, colors: &Surface) {
    let r = parts.outer;
    for edge in parts.edges() {
        painter.rect_filled(edge, 0.0, colors.fill);
    }
    bevel::paint(painter, r, colors.raised(2));
    bevel::paint(painter, r.shrink(BORDER - 1.0), colors.raised(1).inverted());
    // Entaille : un trait sombre puis un trait clair, sans toucher l'arête
    // extérieure.
    let depth = BORDER - 1.0;
    let notch = |min: Pos2, size: Vec2, step: Vec2| {
        for (i, color) in [colors.shadow, colors.light].into_iter().enumerate() {
            let line = Rect::from_min_size(min + step * i as f32, size);
            painter.rect_filled(line, 0.0, color);
        }
    };
    for x in [r.left() + CORNER - 1.0, r.right() - CORNER - 1.0] {
        for y in [r.top() + 1.0, r.bottom() - BORDER] {
            notch(pos2(x, y), vec2(1.0, depth), vec2(1.0, 0.0));
        }
    }
    for y in [r.top() + CORNER - 1.0, r.bottom() - CORNER - 1.0] {
        for x in [r.left() + 1.0, r.right() - BORDER] {
            notch(pos2(x, y), vec2(depth, 1.0), vec2(0.0, 1.0));
        }
    }
}

/// Titre centré, coupé s'il est trop long.
fn paint_title(painter: &Painter, rect: Rect, title: &str, colors: &Surface) {
    painter.rect_filled(rect, 0.0, colors.fill);
    bevel::paint(painter, rect, colors.raised(1));
    let mut job = eframe::egui::text::LayoutJob::simple_singleline(
        title.to_owned(),
        FontId::proportional(FONT_SIZE),
        colors.text,
    );
    job.wrap = eframe::egui::text::TextWrapping::truncate_at_width((rect.width() - 8.0).max(0.0));
    let galley = painter.layout_job(job);
    let min = Align2::CENTER_CENTER
        .anchor_size(rect.center(), galley.size())
        .min;
    painter.galley(min.round(), galley, colors.text);
}

/// Bouton de la barre de titre : `symbol` en relief en son centre.
fn paint_button(painter: &Painter, rect: Rect, symbol: Vec2, colors: &Surface, down: bool) {
    painter.rect_filled(rect, 0.0, colors.fill);
    let relief = cde::pressed(colors.raised(1), down);
    bevel::paint(painter, rect, relief);
    let min = (rect.min + (rect.size() - symbol) / 2.0).floor();
    bevel::paint(painter, Rect::from_min_size(min, symbol), relief);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parts() -> Parts {
        Parts::new(Rect::from_min_size(Pos2::ZERO, vec2(545.0, 349.0)))
    }

    #[test]
    fn the_title_bar_fills_the_top_of_the_frame() {
        let p = parts();
        assert_eq!(p.menu.left(), BORDER);
        assert_eq!(p.menu.right(), p.title.left());
        assert_eq!(p.title.right(), p.minimize.left());
        assert_eq!(p.minimize.right(), p.maximize.left());
        assert_eq!(p.maximize.right(), 545.0 - BORDER);
        assert_eq!(p.inside.top(), CORNER);
        assert_eq!(p.inside.bottom(), 349.0 - BORDER);
    }

    #[test]
    fn edges_and_corners_resize() {
        let p = parts();
        for (x, y, direction) in [
            (2.0, 2.0, Some(ResizeDirection::NorthWest)),
            (20.0, 2.0, Some(ResizeDirection::NorthWest)),
            (2.0, 20.0, Some(ResizeDirection::NorthWest)),
            (200.0, 2.0, Some(ResizeDirection::North)),
            (543.0, 2.0, Some(ResizeDirection::NorthEast)),
            (2.0, 200.0, Some(ResizeDirection::West)),
            (543.0, 200.0, Some(ResizeDirection::East)),
            (2.0, 347.0, Some(ResizeDirection::SouthWest)),
            (200.0, 347.0, Some(ResizeDirection::South)),
            (543.0, 330.0, Some(ResizeDirection::SouthEast)),
            // Barre de titre, document, hors de la fenêtre.
            (200.0, 12.0, None),
            (200.0, 200.0, None),
            (600.0, 200.0, None),
        ] {
            assert_eq!(p.resize_direction(pos2(x, y)), direction, "{x}, {y}");
        }
    }
}
