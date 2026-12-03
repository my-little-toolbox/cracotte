//! Barres de défilement dessinées d'après le thème tartan : composants
//! `scrollbar` (fond, tramé ou non ; `:active` sous le pointeur maintenu),
//! `scrollbar-thumb`, `scrollbar-arrow` (`arrow-shape` : triangle en relief
//! de Motif, ou bouton carré à petite flèche de Windows 95). Mécanique
//! reprise de Wasabi (`theme/scrollbar.rs`). Sans thème tartan, les barres
//! d'egui.
//!
//! egui ne permet pas de redessiner ses barres. Elles gardent leur place
//! (même largeur, sans marge : `bevel_layout`) mais ne réagissent plus ;
//! celles-ci sont dessinées par-dessus. Un défilement demandé ici est appliqué
//! à l'image suivante, avant que la zone ne soit affichée.

use eframe::egui::{
    Id, Painter, Rangef, Rect, Response, ScrollArea, Sense, Ui, Vec2b,
    containers::scroll_area::ScrollAreaOutput, containers::scroll_area::ScrollSource,
};

use super::cde::Chrome;

/// Défilement d'un clic sur une flèche.
const LINE: f32 = 20.0;
/// Longueur minimale du curseur.
const MIN_THUMB: f32 = 12.0;
/// Délai avant la répétition d'un bouton maintenu, puis intervalle.
const REPEAT_DELAY: f64 = 0.4;
const REPEAT_INTERVAL: f64 = 0.05;

/// Affiche la zone `area` (identifiée par `salt`, défilant selon `axes`)
/// avec ces barres ; rend la sortie de la zone (décalage, tailles).
pub fn show<R>(
    ui: &mut Ui,
    salt: &str,
    axes: Vec2b,
    area: ScrollArea,
    add: impl FnOnce(ScrollArea, &mut Ui) -> ScrollAreaOutput<R>,
) -> ScrollAreaOutput<R> {
    // Sans thème tartan : les barres d'egui, telles quelles.
    if !Chrome::of(ui.ctx()).themed {
        return add(area.id_salt(salt), ui);
    }
    let id = ui.make_persistent_id(salt);
    let memory_id = id.with("classic-bars");
    let mut memory: Memory = ui.data(|d| d.get_temp(memory_id)).unwrap_or_default();

    let mut area = area.id_salt(salt).scroll_source(ScrollSource {
        scroll_bar: false,
        ..ScrollSource::default()
    });
    if let Some(x) = memory.pending[0].take() {
        area = area.horizontal_scroll_offset(x);
    }
    if let Some(y) = memory.pending[1].take() {
        area = area.vertical_scroll_offset(y);
    }

    // Une zone imbriquée (verticale dans une horizontale, comme la vue
    // « Détails ») signale ici sa barre verticale.
    let shown_id = Id::unique("classic-bars-vertical");
    ui.data_mut(|d| d.insert_temp::<Option<Rect>>(shown_id, None));
    let output = add(area, ui);
    let nested: Option<Rect> = ui
        .data(|d| d.get_temp::<Option<Rect>>(shown_id))
        .unwrap_or_default();
    let vertical = bars(ui, &output, axes, nested, &mut memory).or(nested);
    ui.data_mut(|d| d.insert_temp(shown_id, vertical));
    ui.data_mut(|d| d.insert_temp(memory_id, memory));
    output
}

/// Ce qu'une zone retient d'une image à l'autre.
#[derive(Clone, Copy, Default)]
struct Memory {
    /// Position à appliquer à l'image suivante, par axe.
    pending: [Option<f32>; 2],
    /// Distance entre le pointeur et le début du curseur saisi, par axe.
    grab: [Option<f32>; 2],
    /// Bouton (ou côté du fond) maintenu, et prochaine répétition.
    held: Option<(usize, Step)>,
    repeat_at: f64,
}

/// Effet d'un clic maintenu.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Step {
    LineBack,
    LineForward,
    PageBack,
    PageForward,
}

/// Dessine les barres de la zone et rend le rectangle de sa barre verticale.
/// `nested` : barre verticale d'une zone imbriquée, déjà dessinée.
fn bars<R>(
    ui: &Ui,
    output: &ScrollAreaOutput<R>,
    axes: Vec2b,
    nested: Option<Rect>,
    memory: &mut Memory,
) -> Option<Rect> {
    let width = ui.spacing().scroll.bar_width;
    let inner = output.inner_rect;
    let clip = ui.clip_rect();
    let offset = output.state.clamped_offset();
    let mut shown = [None, None];
    let mut corner = None;

    for d in 0..2 {
        let viewport = inner.size()[d];
        let content = output.content_size[d];
        if !axes[d] || content <= viewport.ceil() {
            memory.grab[d] = None;
            continue;
        }
        // Collée au contenu, ramenée dans la partie visible si besoin (comme egui).
        let end = (inner.max[1 - d] + width).min(clip.max[1 - d]);
        let cross = Rangef::new(end - width, end);
        let axis = Axis { d, cross };
        let mut along_end = inner.max[d];
        // Barre verticale imbriquée qui descend jusqu'à celle-ci : la
        // horizontale s'arrête avant, et le coin reste vide.
        if d == 0
            && let Some(v) = nested.filter(|v| touches_corner(*v, along_end, cross.min))
        {
            along_end = v.min.x;
            corner = Some(Rect::from_x_y_ranges(v.x_range(), cross));
        }
        let mut bar = Bar {
            along: inner.min[d]..=along_end,
            viewport,
            content,
            offset: offset[d],
        };
        bar.interact(ui, output.id, axis, memory);
        bar.paint(ui, axis, memory);
        shown[d] = Some(cross);
    }

    // Coin entre les deux barres.
    if let [Some(bottom), Some(right)] = shown {
        corner = Some(Rect::from_x_y_ranges(right, bottom));
    }
    if let Some(corner) = corner {
        ui.painter()
            .rect_filled(corner, 0.0, Chrome::of(ui.ctx()).panel);
    }
    shown[1].map(|right| Rect::from_x_y_ranges(right, inner.y_range()))
}

/// Vrai si la barre verticale `v` finit à droite en `right` et descend
/// jusqu'à `top`, le haut d'une barre horizontale.
fn touches_corner(v: Rect, right: f32, top: f32) -> bool {
    (v.max.x - right).abs() <= 1.0 && (v.max.y - top).abs() <= 1.0 && v.min.y < top
}

/// Orientation d'une barre : `d` est l'axe de défilement (0 horizontal).
#[derive(Clone, Copy)]
struct Axis {
    d: usize,
    cross: Rangef,
}

impl Axis {
    fn rect(self, along: Rangef) -> Rect {
        if self.d == 0 {
            Rect::from_x_y_ranges(along, self.cross)
        } else {
            Rect::from_x_y_ranges(self.cross, along)
        }
    }
}

struct Bar {
    along: std::ops::RangeInclusive<f32>,
    viewport: f32,
    content: f32,
    offset: f32,
}

impl Bar {
    fn parts(&self, thickness: f32) -> Parts {
        parts(
            Rangef::new(*self.along.start(), *self.along.end()),
            thickness,
            self.viewport,
            self.content,
            self.offset,
        )
    }

    fn max_offset(&self) -> f32 {
        (self.content - self.viewport).max(0.0)
    }

    fn scroll_to(&mut self, offset: f32, memory: &mut Memory, d: usize) {
        self.offset = offset.clamp(0.0, self.max_offset());
        memory.pending[d] = Some(self.offset);
    }

    fn interact(&mut self, ui: &Ui, id: Id, axis: Axis, memory: &mut Memory) {
        let d = axis.d;
        let parts = self.parts(axis.cross.span());
        let pointer = ui.input(|i| i.pointer.interact_pos());
        let now = ui.input(|i| i.time);
        let sense = Sense::CLICK | Sense::DRAG;

        // Le fond d'abord : le curseur, ajouté ensuite, passe dessus.
        let track = ui.interact(axis.rect(parts.track), id.with(("track", d)), sense);
        let back = ui.interact(axis.rect(parts.back), id.with(("back", d)), sense);
        let forward = ui.interact(axis.rect(parts.forward), id.with(("forward", d)), sense);
        let thumb = parts
            .thumb
            .map(|t| ui.interact(axis.rect(t), id.with(("thumb", d)), Sense::DRAG));

        // Curseur saisi.
        if let (Some(thumb), Some(range), Some(pos)) = (&thumb, parts.thumb, pointer) {
            if thumb.drag_started() {
                memory.grab[d] = Some(pos[d] - range.min);
            }
            if thumb.dragged()
                && let Some(grab) = memory.grab[d]
            {
                let offset = offset_for_thumb(parts.track, range.span(), pos[d] - grab, self);
                self.scroll_to(offset, memory, d);
                ui.ctx().request_repaint();
            }
            if !thumb.dragged() {
                memory.grab[d] = None;
            }
        }

        // Boutons et fond maintenus : un pas tout de suite, puis en rafale.
        // Un clic bref peut appuyer et relâcher dans la même image.
        let pressed_now = ui.input(|i| i.pointer.primary_pressed());
        let pointer = pointer.map(|pos| (pos, pressed_now));
        let held = held_step(&back, &forward, &track, parts.thumb, d, pointer);
        let current = memory.held.filter(|(axis_d, _)| *axis_d == d);
        match held {
            Some(step) => {
                let first = pressed_now || current.map(|(_, s)| s) != Some(step);
                if first || now >= memory.repeat_at {
                    let delta = match step {
                        Step::LineBack => -LINE,
                        Step::LineForward => LINE,
                        Step::PageBack => -self.viewport,
                        Step::PageForward => self.viewport,
                    };
                    self.scroll_to(self.offset + delta, memory, d);
                    memory.held = Some((d, step));
                    memory.repeat_at = now + if first { REPEAT_DELAY } else { REPEAT_INTERVAL };
                }
                ui.ctx()
                    .request_repaint_after_secs((memory.repeat_at - now).max(0.0) as f32);
            }
            None if current.is_some() => {
                // Bouton relâché, ou pointeur sorti du bouton.
                if !back.is_pointer_button_down_on()
                    && !forward.is_pointer_button_down_on()
                    && !track.is_pointer_button_down_on()
                {
                    memory.held = None;
                }
            }
            None => {}
        }
    }

    fn paint(&self, ui: &Ui, axis: Axis, memory: &Memory) {
        let painter = ui.painter();
        let parts = self.parts(axis.cross.span());
        let held = memory
            .held
            .filter(|(d, _)| *d == axis.d)
            .map(|(_, step)| step);
        let pressed = |step| held == Some(step);

        // Fond (en creux sous Motif, tramé sous Windows 95).
        let chrome = Chrome::of(ui.ctx());
        let bar = axis.rect(Rangef::new(parts.back.min, parts.forward.max));
        tartan::background(painter, bar, &chrome.scrollbar, chrome.panel);
        tartan::component_bevel(painter, bar, &chrome.scrollbar);
        let inset = chrome.scrollbar.bevel_width();
        if let Some(thumb) = parts.thumb {
            // Côté du fond maintenu, si le thème le distingue.
            let held_side = if pressed(Step::PageBack) {
                Some(Rangef::new(parts.track.min, thumb.min))
            } else if pressed(Step::PageForward) {
                Some(Rangef::new(thumb.max, parts.track.max))
            } else {
                None
            };
            if chrome.scrollbar_active != chrome.scrollbar
                && let Some(range) = held_side.filter(|r| r.span() > 0.0)
            {
                let rect = axis.rect(range).shrink2(cross_inset(axis.d, inset));
                tartan::background(painter, rect, &chrome.scrollbar_active, chrome.panel);
            }
            let rect = axis.rect(thumb).shrink2(cross_inset(axis.d, inset));
            tartan::background(painter, rect, &chrome.scrollbar_thumb, chrome.panel);
            tartan::component_bevel(painter, rect, &chrome.scrollbar_thumb);
        }
        for (range, back, step) in [
            (parts.back, true, Step::LineBack),
            (parts.forward, false, Step::LineForward),
        ] {
            let rect = axis.rect(range).shrink(inset);
            arrow(painter, rect, axis.d, back, pressed(step));
        }
    }
}

/// Retrait du curseur dans l'épaisseur de la barre (le relief du fond).
fn cross_inset(d: usize, inset: f32) -> eframe::egui::Vec2 {
    if d == 0 {
        eframe::egui::vec2(0.0, inset)
    } else {
        eframe::egui::vec2(inset, 0.0)
    }
}

/// Bouton, fond ou côté du fond maintenu sous le pointeur. Comme sous
/// Motif, le défilement s'interrompt quand le pointeur quitte la zone
/// (ou, sur le fond, quand le curseur l'a rejoint).
fn held_step(
    back: &Response,
    forward: &Response,
    track: &Response,
    thumb: Option<Rangef>,
    d: usize,
    pointer: Option<(eframe::egui::Pos2, bool)>,
) -> Option<Step> {
    let (pos, pressed_now) = pointer?;
    let under = |r: &Response| {
        r.rect.contains(pos) && (r.is_pointer_button_down_on() || pressed_now && r.hovered())
    };
    if under(back) {
        return Some(Step::LineBack);
    }
    if under(forward) {
        return Some(Step::LineForward);
    }
    if under(track) {
        let thumb = thumb?;
        if pos[d] < thumb.min {
            return Some(Step::PageBack);
        }
        if pos[d] > thumb.max {
            return Some(Step::PageForward);
        }
    }
    None
}

/// Découpage d'une barre le long de son axe.
#[derive(Debug, PartialEq)]
struct Parts {
    back: Rangef,
    forward: Rangef,
    track: Rangef,
    /// Absent quand la barre est trop courte pour le loger.
    thumb: Option<Rangef>,
}

fn parts(bar: Rangef, thickness: f32, viewport: f32, content: f32, offset: f32) -> Parts {
    // Boutons carrés, réduits si la barre est trop courte pour les deux.
    let button = thickness.min(bar.span() / 2.0);
    let back = Rangef::new(bar.min, bar.min + button);
    let forward = Rangef::new(bar.max - button, bar.max);
    let track = Rangef::new(back.max, forward.min);

    let length = (track.span() * viewport / content.max(1.0))
        .round()
        .max(MIN_THUMB);
    let thumb = (length <= track.span()).then(|| {
        let max_offset = (content - viewport).max(1.0);
        let fraction = (offset / max_offset).clamp(0.0, 1.0);
        let start = (track.min + (track.span() - length) * fraction).round();
        Rangef::new(start, start + length)
    });
    Parts {
        back,
        forward,
        track,
        thumb,
    }
}

/// Position du contenu quand le curseur, long de `length`, commence à `start`.
fn offset_for_thumb(track: Rangef, length: f32, start: f32, bar: &Bar) -> f32 {
    let room = track.span() - length;
    if room <= 0.0 {
        return 0.0;
    }
    ((start - track.min) / room).clamp(0.0, 1.0) * bar.max_offset()
}

/// Flèche d'une extrémité de la barre, de la forme voulue par le thème :
/// triangle en relief de Motif (`relief`), ou bouton carré à petite flèche
/// de Windows 95 (`glyph`), cerné par `border` et décalé d'un pixel une
/// fois enfoncé.
fn arrow(painter: &Painter, rect: Rect, d: usize, back: bool, down: bool) {
    let chrome = Chrome::of(painter.ctx());
    let style = if down {
        &chrome.scrollbar_arrow_active
    } else {
        &chrome.scrollbar_arrow
    };
    let direction = match (d, back) {
        (1, true) => tartan::Direction::Up,
        (1, false) => tartan::Direction::Down,
        (_, true) => tartan::Direction::Left,
        (_, false) => tartan::Direction::Right,
    };
    let mut glyph = rect;
    if style.arrow_shape == Some(tartan::ArrowShape::Glyph) {
        let mut face = rect;
        if let Some((width, color)) = style.border.filter(|(w, _)| *w > 0.0) {
            painter.rect_filled(rect, 0.0, color);
            face = rect.shrink(width);
        }
        tartan::background(painter, face, style, chrome.panel);
        tartan::component_bevel(painter, rect, style);
        if down {
            glyph = rect.translate(eframe::egui::vec2(1.0, 1.0));
        }
    }
    tartan::arrow(painter, glyph, direction, style, chrome.panel, chrome.text);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bar() -> Rangef {
        Rangef::new(0.0, 216.0)
    }

    #[test]
    fn buttons_are_square_at_both_ends() {
        let p = parts(bar(), 16.0, 100.0, 400.0, 0.0);
        assert_eq!(p.back, Rangef::new(0.0, 16.0));
        assert_eq!(p.forward, Rangef::new(200.0, 216.0));
        assert_eq!(p.track, Rangef::new(16.0, 200.0));
    }

    #[test]
    fn thumb_is_proportional_and_follows_offset() {
        // Un quart du contenu visible : curseur d'un quart du fond.
        let top = parts(bar(), 16.0, 100.0, 400.0, 0.0).thumb.unwrap();
        assert_eq!(top, Rangef::new(16.0, 62.0));
        let bottom = parts(bar(), 16.0, 100.0, 400.0, 300.0).thumb.unwrap();
        assert_eq!(bottom, Rangef::new(154.0, 200.0));
    }

    #[test]
    fn thumb_keeps_a_minimal_length_or_disappears() {
        let long = parts(bar(), 16.0, 10.0, 100_000.0, 0.0).thumb.unwrap();
        assert_eq!(long.span(), MIN_THUMB);
        let short = parts(Rangef::new(0.0, 36.0), 16.0, 10.0, 100.0, 0.0);
        assert_eq!(short.thumb, None);
        // Trop courte pour deux boutons entiers : ils se partagent la place.
        let tiny = parts(Rangef::new(0.0, 20.0), 16.0, 10.0, 100.0, 0.0);
        assert_eq!(tiny.back, Rangef::new(0.0, 10.0));
        assert_eq!(tiny.track.span(), 0.0);
    }

    #[test]
    fn dragging_the_thumb_maps_back_to_the_offset() {
        let b = Bar {
            along: 0.0..=216.0,
            viewport: 100.0,
            content: 400.0,
            offset: 0.0,
        };
        let track = Rangef::new(16.0, 200.0);
        assert_eq!(offset_for_thumb(track, 46.0, 16.0, &b), 0.0);
        assert_eq!(offset_for_thumb(track, 46.0, 154.0, &b), 300.0);
        assert_eq!(offset_for_thumb(track, 46.0, 500.0, &b), 300.0);
        assert_eq!(offset_for_thumb(track, 46.0, 85.0, &b), 150.0);
    }
}
