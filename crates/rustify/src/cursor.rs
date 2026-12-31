//! The picture a person puts on the progress bar as its cursor: reading it
//! from any usual file, keeping a small copy and picking it on the page of
//! Nacre Patcher.
use super::*;

/// Longest side of the kept copy in pixels. The largest cursor on a dense
/// screen needs a little over half of it.
const SIDE: u32 = 128;
/// Longest side while the background is looked at.
const WORK: u32 = 512;
const MAX_FILE: u64 = 24 * 1024 * 1024;

#[derive(Clone)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// The kept picture on the GPU. It is loaded when it is first drawn.
#[derive(Default)]
pub struct Shown {
    looked: bool,
    pub image: Option<(ImageId, f32)>,
    /// Counts the pictures that were shown.
    pub count: u32,
    offer: Option<Offer>,
}
impl Shown {
    /// The window lost its pictures, see [`Desk::sleep`].
    pub fn lose(&mut self) {
        (self.image, self.looked) = (None, false)
    }
    pub fn find(&mut self, ctx: &mut Context) {
        for (p, id) in self.offer.iter_mut().flat_map(|o| &mut o.versions) {
            *id = ctx.add_image(p.width, p.height, p.rgba.clone())
        }
    }
}

/// A picture that was read, and a second version if it has a background.
pub struct Import {
    pub plain: Picture,
    pub other: Option<(Picture, Cut)>,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cut {
    /// The background is gone.
    Free,
    /// It was too busy to take away, so this is the middle as a disc.
    Round,
}
/// Both versions on the page, for the person to choose from.
struct Offer {
    versions: [(Picture, ImageId); 2],
    cut: Cut,
    chosen: usize,
}

pub fn is_picture(path: &std::path::Path) -> bool {
    let end = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    ["png", "jpg", "jpeg", "webp", "svg"].iter().any(|x| end.eq_ignore_ascii_case(x))
}

/// The kept picture, for a window that draws without the GPU.
pub fn saved() -> Option<Picture> {
    std::fs::read(kept()).ok().and_then(|b| small(open(&b)?))
}

fn kept() -> PathBuf {
    user_data::data_dir().join("nacre-cursor.png")
}

/// Reads a picture file and looks for a background in it.
pub fn import(path: &std::path::Path) -> Option<Import> {
    if std::fs::metadata(path).ok()?.len() > MAX_FILE {
        return None;
    }
    let whole = open(&std::fs::read(path).ok()?)?;
    let other = cutout::has_background(&whole).then(|| match cutout::without_background(&whole) {
        Some(cut) => (cut, Cut::Free),
        None => (cutout::round(&whole), Cut::Round),
    });
    Some(Import {
        other: other.and_then(|(img, cut)| Some((small(img)?, cut))),
        plain: small(whole)?,
    })
}

/// Keeps the small copy, so the original may move or go.
fn keep(picture: &Picture) {
    let copy = image::RgbaImage::from_raw(picture.width, picture.height, picture.rgba.clone());
    let _ = std::fs::create_dir_all(user_data::data_dir());
    if let Some(copy) = copy {
        let _ = copy.save(kept());
    }
}

fn open(bytes: &[u8]) -> Option<image::RgbaImage> {
    Some( match image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format() {
        Ok(reader) if reader.format().is_some() => {
            let whole = reader.decode().ok()?;
            fitted(whole.to_rgba8(), WORK)
        }
        _ => drawing(bytes, WORK)?,
    })
}

fn small(img: image::RgbaImage) -> Option<Picture> {
    let small = trimmed(fitted(trimmed(img)?, SIDE))?;
    let (width, height) = small.dimensions();
    let mut rgba = small.into_raw();
    bleed(&mut rgba, width as usize, height as usize);
    Some(Picture { width, height, rgba })
}

pub fn fitted(mut img: image::RgbaImage, side: u32) -> image::RgbaImage {
    let (w, h) = img.dimensions();
    if w.max(h) <= side {
        return img;
    }
    // Clear pixels get mixed in here, so they need a fitting colour as well.
    bleed(&mut img, w as usize, h as usize);
    let part = |v: u32| (v * side / w.max(h)).max(1);
    image::imageops::resize(&img, part(w), part(h), image::imageops::FilterType::Lanczos3)
}

/// Reads a drawing whose longest side becomes `size` pixels.
pub fn drawing(bytes: &[u8], size: u32) -> Option<image::RgbaImage> {
    use resvg::{tiny_skia, usvg};
    let mut links = usvg::Resolvers::default();
    // A drawing from the web must not open other files or network paths.
    links.image_href.resolve_string = Box::new(|_, _, _| None);
    let tree = usvg::Tree::from_data(bytes, &usvg::Options::default(), &links).ok()?;
    let (w, h) = (tree.size().width(), tree.size().height());
    let scale = size as f32 / w.max(h);
    let side = |v: f32| ((v * scale).round() as u32).clamp(1, size);
    let mut map = tiny_skia::Pixmap::new(side(w), side(h))?;
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut map.as_mut());
    let mut out = Vec::with_capacity(map.pixels().len() * 4);
    for p in map.pixels() {
        let c = p.demultiply();
        out.extend([c.red(), c.green(), c.blue(), c.alpha()]);
    }
    image::RgbaImage::from_raw(map.width(), map.height(), out)
}

/// Cuts off the empty edge, so the cursor stands on what one sees.
fn trimmed(full: image::RgbaImage) -> Option<image::RgbaImage> {
    let seen = full.enumerate_pixels().filter(|p| p.2[3] > 12);
    let b = seen.fold(None, |b: Option<[u32; 4]>, (x, y, _)| {
        let b = b.unwrap_or([x, y, x, y]);
        Some([b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)])
    })?;
    Some(image::imageops::crop_imm(&full, b[0], b[1], b[2] - b[0] + 1, b[3] - b[1] + 1).to_image())
}

/// Gives clear pixels the colour of their neighbours. Drawn small, the edge
/// would mix with black otherwise.
pub fn bleed(rgba: &mut [u8], w: usize, h: usize) {
    let mut known: Vec<bool> = rgba.chunks_exact(4).map(|p| p[3] > 0).collect();
    if known.iter().all(|k| *k) {
        return;
    }
    for _ in 0..12 {
        let before = known.clone();
        for i in 0..w * h {
            if before[i] {
                continue;
            }
            let (x, y) = (i % w, i / w);
            let near = [
                (x > 0).then(|| i - 1),
                (x + 1 < w).then_some(i + 1),
                (y > 0).then(|| i.wrapping_sub(w)),
                (y + 1 < h).then_some(i + w),
            ];
            let near: Vec<usize> = near.into_iter().flatten().filter(|&n| before[n]).collect();
            if near.is_empty() {
                continue;
            }
            for c in 0..3 {
                let sum: usize = near.iter().map(|&n| rgba[n * 4 + c] as usize).sum();
                rgba[i * 4 + c] = (sum / near.len()) as u8;
            }
            known[i] = true;
        }
    }
}

impl Desk {
    /// The picture for the progress bar, if one was picked.
    pub fn cursor_picture(&mut self, ctx: &mut Context) -> Option<(ImageId, f32)> {
        if !std::mem::replace(&mut self.v.cursor.looked, true) {
            if let Some(picture) = saved() {
                self.show_cursor(ctx, picture);
            }
        }
        self.v.cursor.image
    }

    pub fn show_cursor(&mut self, ctx: &mut Context, picture: Picture) {
        let Picture { width, height, rgba } = picture;
        let new = (ctx.add_image(width, height, rgba), width as f32 / height as f32);
        if let Some((old, _)) = self.v.cursor.image.replace(new) {
            ctx.remove_image(old);
        }
        self.v.cursor.looked = true;
        self.v.cursor.count += 1;
        ctx.request_repaint();
    }

    /// Shows a new picture. If it had a background, the version without one is
    /// used at once and the page offers both.
    pub fn take_import(&mut self, ctx: &mut Context, import: Import) {
        self.drop_offer(ctx);
        let Import { plain, other } = import;
        let mut upload = |p: &Picture| ctx.add_image(p.width, p.height, p.rgba.clone());
        let best = match other {
            Some((other, cut)) => {
                let versions = [(plain.clone(), upload(&plain)), (other.clone(), upload(&other))];
                self.v.cursor.offer = Some(Offer { versions, cut, chosen: 1 });
                other
            }
            None => plain,
        };
        keep(&best);
        self.show_cursor(ctx, best);
    }

    fn drop_offer(&mut self, ctx: &mut Context) {
        for (_, id) in self.v.cursor.offer.take().into_iter().flat_map(|o| o.versions) {
            ctx.remove_image(id);
        }
    }

    /// Both versions of a picture that came with a background.
    fn offer(&mut self, ui: &mut Ui) {
        let Some(offer) = &mut self.v.cursor.offer else { return };
        const TILE: Vec2 = Vec2 { x: 108., y: 112. };
        let a = row(ui, 134.);
        ui.painter().fill(a, look::ROW, Color::white(0.044));
        let left = a.width() - 2. * (TILE.x + 10.) - 2.;
        let (about, names) = match offer.cut {
            Cut::Free => (tr("Choose the version you like."), [tr("Original"), tr("Cut out")]),
            Cut::Round => (tr("It is too busy to cut out. Try it round."), [tr("Original"), tr("Round")]),
        };
        let w = (left - 25.).max(1.);
        text(ui, sub(a, 15., 41., w, 25.), tr("This image has a background"), 15., Weight::Medium, text_color());
        text(ui, sub(a, 15., 67., w, 22.), about, 13., Weight::Regular, muted_color());
        let first = rect(a.left() + left, a.top() + 11., TILE.x, TILE.y);
        let mut chosen = offer.chosen;
        for (i, name) in names.into_iter().enumerate() {
            let b = first.translate(vec2(i as f32 * (TILE.x + 10.), 0.));
            let r = hit(ui, ("cursor-version", i), b, name).0;
            let view = sub(b, 0., 0., b.width(), 86.);
            let warm = ui
                .ctx
                .animate_bool(ui.make_id(("version-warm", i)), r.hovered || i == offer.chosen, Tuning::new(0.22, 1.))
                .clamp(0., 1.);
            let mut p = ui.painter();
            // Squares behind it show what is clear.
            let mask = p.add_mask(view, look::ROW, false, Default::default());
            p.with_mask(mask, |p| {
                p.fill(view, 0., Color::gray(0.15));
                const SQUARE: f32 = 9.;
                for n in 0..12 * 10 {
                    let (x, y) = (n % 12, n / 12);
                    if (x + y) % 2 == 0 {
                        let at = view.min + vec2(x as f32, y as f32) * SQUARE;
                        p.fill(rect(at.x, at.y, SQUARE, SQUARE), 0., Color::gray(0.21));
                    }
                }
            });
            let (picture, id) = &offer.versions[i];
            let long = picture.width.max(picture.height) as f32;
            let size = vec2(picture.width as f32, picture.height as f32) * ((62. + 4. * warm) / long);
            p.image_rolled(Rect::from_center_size(view.center(), size), *id, Color::WHITE, 0.);
            drop(p);
            let color = MUTED.lerp(WHITE, warm);
            center(ui, sub(b, 0., 88., b.width(), 24.), name, 13., Weight::Medium, color);
            if r.clicked() {
                chosen = i;
            }
        }
        let ring = look::sliding(ui, "version-ring", chosen as f32, TILE.x + 10., first.left(), TILE.x);
        let ring = rect(ring.0, first.top(), ring.1 - ring.0, 86.);
        ui.painter().stroke(ring, look::ROW, 1.6, accent_color());
        if chosen != offer.chosen {
            offer.chosen = chosen;
            let picture = offer.versions[chosen].0.clone();
            keep(&picture);
            self.show_cursor(ui.ctx, picture);
        }
    }

    /// The rows about the cursor on the page of Nacre Patcher.
    pub fn cursor_settings(&mut self, ui: &mut Ui) {
        let mut bar = self.extra.bar;
        let names = [tr("Wave"), tr("Pearl"), tr("Image")];
        bar.cursor = bar.cursor.min(names.len() - 1);
        let b = nacre::line(ui, tr("Cursor"));
        ui.in_rect("bar-cursor", b, |ui| ui.add(segments(&mut bar.cursor, &names).width(b.width())));
        let picture = self.cursor_picture(ui.ctx);
        let picked = bar.cursor == meter::PICTURE;
        let mut ask = picked && self.extra.bar.cursor != meter::PICTURE && picture.is_none();
        if picked {
            let a = row(ui, 70.);
            let mut p = ui.painter();
            p.fill(a, look::ROW, Color::white(0.044));
            let frame = sub(a, 12., 11., 48., 48.);
            p.fill(frame, look::ROW, Color::white(0.07));
            match picture {
                Some((id, aspect)) => {
                    let size = vec2(aspect.min(1.), (1. / aspect).min(1.)) * 34.;
                    p.image_rolled(Rect::from_center_size(frame.center(), size), id, Color::WHITE, 0.);
                }
                None => p.icon(frame.center(), 20., Icon::Plus, MUTED),
            }
            drop(p);
            let label = tr("Choose image");
            let wide = ui.ctx.measure(label, 14., Weight::Semibold).x + 34.;
            let w = (a.width() - 72. - wide - 26.).max(1.);
            let kinds = tr("PNG, JPG, WebP or SVG");
            text(ui, sub(a, 74., 11., w, 25.), kinds, 15., Weight::Medium, text_color());
            let about = tr("You can also drop the file on this page.");
            text(ui, sub(a, 74., 36., w, 22.), about, 13., Weight::Regular, muted_color());
            let button = sub(a, a.width() - wide - 12., 17., wide, 36.);
            ask |= pill(ui, "cursor-file", button, label, None, false);
            self.offer(ui);
        }
        let b = nacre::line(ui, tr("Cursor size"));
        ui.in_rect("bar-cursor-size", b, |ui| {
            let names = [tr("Small"), tr("Normal"), tr("Large")];
            bar.size = bar.size.min(names.len() - 1);
            ui.add(segments(&mut bar.size, &names).width(b.width()))
        });
        self.extra.bar = bar;
        if ask {
            self.jobs.pick_cursor();
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub const STAR: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48"><path fill="#ffd24a" d="M24 6l5.5 11.6 12.5 1.7-9.2 8.8 2.3 12.7L24 34.6 12.9 40.8l2.3-12.7L6 19.3l12.5-1.7z"/></svg>"##;

    #[test]
    fn a_drawing_becomes_a_picture_without_its_empty_edge() {
        let p = open(STAR.as_bytes()).and_then(small).expect("the drawing is read");
        assert!(p.width <= SIDE && p.height <= SIDE && p.width > 80);
        assert!(p.width > p.height, "only the star is left: {}x{}", p.width, p.height);
        // Clear pixels next to the star are yellow, not black.
        assert!(p.rgba.chunks_exact(4).filter(|p| p[3] == 0).any(|p| p[0] > 200));
    }

    #[test]
    fn a_photo_is_made_small_and_rubbish_is_refused() {
        let photo = image::RgbaImage::from_pixel(900, 300, image::Rgba([200, 30, 60, 255]));
        let mut file = std::io::Cursor::new(Vec::new());
        photo.write_to(&mut file, image::ImageFormat::Png).unwrap();
        let p = open(file.get_ref()).and_then(small).expect("the photo is read");
        assert_eq!((p.width, p.height), (128, 42));
        assert!(open(b"not a picture").is_none());
        let clear = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 9 9"/>"#;
        assert!(open(clear.as_bytes()).and_then(small).is_none(), "nothing to see is no cursor");
    }
}
