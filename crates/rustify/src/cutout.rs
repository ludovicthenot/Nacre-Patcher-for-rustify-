//! Finds out whether a picture has a background and takes it away. Works on
//! plain colours, soft gradients and painted chequerboards; for a busy photo it
//! says so. Everything happens on this computer.
use image::RgbaImage;

/// A colour as the eye tells it apart (Oklab).
type Lab = [f32; 3];

fn lab(p: &[u8]) -> Lab {
    let line = |v: u8| (v as f32 / 255.).powf(2.2);
    let (r, g, b) = (line(p[0]), line(p[1]), line(p[2]));
    let l = (0.4122 * r + 0.5363 * g + 0.0515 * b).cbrt();
    let m = (0.2119 * r + 0.6807 * g + 0.1074 * b).cbrt();
    let s = (0.0883 * r + 0.2817 * g + 0.6300 * b).cbrt();
    [
        0.2105 * l + 0.7936 * m - 0.0041 * s,
        1.9780 * l - 2.4286 * m + 0.4506 * s,
        0.0259 * l + 0.7828 * m - 0.8087 * s,
    ]
}
fn far(a: Lab, b: Lab) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// Colours this close are one colour of the background.
const SAME: f32 = 0.055;
/// So many colours make up a plain background, a gradient included.
const COLORS: usize = 7;

fn edge(w: usize, h: usize) -> impl Iterator<Item = usize> {
    (0..w * h).filter(move |i| {
        let (x, y) = (i % w, i / w);
        x == 0 || y == 0 || x + 1 == w || y + 1 == h
    })
}

/// Whether the picture fills its frame, so that it would show as a box.
pub fn has_background(img: &RgbaImage) -> bool {
    let (w, h) = (img.width() as usize, img.height() as usize);
    let solid = edge(w, h).filter(|i| img.as_raw()[i * 4 + 3] > 200).count();
    solid * 2 > edge(w, h).count()
}

/// The picture without its background, or none if that would not come out well.
pub fn without_background(img: &RgbaImage) -> Option<RgbaImage> {
    let (w, h) = (img.width() as usize, img.height() as usize);
    if w < 8 || h < 8 {
        return None;
    }
    let raw = img.as_raw();
    let colors: Vec<Lab> = raw.chunks_exact(4).map(lab).collect();

    // What the frame of the picture is made of.
    let frame: Vec<usize> = edge(w, h).collect();
    let mut left = frame.clone();
    let mut palette: Vec<Lab> = Vec::new();
    while palette.len() < COLORS && left.len() * 25 > frame.len() {
        let near = |c: Lab| left.iter().filter(|&&i| far(colors[i], c) < SAME).count();
        let step = (left.len() / 60).max(1);
        let best = left.iter().step_by(step).map(|&i| colors[i]).max_by_key(|&c| near(c))?;
        palette.push(best);
        left.retain(|&i| far(colors[i], best) >= SAME);
    }
    if left.len() * 6 > frame.len() {
        return None;
    }
    let away = |i: usize| palette.iter().map(|&c| far(colors[i], c)).fold(f32::MAX, f32::min);

    // Flood in from the frame, over background only.
    let mut depth = vec![u8::MAX; w * h];
    let is_ground = |i: usize| raw[i * 4 + 3] < 40 || away(i) < SAME * 1.15;
    let mut open: Vec<usize> = frame.into_iter().filter(|&i| is_ground(i)).collect();
    for &i in &open {
        depth[i] = 0;
    }
    while let Some(i) = open.pop() {
        for n in around(i, w, h) {
            if depth[n] != 0 && is_ground(n) {
                depth[n] = 0;
                open.push(n);
            }
        }
    }
    let gone = depth.iter().filter(|&&d| d == 0).count() as f32 / (w * h) as f32;
    if !(0.04..=0.985).contains(&gone) {
        return None;
    }

    // How many steps each pixel is from the cut.
    const RIM: u8 = 2;
    const INNER: u8 = 5;
    let mut ring: Vec<usize> = (0..w * h).filter(|&i| depth[i] == 0).collect();
    for d in 1..=INNER {
        let mut next = Vec::new();
        for &i in &ring {
            for n in around(i, w, h) {
                if depth[n] == u8::MAX {
                    depth[n] = d;
                    next.push(n);
                }
            }
        }
        ring = next;
    }
    // A true outline stands out from the background. If most of it does not,
    // the flood has run into the subject.
    let outline: Vec<usize> = (0..w * h).filter(|&i| depth[i] == RIM + 1).collect();
    let clear = outline.iter().filter(|&&i| away(i) > SAME * 1.9).count();
    if outline.is_empty() || clear * 100 < outline.len() * 55 {
        return None;
    }

    let mut out = img.clone();
    for i in 0..w * h {
        let p = &mut out.as_mut()[i * 4..i * 4 + 4];
        match depth[i] {
            0 => p.copy_from_slice(&[0; 4]),
            d if d <= RIM => {
                // Along the cut both colours are mixed. Find the pure ones on
                // either side, then how much of the subject is in here.
                let (Some(inside), Some(ground)) = (
                    mean(raw, i, w, h, |n| depth[n] > RIM),
                    mean(raw, i, w, h, |n| depth[n] == 0),
                ) else {
                    continue;
                };
                let here: [f32; 3] = std::array::from_fn(|c| raw[i * 4 + c] as f32);
                let span: [f32; 3] = std::array::from_fn(|c| inside[c] - ground[c]);
                let size: f32 = span.iter().map(|v| v * v).sum();
                if size < 200. {
                    continue;
                }
                let along: f32 = (0..3).map(|c| (here[c] - ground[c]) * span[c]).sum::<f32>() / size;
                let share = along.clamp(0., 1.);
                for c in 0..3 {
                    // Take the background out of the mixed colour.
                    let pure = if share > 0.15 {
                        (here[c] - (1. - share) * ground[c]) / share
                    } else {
                        inside[c]
                    };
                    p[c] = pure.clamp(0., 255.) as u8;
                }
                p[3] = (p[3] as f32 * share) as u8;
            }
            _ => {}
        }
    }
    Some(out)
}

/// The middle of the picture as a disc.
pub fn round(img: &RgbaImage) -> RgbaImage {
    let side = img.width().min(img.height());
    let (x, y) = ((img.width() - side) / 2, (img.height() - side) / 2);
    let mut out = image::imageops::crop_imm(img, x, y, side, side).to_image();
    let half = side as f32 * 0.5;
    for (x, y, p) in out.enumerate_pixels_mut() {
        let d = (x as f32 + 0.5 - half).hypot(y as f32 + 0.5 - half);
        p[3] = (p[3] as f32 * (half - d + 0.5).clamp(0., 1.)) as u8;
    }
    out
}

fn around(i: usize, w: usize, h: usize) -> impl Iterator<Item = usize> {
    let (x, y) = (i % w, i / w);
    [
        (x > 0).then(|| i - 1),
        (x + 1 < w).then_some(i + 1),
        (y > 0).then(|| i - w),
        (y + 1 < h).then_some(i + w),
    ]
    .into_iter()
    .flatten()
}

/// Mean colour of the pixels nearby that `wanted` picks.
fn mean(raw: &[u8], i: usize, w: usize, h: usize, wanted: impl Fn(usize) -> bool) -> Option<[f32; 3]> {
    const REACH: usize = 4;
    let (x, y) = (i % w, i / w);
    let (mut sum, mut n) = ([0f32; 3], 0f32);
    for ny in y.saturating_sub(REACH)..(y + REACH + 1).min(h) {
        for nx in x.saturating_sub(REACH)..(x + REACH + 1).min(w) {
            let k = ny * w + nx;
            if wanted(k) {
                for c in 0..3 {
                    sum[c] += raw[k * 4 + c] as f32;
                }
                n += 1.;
            }
        }
    }
    (n > 0.).then(|| sum.map(|v| v / n))
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A red ball with a soft edge on a background made by `ground`.
    pub fn ball(ground: impl Fn(u32, u32) -> [f32; 3]) -> RgbaImage {
        RgbaImage::from_fn(200, 160, |x, y| {
            let d = (x as f32 - 100.).hypot(y as f32 - 80.);
            let a = (52. - d).clamp(0., 1.);
            let light = 1. - d / 160.;
            let ball = [225. * light, 45. * light, 60. * light];
            let g = ground(x, y);
            let mix = |c: usize| (ball[c] * a + g[c] * (1. - a)) as u8;
            image::Rgba([mix(0), mix(1), mix(2), 255])
        })
    }
    fn noise(x: u32, y: u32) -> f32 {
        let n = x.wrapping_mul(374761393).wrapping_add(y.wrapping_mul(668265263));
        ((n ^ (n >> 13)).wrapping_mul(1274126177) >> 24) as f32
    }
    pub fn busy(x: u32, y: u32) -> [f32; 3] {
        let v = |k: u32| noise(x / 7 + k * 91, y / 7 + k * 17);
        [v(1), v(2), v(3)]
    }

    #[test]
    fn plain_soft_and_chequered_backgrounds_go() {
        let white = ball(|x, y| [250. + noise(x, y) / 64.; 3]);
        let soft = ball(|x, y| [60. + x as f32 * 0.5, 120. + y as f32 * 0.4, 200.]);
        let chequered = ball(|x, y| [if (x / 8 + y / 8) % 2 == 0 { 255. } else { 204. }; 3]);
        for (name, img) in [("white", white), ("soft", soft), ("chequered", chequered)] {
            assert!(has_background(&img), "{name}");
            let out = without_background(&img).unwrap_or_else(|| panic!("{name} is cut out"));
            assert!(!has_background(&out), "{name}");
            assert_eq!(out.get_pixel(3, 3)[3], 0, "{name}");
            assert_eq!(out.get_pixel(100, 80), img.get_pixel(100, 80), "{name} keeps the ball");
            let seen: f32 = out.pixels().map(|p| p[3] as f32 / 255.).sum();
            let ball = std::f32::consts::PI * 51.5 * 51.5;
            assert!((seen / ball - 1.).abs() < 0.04, "{name}: {seen} of {ball}");
            // No light rim: whatever is left is red.
            let rim = out.pixels().filter(|p| p[3] > 60 && (p[1] as i32) > p[0] as i32 - 60).count();
            assert!(rim < 12, "{name}: {rim} pixels of the old background");
        }
    }

    #[test]
    fn a_busy_photo_is_not_cut_and_a_cut_picture_has_no_background() {
        let photo = ball(busy);
        assert!(has_background(&photo));
        assert!(without_background(&photo).is_none());
        let disc = round(&photo);
        assert_eq!((disc.width(), disc.height()), (160, 160));
        assert!(!has_background(&disc));
    }

    #[test]
    fn an_empty_wall_is_no_subject() {
        let wall = RgbaImage::from_pixel(80, 80, image::Rgba([240, 240, 240, 255]));
        assert!(without_background(&wall).is_none());
    }
}
