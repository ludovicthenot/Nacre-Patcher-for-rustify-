//! A new photo for the profile, from a file to what Spotify gets.
use super::*;
use image::{codecs::jpeg::JpegEncoder, imageops::FilterType, DynamicImage, ImageDecoder, ImageReader};
use std::sync::atomic::{AtomicU64, Ordering};

/// Spotify refuses photos with a shorter side.
const LEAST: u32 = 300;
const MOST: u32 = 1200;

/// The photo a person picked, cut to the square that is shown.
#[derive(Clone)]
pub struct Portrait {
    pub jpeg: Arc<Vec<u8>>,
    /// Its name among the covers, until Spotify has one for it.
    key: String,
}
impl Portrait {
    pub fn art(&self) -> ImageSet {
        ImageSet { sources: vec![ImageSource { url: self.key.clone(), width: Some(600), height: Some(600) }] }
    }
}

/// What happens to the photo when the person saves.
#[derive(Clone, Default)]
pub enum Photo {
    #[default]
    Keep,
    New(Portrait),
    Remove,
}

/// The profile as it stands in the dialog. Nothing is sent before Save.
#[derive(Clone)]
pub struct Draft {
    pub uri: String,
    pub name: String,
    pub was: String,
    pub art: ImageSet,
    pub photo: Photo,
    pub note: Option<&'static str>,
    pub picking: bool,
    pub name_locked: bool,
    pub image_locked: bool,
}
impl Draft {
    pub fn shown(&self) -> ImageSet {
        match &self.photo {
            Photo::Keep => self.art.clone(),
            Photo::New(p) => p.art(),
            Photo::Remove => ImageSet::default(),
        }
    }
    /// The change to send, or none when everything stayed as it was.
    pub fn change(&self) -> Option<changes::Change> {
        let name = self.name.trim();
        let name = (!name.is_empty() && name != self.was).then(|| name.to_owned());
        let same = name.is_none() && matches!(self.photo, Photo::Keep);
        (!same).then(|| changes::Change::Profile(self.uri.clone(), name, self.photo.clone()))
    }
}

pub struct Import {
    portrait: Portrait,
    art: worker::Cover,
}

pub fn import(path: &std::path::Path) -> Result<Import, &'static str> {
    let unreadable = || tr("This image can't be read. Try a PNG, JPG or WebP.");
    let read = || -> Option<DynamicImage> {
        let mut decoder = ImageReader::open(path).ok()?.with_guessed_format().ok()?.into_decoder().ok()?;
        // Phones store most photos lying on their side.
        let turned = decoder.orientation().unwrap_or(image::metadata::Orientation::NoTransforms);
        let mut img = DynamicImage::from_decoder(decoder).ok()?;
        img.apply_orientation(turned);
        Some(img)
    };
    prepare(read().ok_or_else(unreadable)?).ok_or_else(unreadable)?
}

fn prepare(img: DynamicImage) -> Option<Result<Import, &'static str>> {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let (w, h) = (img.width(), img.height());
    let side = w.min(h);
    if side < LEAST {
        return Some(Err(tr("The photo needs at least 300 × 300 pixels.")));
    }
    let mut img = img.crop_imm((w - side) / 2, (h - side) / 2, side, side);
    if side > MOST {
        img = img.resize_exact(MOST, MOST, FilterType::CatmullRom);
    }
    // A JPEG has no transparency: what was clear turns to the dark of the app.
    let mut flat = img.to_rgba8();
    for px in flat.pixels_mut() {
        let a = px[3] as u32;
        for c in 0..3 {
            px[c] = ((px[c] as u32 * a + 0x18 * (255 - a)) / 255) as u8;
        }
        px[3] = 255;
    }
    let img = DynamicImage::ImageRgb8(DynamicImage::ImageRgba8(flat).into_rgb8());
    // Written anew, so nothing the camera noted, such as the place, goes along.
    let mut jpeg = Vec::new();
    JpegEncoder::new_with_quality(&mut jpeg, 92).encode_image(&img).ok()?;
    let key = format!("me:{}", NEXT.fetch_add(1, Ordering::Relaxed));
    Some(Ok(Import { portrait: Portrait { jpeg: Arc::new(jpeg), key }, art: worker::cover(img) }))
}

impl Desk {
    /// Opens the dialog, and right away the choice of a photo when `pick`.
    pub(crate) fn edit_me(&mut self, ctx: &mut Context, pick: bool) {
        let Some(Page::User(p)) = self.pages.get(&self.route).map(AsRef::as_ref) else { return };
        let draft = Draft {
            uri: p.uri.clone(),
            name: p.display_name.clone(),
            was: p.display_name.clone(),
            art: p.image.clone(),
            photo: Photo::Keep,
            note: None,
            picking: false,
            name_locked: p.name_locked,
            image_locked: p.image_locked,
        };
        let pick = pick && !draft.image_locked;
        self.popup(ctx, menus::Menu::Me(Box::new(draft)));
        self.v.menu_focus = !pick;
        if pick {
            self.pick_portrait(None);
        }
    }

    /// Reads the photo at `path`, or asks for one.
    pub(crate) fn pick_portrait(&mut self, path: Option<PathBuf>) {
        if let Some(menus::Menu::Me(draft)) = &mut self.v.menu {
            if !draft.picking && !draft.image_locked {
                draft.picking = true;
                self.jobs.pick_portrait(path);
            }
        }
    }

    pub(crate) fn take_portrait(&mut self, ctx: &mut Context, picked: Option<Result<Import, &'static str>>) {
        let Some(menus::Menu::Me(draft)) = &mut self.v.menu else { return };
        draft.picking = false;
        match picked {
            Some(Ok(import)) => {
                draft.note = None;
                self.art.insert(ctx, import.portrait.key.clone(), Some(import.art));
                draft.photo = Photo::New(import.portrait);
            }
            Some(Err(note)) => draft.note = Some(note),
            None => (),
        }
        ctx.request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_photo_becomes_a_square_without_clear_parts() {
        let mut img = image::RgbaImage::from_pixel(2000, 1300, image::Rgba([0, 0, 0, 0]));
        for x in 900..1100 {
            for y in 550..750 {
                img.put_pixel(x, y, image::Rgba([250, 40, 40, 255]));
            }
        }
        let Some(Ok(import)) = prepare(img.into()) else { panic!("a usable photo") };
        let sent = image::load_from_memory(&import.portrait.jpeg).unwrap().to_rgb8();
        assert_eq!(sent.dimensions(), (MOST, MOST));
        assert!(import.portrait.jpeg.len() < 10_000_000);
        let (middle, corner) = (sent.get_pixel(600, 600), sent.get_pixel(5, 5));
        assert!(middle[0] > 230 && middle[1] < 60, "{middle:?}");
        assert!(corner.0.iter().all(|c| c.abs_diff(0x18) < 6), "{corner:?}");
        assert!(prepare(DynamicImage::new_rgb8(900, 299)).unwrap().is_err());
    }

    #[test]
    fn only_what_changed_is_sent() {
        let mut draft = Draft {
            uri: "spotify:user:me".into(),
            name: " Zoé ".into(),
            was: "Zoé".into(),
            art: ImageSet::default(),
            photo: Photo::Keep,
            note: None,
            picking: false,
            name_locked: false,
            image_locked: false,
        };
        assert!(draft.change().is_none());
        draft.photo = Photo::Remove;
        assert!(matches!(draft.change(), Some(changes::Change::Profile(_, None, Photo::Remove))));
        draft.name = "Ana".into();
        assert!(matches!(draft.change(), Some(changes::Change::Profile(_, Some(n), _)) if n == "Ana"));
        draft.name = "  ".into();
        assert!(matches!(draft.change(), Some(changes::Change::Profile(_, None, _))));
    }
}
