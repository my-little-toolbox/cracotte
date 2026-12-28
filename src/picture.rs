//! Images d'un document : un bloc `Kind::Image`, écrit comme une
//! instruction `@image` (voir `docs/format/images.md`).
//!
//! ```text
//! @image.file photos/chat.jpg      image liée : un fichier à côté du document
//! @image.size 320x240
//!
//! @image.embed img1                image intégrée : ses données en fin de fichier
//! @image.size 320x240
//! …
//! @data img1 image/webp
//! UklGRl4AAABXRUJQVlA4TFEAAAAvB8ABAA…
//! ```
//!
//! Une image intégrée garde son fichier tel quel (un JPEG reste un JPEG :
//! sa compression vaut mieux que tout ce qu'on lui ajouterait) ; une image
//! collée, qui arrive en pixels bruts, est compressée sans perte (WebP ou
//! PNG, le plus petit). Les données, en base64, sont rangées à la fin du
//! fichier pour ne pas couper la lecture du texte, une seule fois par
//! image même affichée deux fois.
//!
//! La taille (`@image.size`) est celle de l'affichage, en points pour la
//! taille de texte par défaut (`style::TEXT_SIZE`) : elle suit la taille du
//! texte du thème (`style::image_size`).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use egui::{ColorImage, Context, TextureHandle, TextureOptions};

use crate::document::{Blob, Document};
use crate::instruction::Instruction;

/// Nom de l'instruction d'une image.
pub const IMAGE: &str = "image";
/// Clef du chemin d'une image liée.
pub const FILE: &str = "file";
/// Clef du nom d'une image intégrée (ses données : `@data nom type`).
pub const EMBED: &str = "embed";
/// Clef de la taille affichée, `320x240`.
pub const SIZE: &str = "size";
/// Instruction des données d'une image intégrée, en fin de fichier.
pub const DATA: &str = "data";

/// Largeur la plus grande d'une image qu'on vient d'insérer (en points,
/// à la taille de texte par défaut) ; elle se redimensionne ensuite.
pub const INITIAL_WIDTH: u32 = 600;
/// Taille la plus petite d'un côté (redimensionnement).
pub const MIN_SIDE: u32 = 16;
/// Côté le plus grand d'une texture : une image plus grande est réduite
/// pour l'affichage (le fichier, lui, ne change pas).
const MAX_TEXTURE_SIDE: u32 = 4096;
/// Longueur des lignes de base64 dans le fichier.
const LINE: usize = 76;

/// D'où vient une image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// Fichier : chemin relatif au dossier du document, `~/…` ou absolu.
    File(String),
    /// Données intégrées au document (`Document::blobs`), par leur nom.
    Embedded(String),
}

/// Ce que dit l'instruction d'une image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub source: Option<Source>,
    /// Taille affichée, `[largeur, hauteur]` ; `None` : taille naturelle.
    pub size: Option<[u32; 2]>,
}

impl Picture {
    /// Lit le texte d'un bloc image (`image.file …`, `image.size …`). Une
    /// valeur sans clef (`@image chemin`) est un fichier.
    pub fn read(text: &str) -> Self {
        let instruction = Instruction::read(text);
        let key = |name: &str| {
            instruction
                .keys
                .iter()
                .find(|(k, _)| k == name)
                .map(|(_, v)| v.trim())
                .filter(|v| !v.is_empty())
        };
        let plain = instruction
            .value
            .as_deref()
            .map(str::trim)
            .filter(|v| !v.is_empty());
        let source = match (key(EMBED), key(FILE).or(plain)) {
            (Some(name), _) => Some(Source::Embedded(name.to_owned())),
            (None, Some(path)) => Some(Source::File(path.to_owned())),
            (None, None) => None,
        };
        Self {
            source,
            size: key(SIZE).and_then(read_size),
        }
    }

    /// Texte d'un nouveau bloc image.
    pub fn text(source: &Source, size: Option<[u32; 2]>) -> String {
        let mut instruction = Instruction {
            name: IMAGE.to_owned(),
            ..Default::default()
        };
        let (key, value) = match source {
            Source::File(path) => (FILE, path),
            Source::Embedded(name) => (EMBED, name),
        };
        instruction.keys.push((key.to_owned(), value.clone()));
        if let Some(size) = size {
            instruction.keys.push((SIZE.to_owned(), write_size(size)));
        }
        instruction.write()
    }
}

/// Le texte `text` d'un bloc image, sa clef `key` changée (ajoutée si elle
/// manque) ; les autres clefs restent telles quelles. `None` : retirée.
pub fn with_key(text: &str, key: &str, value: Option<&str>) -> String {
    let mut instruction = Instruction::read(text);
    instruction.name = IMAGE.to_owned();
    match (instruction.keys.iter().position(|(k, _)| k == key), value) {
        (Some(i), Some(value)) => instruction.keys[i].1 = value.to_owned(),
        (Some(i), None) => {
            instruction.keys.remove(i);
        }
        (None, Some(value)) => instruction.keys.push((key.to_owned(), value.to_owned())),
        (None, None) => {}
    }
    instruction.write()
}

/// Le bloc `text` passe à une autre source (lien ↔ intégration).
pub fn with_source(text: &str, source: &Source) -> String {
    let mut instruction = Instruction::read(text);
    instruction.value = None;
    instruction.keys.retain(|(k, _)| k != FILE && k != EMBED);
    let (key, value) = match source {
        Source::File(path) => (FILE, path),
        Source::Embedded(name) => (EMBED, name),
    };
    instruction.keys.insert(0, (key.to_owned(), value.clone()));
    instruction.name = IMAGE.to_owned();
    instruction.write()
}

/// `320x240` (aussi `320×240`, `320 x 240`).
pub fn read_size(text: &str) -> Option<[u32; 2]> {
    let (w, h) = text.split_once(['x', 'X', '×'])?;
    let w: u32 = w.trim().parse().ok()?;
    let h: u32 = h.trim().parse().ok()?;
    (w > 0 && h > 0).then_some([w, h])
}

pub fn write_size([w, h]: [u32; 2]) -> String {
    format!("{w}x{h}")
}

/// Taille d'une image qu'on vient d'insérer : sa taille naturelle, réduite
/// à `INITIAL_WIDTH` de large au plus.
pub fn initial_size([w, h]: [u32; 2]) -> [u32; 2] {
    if w <= INITIAL_WIDTH {
        return [w.max(1), h.max(1)];
    }
    let h = (u64::from(h) * u64::from(INITIAL_WIDTH) / u64::from(w)).max(1);
    [INITIAL_WIDTH, h as u32]
}

/// `size` multiplié par `factor`, proportions gardées, côtés d'au moins
/// `MIN_SIDE`.
pub fn scaled([w, h]: [u32; 2], factor: f32) -> [u32; 2] {
    let ratio = w as f32 / h as f32;
    let w = (w as f32 * factor).round().max(MIN_SIDE as f32);
    let h = (w / ratio).round().max(MIN_SIDE as f32);
    [w as u32, h as u32]
}

/// Les noms des images intégrées qu'affiche encore le document, dans
/// l'ordre de leur première image.
pub fn embedded_names(doc: &Document) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for block in doc
        .blocks
        .iter()
        .filter(|b| b.kind == crate::document::Kind::Image)
    {
        if let Some(Source::Embedded(name)) = Picture::read(&block.text).source
            && !names.contains(&name)
        {
            names.push(name);
        }
    }
    names
}

// ---------------------------------------------------------------- base64

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Base64 (alphabet standard, `=` de remplissage), en lignes de `LINE`
/// caractères.
pub fn encode_base64(data: &[u8]) -> Vec<String> {
    let mut text = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            if i <= chunk.len() {
                text.push(ALPHABET[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                text.push('=');
            }
        }
    }
    text.as_bytes()
        .chunks(LINE)
        .map(|line| String::from_utf8_lossy(line).into_owned())
        .collect()
}

/// Lit du base64 ; blancs et retours à la ligne ignorés. `None` au premier
/// caractère étranger.
pub fn decode_base64(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let (mut bits, mut count) = (0u32, 0u32);
    for c in text.bytes() {
        if c.is_ascii_whitespace() {
            continue;
        }
        if c == b'=' {
            break;
        }
        let value = ALPHABET.iter().position(|&a| a == c)? as u32;
        bits = (bits << 6) | value;
        count += 6;
        if count >= 8 {
            count -= 8;
            out.push((bits >> count) as u8);
            bits &= (1 << count) - 1;
        }
    }
    Some(out)
}

// ------------------------------------------------------- fichiers d'image

/// Type MIME et taille naturelle d'une image lue dans `data` (PNG, JPEG,
/// WebP, GIF), sans la décoder entièrement.
pub fn probe(data: &[u8]) -> Result<(&'static str, [u32; 2]), String> {
    let format = image::guess_format(data).map_err(|_| unknown_format())?;
    let mime = match format {
        image::ImageFormat::Png => "image/png",
        image::ImageFormat::Jpeg => "image/jpeg",
        image::ImageFormat::WebP => "image/webp",
        image::ImageFormat::Gif => "image/gif",
        _ => return Err(unknown_format()),
    };
    let reader = image::ImageReader::with_format(std::io::Cursor::new(data), format);
    let (w, h) = reader.into_dimensions().map_err(|e| e.to_string())?;
    Ok((mime, [w, h]))
}

fn unknown_format() -> String {
    "format d'image non reconnu (PNG, JPEG, WebP ou GIF)".to_owned()
}

/// Extensions des fichiers d'image proposés à l'insertion.
pub const EXTENSIONS: [&str; 5] = ["png", "jpg", "jpeg", "webp", "gif"];

/// Le fichier `path` a l'extension d'une image.
pub fn is_image_path(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| EXTENSIONS.contains(&e.to_lowercase().as_str()))
}

/// Pixels décodés de `data`, à la taille de l'image.
pub fn pixels(data: &[u8]) -> Result<ColorImage, String> {
    let image = image::load_from_memory(data).map_err(|e| e.to_string())?;
    Ok(color_image(&image))
}

fn color_image(image: &image::DynamicImage) -> ColorImage {
    let rgba = image.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    ColorImage::from_rgba_unmultiplied(size, rgba.as_raw())
}

/// Pixels décodés de `data`, réduits si l'image dépasse
/// `MAX_TEXTURE_SIDE`.
fn decode(data: &[u8]) -> Result<ColorImage, String> {
    let image = image::load_from_memory(data).map_err(|e| e.to_string())?;
    let image = if image.width().max(image.height()) > MAX_TEXTURE_SIDE {
        image.resize(
            MAX_TEXTURE_SIDE,
            MAX_TEXTURE_SIDE,
            image::imageops::FilterType::Triangle,
        )
    } else {
        image
    };
    Ok(color_image(&image))
}

/// Compresse sans perte des pixels (image collée) : WebP ou PNG, le plus
/// petit des deux. Renvoie le type MIME et les données.
pub fn compress(image: &ColorImage) -> Result<(&'static str, Vec<u8>), String> {
    use image::ImageEncoder;
    let [w, h] = [image.size[0] as u32, image.size[1] as u32];
    let rgba: Vec<u8> = image
        .pixels
        .iter()
        .flat_map(|p| p.to_srgba_unmultiplied())
        .collect();
    let color = image::ExtendedColorType::Rgba8;
    let mut webp = Vec::new();
    image::codecs::webp::WebPEncoder::new_lossless(&mut webp)
        .write_image(&rgba, w, h, color)
        .map_err(|e| e.to_string())?;
    let mut png = Vec::new();
    image::codecs::png::PngEncoder::new_with_quality(
        &mut png,
        image::codecs::png::CompressionType::Best,
        image::codecs::png::FilterType::Adaptive,
    )
    .write_image(&rgba, w, h, color)
    .map_err(|e| e.to_string())?;
    Ok(if webp.len() <= png.len() {
        ("image/webp", webp)
    } else {
        ("image/png", png)
    })
}

/// Chemin d'une image liée : `~/…` part du dossier personnel, un chemin
/// relatif du dossier du document (`base`), `file://` est accepté.
pub fn resolve(path: &str, base: Option<&Path>) -> PathBuf {
    let path = path.strip_prefix("file://").unwrap_or(path);
    if let Some(rest) = path.strip_prefix("~/")
        && let Some(home) = std::env::var_os("HOME")
    {
        return PathBuf::from(home).join(rest);
    }
    let path = PathBuf::from(path);
    match base {
        Some(base) if path.is_relative() => base.join(path),
        _ => path,
    }
}

/// Chemin à écrire pour lier `path` depuis un document du dossier `base` :
/// relatif s'il est sous ce dossier, `~/…` sous le dossier personnel,
/// absolu sinon.
pub fn link_path(path: &Path, base: Option<&Path>) -> String {
    if let Some(rest) = base.and_then(|b| path.strip_prefix(b).ok()) {
        return rest.to_string_lossy().into_owned();
    }
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from)
        && let Ok(rest) = path.strip_prefix(&home)
    {
        return format!("~/{}", rest.to_string_lossy());
    }
    path.to_string_lossy().into_owned()
}

// ------------------------------------------------------------ textures

/// Une image prête à dessiner, ou pourquoi elle ne l'est pas.
#[derive(Clone)]
pub struct Loaded {
    pub texture: TextureHandle,
    /// Taille naturelle, en pixels.
    pub size: [u32; 2],
}

type Cache = HashMap<String, Result<Loaded, String>>;

/// Texture de l'image `picture` du document `doc` (`base` : dossier du
/// document, pour une image liée), décodée une fois puis gardée dans le
/// contexte egui. Une image liée est relue quand son fichier change.
pub fn load(
    ctx: &Context,
    doc: &Document,
    picture: &Picture,
    base: Option<&Path>,
) -> Result<Loaded, String> {
    // Où lire l'image : données du document, ou fichier.
    enum Origin {
        Blob(std::sync::Arc<[u8]>),
        File(PathBuf),
    }
    let (key, origin) = match &picture.source {
        None => return Err("image sans fichier".to_owned()),
        Some(Source::Embedded(name)) => {
            let blob = doc
                .blobs
                .get(name)
                .ok_or_else(|| format!("données « {name} » absentes du document"))?;
            (
                format!("blob:{:x}:{}", blob.hash, blob.data.len()),
                Origin::Blob(blob.data.clone()),
            )
        }
        Some(Source::File(path)) => {
            let full = resolve(path, base);
            let meta = std::fs::metadata(&full)
                .map_err(|e| format!("{} : {}", full.display(), io_message(&e)))?;
            let stamp = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_nanos());
            (
                format!("file:{}:{stamp}:{}", full.display(), meta.len()),
                Origin::File(full),
            )
        }
    };
    let id = egui::Id::unique("cracotte-images");
    if let Some(found) = ctx.data(|d| d.get_temp::<Cache>(id).and_then(|c| c.get(&key).cloned())) {
        return found;
    }
    let data = match origin {
        Origin::Blob(data) => Ok(data.to_vec()),
        Origin::File(path) => {
            std::fs::read(&path).map_err(|e| format!("{} : {}", path.display(), io_message(&e)))
        }
    };
    let loaded = data.and_then(|data| {
        let (_, size) = probe(&data)?;
        let pixels = decode(&data)?;
        let texture = ctx.load_texture(&key, pixels, TextureOptions::LINEAR);
        Ok(Loaded { texture, size })
    });
    ctx.data_mut(|d| {
        d.get_temp_mut_or_default::<Cache>(id)
            .insert(key, loaded.clone());
    });
    loaded
}

fn io_message(e: &std::io::Error) -> String {
    match e.kind() {
        std::io::ErrorKind::NotFound => "fichier introuvable".to_owned(),
        _ => e.to_string(),
    }
}

/// Intègre au document le fichier d'image `data` ; renvoie le nom de ses
/// données et sa taille naturelle.
pub fn embed(doc: &mut Document, data: Vec<u8>) -> Result<(String, [u32; 2]), String> {
    let (mime, size) = probe(&data)?;
    Ok((doc.add_blob(Blob::new(mime, data)), size))
}

/// Taille lisible : `12 ko`, `1,4 Mo`.
pub fn human_size(bytes: usize) -> String {
    if bytes < 1024 * 1024 {
        format!("{} ko", bytes.div_ceil(1024))
    } else {
        format!("{:.1} Mo", bytes as f64 / (1024.0 * 1024.0)).replace('.', ",")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_round_trips() {
        for len in 0..200 {
            let data: Vec<u8> = (0..len).map(|i| (i * 37 + 11) as u8).collect();
            let lines = encode_base64(&data);
            assert!(lines.iter().all(|l| l.len() <= LINE));
            assert_eq!(decode_base64(&lines.join("\n")).unwrap(), data);
        }
        assert_eq!(encode_base64(b"Man"), ["TWFu"]);
        assert_eq!(encode_base64(b"Ma"), ["TWE="]);
        assert_eq!(encode_base64(b"M"), ["TQ=="]);
        assert_eq!(decode_base64("TW E=\n"), Some(b"Ma".to_vec()));
        assert_eq!(decode_base64("T*"), None);
    }

    #[test]
    fn a_picture_is_read_and_resized() {
        let text = Picture::text(&Source::File("a.png".into()), Some([300, 200]));
        assert_eq!(text, "image.file a.png\nimage.size 300x200");
        let picture = Picture::read(&text);
        assert_eq!(picture.source, Some(Source::File("a.png".into())));
        assert_eq!(picture.size, Some([300, 200]));
        // Une autre clef reste.
        let text = format!("{text}\nimage.alt Un chat");
        let resized = with_key(&text, SIZE, Some("150x100"));
        assert_eq!(
            resized,
            "image.file a.png\nimage.size 150x100\nimage.alt Un chat"
        );
        let embedded = with_source(&resized, &Source::Embedded("img1".into()));
        assert_eq!(
            Picture::read(&embedded).source,
            Some(Source::Embedded("img1".into()))
        );
        assert!(!embedded.contains("file"));
        assert_eq!(
            Picture::read("image photo.jpg").source,
            Some(Source::File("photo.jpg".into()))
        );
        assert_eq!(read_size("0x10"), None);
        assert_eq!(read_size("12 × 7"), Some([12, 7]));
        assert_eq!(initial_size([1200, 300]), [600, 150]);
        assert_eq!(initial_size([20, 10]), [20, 10]);
        assert_eq!(scaled([200, 100], 1.5), [300, 150]);
        assert_eq!(scaled([20, 10], 0.1), [16, 16]);
    }

    #[test]
    fn a_pasted_image_is_compressed_and_read_back() {
        let image = ColorImage::new(
            [64, 32],
            vec![egui::Color32::from_rgb(200, 30, 30); 64 * 32],
        );
        let (mime, data) = compress(&image).unwrap();
        // Une couleur unie : quelques dizaines d'octets, pas 8 ko de pixels.
        assert!(data.len() < 400, "{} octets", data.len());
        assert_eq!(probe(&data).unwrap(), (mime, [64, 32]));
        let mut doc = Document::default();
        let (name, size) = embed(&mut doc, data.clone()).unwrap();
        assert_eq!((name.as_str(), size), ("img1", [64, 32]));
        // La même image n'est intégrée qu'une fois.
        assert_eq!(embed(&mut doc, data).unwrap().0, "img1");
        assert!(probe(b"pas une image").is_err());
    }

    #[test]
    fn link_paths_are_relative_to_the_document() {
        let base = Path::new("/srv/notes");
        assert_eq!(
            link_path(Path::new("/srv/notes/img/a.png"), Some(base)),
            "img/a.png"
        );
        assert_eq!(link_path(Path::new("/opt/a.png"), Some(base)), "/opt/a.png");
        assert_eq!(
            resolve("img/a.png", Some(base)),
            PathBuf::from("/srv/notes/img/a.png")
        );
        assert_eq!(
            resolve("file:///opt/a.png", Some(base)),
            PathBuf::from("/opt/a.png")
        );
        assert!(is_image_path(Path::new("a.JPG")));
        assert!(!is_image_path(Path::new("a.crac")));
    }
}
