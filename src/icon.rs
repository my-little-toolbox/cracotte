//! Icône de la fenêtre et logo (page d'accueil, page « À propos » et toute
//! page qui porte `@logo`) :
//! `assets/icons/app.svg`, intégré au programme et rendu par resvg.

use eframe::egui::{ColorImage, IconData};
use resvg::{tiny_skia, usvg};

const SVG: &[u8] = include_bytes!("../assets/icons/app.svg");
const SIDE: u32 = 128;

pub fn window_icon() -> IconData {
    render_at(SIDE).unwrap_or_default()
}

/// Logo carré de `side` pixels, pour l'afficher dans l'aide.
pub fn logo(side: u32) -> Option<ColorImage> {
    let icon = render_at(side)?;
    Some(ColorImage::from_rgba_unmultiplied(
        [icon.width as usize, icon.height as usize],
        &icon.rgba,
    ))
}

fn render_at(side: u32) -> Option<IconData> {
    let tree = usvg::Tree::from_data(SVG, &usvg::Options::default()).ok()?;
    let mut pixmap = tiny_skia::Pixmap::new(side, side)?;
    let size = tree.size();
    let scale = (side as f32 / size.width()).min(side as f32 / size.height());
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    // Le système attend des couleurs non prémultipliées.
    let rgba = pixmap
        .pixels()
        .iter()
        .flat_map(|p| {
            let c = p.demultiply();
            [c.red(), c.green(), c.blue(), c.alpha()]
        })
        .collect();
    Some(IconData {
        rgba,
        width: side,
        height: side,
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_icon_renders() {
        let icon = super::render_at(super::SIDE).expect("app.svg illisible");
        assert!(icon.rgba.chunks(4).any(|p| p[3] > 0));
        assert_eq!(super::logo(192).unwrap().size, [192, 192]);
    }

    /// L'icône des documents .crac, installée par install.sh, se lit.
    #[test]
    fn the_document_icon_is_readable() {
        let svg = include_bytes!("../assets/icons/document.svg");
        resvg::usvg::Tree::from_data(svg, &resvg::usvg::Options::default())
            .expect("document.svg illisible");
    }
}
