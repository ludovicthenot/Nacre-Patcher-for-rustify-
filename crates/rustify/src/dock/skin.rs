//! The picture a person puts behind the dock: reading and keeping it, and
//! laying it out in the pixels of the window.
use super::*;
use image::RgbaImage;

/// Longest side of the kept picture.
const SIDE: u32 = 2048;
const MAX_FILE: u64 = 48 * 1024 * 1024;
/// How far the picture can be brought closer.
pub const ZOOM: (f32, f32) = (1., 3.);
/// Brightness of the body where the picture lets it through.
const BEHIND: f32 = 0.12;

/// How the files of the pictures begin. Older versions had only one, without a number.
const FILE: &str = "nacre-dock";

/// Whether a file of this name is one of the kept pictures.
fn ours(name: &str) -> bool {
    let plain = name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.');
    plain && name.starts_with(FILE) && (name.ends_with(".png") || name.ends_with(".jpg"))
}
/// The kept picture `photo`, if it is there.
pub fn kept(photo: &str) -> Option<PathBuf> {
    let place = |name: &str| user_data::data_dir().join(name);
    if photo.is_empty() {
        return ["nacre-dock.jpg", "nacre-dock.png"].map(place).into_iter().find(|p| p.is_file());
    }
    Some(place(photo)).filter(|p| ours(photo) && p.is_file())
}
/// Removes the kept pictures that are on no dock and in no theme.
pub fn tidy(used: &HashSet<String>) {
    let Ok(files) = std::fs::read_dir(user_data::data_dir()) else { return };
    for file in files.flatten() {
        let name = file.file_name().to_string_lossy().into_owned();
        let old = matches!(name.as_str(), "nacre-dock.jpg" | "nacre-dock.png");
        if !ours(&name) || used.contains(if old { "" } else { &name }) {
            continue;
        }
        // One that just came may not have been put on yet.
        let age = file.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
        if age.is_some_and(|a| a > Duration::from_secs(120)) {
            let _ = std::fs::remove_file(file.path());
        }
    }
}

/// Reads a picture of any usual kind.
pub fn open(bytes: &[u8]) -> Option<RgbaImage> {
    use image::{DynamicImage, ImageDecoder};
    let reader = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?;
    if reader.format().is_none() {
        return cursor::drawing(bytes, SIDE);
    }
    let mut decoder = reader.into_decoder().ok()?;
    // Phones save photos lying on their side.
    let turn = decoder.orientation().ok();
    let mut picture = DynamicImage::from_decoder(decoder).ok()?;
    if let Some(turn) = turn {
        picture.apply_orientation(turn);
    }
    Some(cursor::fitted(picture.into_rgba8(), SIDE))
}

/// Keeps a copy, so the original may move or go. Returns the name of its file.
pub fn import(path: &std::path::Path) -> Option<String> {
    let keep = || {
        if std::fs::metadata(path).ok()?.len() > MAX_FILE {
            return None;
        }
        let picture = open(&std::fs::read(path).ok()?)?;
        let clear = picture.pixels().any(|p| p[3] < 255);
        let mut file = std::io::Cursor::new(Vec::new());
        if clear {
            picture.write_to(&mut file, image::ImageFormat::Png).ok()?;
        } else {
            let plain = image::DynamicImage::from(picture).into_rgb8();
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut file, 93).encode_image(&plain).ok()?;
        }
        std::fs::create_dir_all(user_data::data_dir()).ok()?;
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_millis();
        let name = format!("{FILE}-{now}.{}", if clear { "png" } else { "jpg" });
        let place = user_data::data_dir().join(&name);
        let fresh = place.with_extension("new");
        std::fs::write(&fresh, file.into_inner()).ok()?;
        std::fs::rename(&fresh, &place).ok()?;
        Some(name)
    };
    keep()
}

/// The picture in several sizes, each half as large as the one before, with
/// colors multiplied by their coverage.
pub struct Source(Vec<RgbaImage>);
impl Source {
    pub fn new(mut first: RgbaImage) -> Self {
        for p in first.pixels_mut() {
            let a = p[3] as u32;
            (0..3).for_each(|k| p[k] = ((p[k] as u32 * a + 127) / 255) as u8);
        }
        let mut all = vec![first];
        while let Some(last) = all.last().filter(|l| l.width() > 400 && l.height() > 120) {
            let (w, h) = (last.width() / 2, last.height() / 2);
            all.push(image::imageops::thumbnail(last, w, h));
        }
        Self(all)
    }
    pub fn load(photo: &str) -> Option<Self> {
        Some(Self::new(open(&std::fs::read(kept(photo)?).ok()?)?))
    }
}

/// How the picture lies on the dock.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Cut {
    pub ppp: f32,
    pub zoom: f32,
    pub pan: [f32; 2],
    /// 0 to 1 each.
    pub blur: f32,
    pub veil: f32,
    pub fade: f32,
    /// Whether the letters are dark. `None` leaves it to the picture.
    pub dark: Option<bool>,
}

/// The picture as wide as the window.
pub struct Layer {
    pub size: (usize, usize),
    pub rgba: Vec<u8>,
    /// The letters on it should be dark.
    pub dark: bool,
    /// Nothing shines through.
    pub solid: bool,
    /// How far it could be moved each way, in points.
    pub slack: Vec2,
}

/// The two neighbors of every pixel of a line in the source, and how much the
/// second one counts. Outside of the picture it is mirrored.
fn line(count: usize, first: f32, scale: f32, from: f32, side: usize) -> Vec<(usize, usize, f32)> {
    let n = side as f32;
    let inside = |i: f32| {
        let i = i.rem_euclid(2. * n);
        (if i < n { i } else { 2. * n - 1. - i }).clamp(0., n - 1.) as usize
    };
    (0..count)
        .map(|i| {
            let u = from + (i as f32 + 0.5 - first) / scale - 0.5;
            (inside(u.floor()), inside(u.floor() + 1.), u - u.floor())
        })
        .collect()
}

impl Layer {
    pub fn new(source: &Source, cut: &Cut) -> Self {
        let radius = (cut.ppp * cut.blur * cut.blur * 13.).round() as usize;
        let size = |ppp: f32| ((face::ROOM.x * ppp).round() as usize, (face::OPEN.y * ppp + 12. * ppp).round() as usize);
        // What is blurred anyway needs only a quarter of the pixels.
        let part = if radius >= 4 { 0.5 } else { 1. };
        let px = |v: f32| v * cut.ppp * part;
        let (w, h) = size(cut.ppp * part);
        let left = px((face::ROOM.x - face::OPEN.x) * 0.5);
        let body = vec2(px(face::OPEN.x), px(face::OPEN.y));
        let first = &source.0[0];
        let whole = vec2(first.width() as f32, first.height() as f32);
        let scale = (body.x / whole.x).max(body.y / whole.y) * cut.zoom.max(1.);
        let slack = whole * scale - body;
        // The smallest size that has enough detail.
        let level = source.0.iter().rev().find(|l| scale * whole.x / l.width() as f32 <= 1.01).unwrap_or(first);
        let own = vec2(level.width() as f32, level.height() as f32);
        let k = vec2(scale * whole.x / own.x, scale * whole.y / own.y);
        let xs = line(w, left, k.x, slack.x * cut.pan[0] / k.x, own.x as usize);
        let ys = line(h, 0., k.y, slack.y * cut.pan[1] / k.y, own.y as usize);
        let data = level.as_raw();
        let wide = own.x as usize * 4;
        let mut out: Vec<[f32; 4]> = Vec::with_capacity(w * h);
        for (a, b, v) in ys {
            let (a, b) = (&data[a * wide..][..wide], &data[b * wide..][..wide]);
            out.extend(xs.iter().map(|&(i, j, u)| {
                std::array::from_fn(|k| {
                    let at = |r: &[u8], i: usize| r[i * 4 + k] as f32;
                    let (above, below) = (at(a, i) * (1. - u) + at(a, j) * u, at(b, i) * (1. - u) + at(b, j) * u);
                    above * (1. - v) + below * v
                })
            }));
        }
        if radius > 0 {
            let radius = (radius as f32 * part) as usize;
            (0..3).for_each(|_| out = turned_blur(&turned_blur(&out, w, radius), h, radius));
        }
        // How bright it is where the letters are.
        let (mut sum, mut count, mut solid) = (0., 0f32, true);
        for y in (0..body.y as usize).step_by(3) {
            for x in (left as usize..(left + body.x) as usize).step_by(3) {
                let p = out[y * w + x];
                let light = 0.299 * p[0] + 0.587 * p[1] + 0.114 * p[2];
                let a = p[3] / 255. * cut.fade;
                sum += light / 255. * cut.fade + BEHIND * (1. - a);
                count += 1.;
                solid &= a > 0.995;
            }
        }
        let slack = slack / (cut.ppp * part);
        let (mut w, mut h) = (w, h);
        if part < 1. {
            let full = size(cut.ppp);
            (out, (w, h)) = (larger(&out, (w, h), full), full);
        }
        let dark = cut.dark.unwrap_or(sum / count.max(1.) > 0.56);
        let veil = if dark { 255. * cut.veil } else { 0. };
        let mut rgba = Vec::with_capacity(w * h * 4);
        for p in out {
            let a = p[3] / 255.;
            let color = |k: usize| if a > 0.002 { p[k] / a * (1. - cut.veil) + veil } else { 0. };
            rgba.extend([color(0), color(1), color(2), p[3] * cut.fade].map(|v| (v + 0.5) as u8));
        }
        Self { size: (w, h), rgba, dark, solid, slack }
    }
}

fn larger(from: &[[f32; 4]], (w, h): (usize, usize), (wide, high): (usize, usize)) -> Vec<[f32; 4]> {
    let xs = line(wide, 0., wide as f32 / w as f32, 0., w);
    let mut out = Vec::with_capacity(wide * high);
    for (a, b, v) in line(high, 0., high as f32 / h as f32, 0., h) {
        let (a, b) = (&from[a * w..][..w], &from[b * w..][..w]);
        out.extend(xs.iter().map(|&(i, j, u)| -> [f32; 4] {
            std::array::from_fn(|k| (a[i][k] * (1. - u) + a[j][k] * u) * (1. - v) + (b[i][k] * (1. - u) + b[j][k] * u) * v)
        }));
    }
    out
}

/// Blurs the rows of a picture and turns it on its side, so that a second call
/// does the columns and turns it back.
fn turned_blur(from: &[[f32; 4]], w: usize, r: usize) -> Vec<[f32; 4]> {
    let h = from.len() / w;
    let mut out = vec![[0.; 4]; from.len()];
    let part = 1. / (2 * r + 1) as f32;
    for y in 0..h {
        let row = &from[y * w..][..w];
        let at = |i: isize| row[i.clamp(0, w as isize - 1) as usize];
        let mut sum = [0f32; 4];
        for i in -(r as isize)..=r as isize {
            (0..4).for_each(|k| sum[k] += at(i)[k]);
        }
        for x in 0..w {
            out[x * h + y] = sum.map(|v| v * part);
            let (new, old) = (at((x + r + 1) as isize), at(x as isize - r as isize));
            (0..4).for_each(|k| sum[k] += new[k] - old[k]);
        }
    }
    out
}

/// Fonts a person added, next to the settings.
fn font_folder() -> PathBuf {
    user_data::data_dir().join("nacre-fonts")
}

/// Keeps a copy of a font file and returns its name.
pub fn import_font(path: &std::path::Path) -> Option<String> {
    if std::fs::metadata(path).ok()?.len() > MAX_FILE {
        return None;
    }
    let file = std::fs::read(path).ok()?;
    let name = rust_glass::text::TextEngine::name_of(&file)?;
    std::fs::create_dir_all(font_folder()).ok()?;
    std::fs::write(font_folder().join(path.file_name()?), file).ok()?;
    Some(name)
}

pub fn is_font(path: &std::path::Path) -> bool {
    let end = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    ["ttf", "otf", "ttc"].iter().any(|x| end.eq_ignore_ascii_case(x))
}

/// Gives a window the added fonts it does not have yet.
pub fn load_fonts(text: &mut rust_glass::text::TextEngine, have: &mut HashSet<PathBuf>) {
    let Ok(files) = std::fs::read_dir(font_folder()) else { return };
    for path in files.flatten().map(|f| f.path()).filter(|p| is_font(p)) {
        if !have.contains(&path) {
            if let Ok(file) = std::fs::read(&path) {
                text.add_font(file);
            }
            have.insert(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cut() -> Cut {
        Cut { ppp: 1., zoom: 1., pan: [0.5; 2], blur: 0., veil: 0., fade: 1., dark: None }
    }
    /// Its left half is `a` and its right half `b`.
    fn halves(a: [u8; 4], b: [u8; 4]) -> Source {
        Source::new(RgbaImage::from_fn(860, 600, |x, _| image::Rgba(if x < 430 { a } else { b })))
    }

    #[test]
    fn a_picture_fills_the_dock_and_moves_in_it() {
        let (red, blue) = ([255, 0, 0, 255], [0, 0, 255, 255]);
        let source = halves(red, blue);
        let l = Layer::new(&source, &cut());
        let at = |l: &Layer, x: f32| {
            let i = (40 * l.size.0 + x as usize) * 4;
            <[u8; 4]>::try_from(&l.rgba[i..i + 4]).unwrap()
        };
        let mid = face::ROOM.x * 0.5;
        assert_eq!((at(&l, mid - 20.), at(&l, mid + 20.)), (red, blue));
        // It is as wide as the open dock, so it only moves up and down.
        assert!(l.slack.x.abs() < 0.5 && (l.slack.y - 158.).abs() < 1. && l.solid);
        let l = Layer::new(&source, &Cut { zoom: 2., pan: [0., 0.5], ..cut() });
        assert_eq!((at(&l, mid + 180.), l.slack.x.round()), (red, face::OPEN.x));
    }

    #[test]
    fn letters_fit_the_picture() {
        let one = |c: [u8; 4], cut: Cut| Layer::new(&halves(c, c), &cut).dark;
        assert!(one([240, 215, 140, 255], cut()) && !one([30, 40, 90, 255], cut()));
        assert!(!one([240, 215, 140, 60], cut()), "little of the picture is seen");
        assert!(!one([240, 215, 140, 255], Cut { dark: Some(false), ..cut() }));
        let l = Layer::new(&halves([100, 100, 100, 255], [100; 4]), &Cut { veil: 0.5, blur: 1., ..cut() });
        assert!(l.rgba[0] == 50 && !l.solid);
    }
}
