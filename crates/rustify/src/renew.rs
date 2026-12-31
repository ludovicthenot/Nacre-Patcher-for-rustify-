//! New versions of Nacre Patcher. The app looks at the releases of its own
//! repository, says in a small bubble that there is a new one, and puts it in
//! place after one click: download, check, swap, start again.
//!
//! What it downloads is the launcher everybody else downloads too. The patched
//! app is taken out of it, so the launcher itself never has to run.
use super::*;
use look::smooth;
use meter::{MINT, PEARL, SKY};
use setup::patch;
use std::{
    fs::{self, File},
    io::{self, BufReader, Read, Seek, SeekFrom, Write},
    path::Path,
    sync::atomic::Ordering,
};
use updater::{version_newer, DownloadProgress, UpdateRelease};

const RELEASES: &str = "https://api.github.com/repos/ludovicthenot/Nacre-Patcher-for-rustify-/releases/latest";
/// Every download has to come from here.
const FILES: &str = "https://github.com/ludovicthenot/Nacre-Patcher-for-rustify-/releases/download/";
const ASSET: &str = "Nacre-Patcher.zip";
const MOST: u64 = 400 * 1024 * 1024;
/// The app stays open for days, so it looks again from time to time. GitHub answers sixty times an hour
/// for everybody behind one connection, and one look is a few kilobytes.
const AGAIN: f64 = 15. * 60.;

#[derive(serde::Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
    size: u64,
    /// GitHub writes down the SHA-256 of every file it was given.
    #[serde(default)]
    digest: Option<String>,
}
#[derive(serde::Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    assets: Vec<Asset>,
}

/// The release when it is newer than `current` and can be trusted.
fn offered(release: Release, current: &str) -> Result<Option<UpdateRelease>, String> {
    if !version_newer(&release.tag_name, current) {
        return Ok(None);
    }
    let asset = release.assets.into_iter().find(|a| a.name == ASSET).ok_or("the release has no launcher")?;
    let sha256 = asset
        .digest
        .as_deref()
        .and_then(|d| d.strip_prefix("sha256:"))
        .filter(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or("the release has no checksum")?
        .to_ascii_lowercase();
    if !asset.browser_download_url.starts_with(FILES) || asset.size == 0 || asset.size > MOST {
        return Err("the release has an odd file".into());
    }
    Ok(Some(UpdateRelease {
        version: release.tag_name.trim().trim_start_matches(['v', 'V']).into(),
        asset: asset.name,
        url: asset.browser_download_url,
        size: asset.size,
        sha256,
    }))
}

fn look(current: &str) -> Result<Option<UpdateRelease>, String> {
    let release = updater::http_client(18)?
        .get(RELEASES)
        .header("Accept", "application/vnd.github+json")
        .send()
        .and_then(|r| r.error_for_status())
        .and_then(|r| r.json())
        .map_err(|e| e.to_string())?;
    offered(release, current)
}

/// The version of the newest release when it is newer than this one.
pub fn newest() -> Result<Option<String>, String> {
    Ok(look(nacre::VERSION)?.map(|r| r.version))
}

/// One file inside an archive: its name, how it is packed, its length packed and plain, and where it begins.
pub struct Entry {
    pub name: String,
    method: usize,
    packed: u64,
    pub size: u64,
    at: u64,
}
fn odd() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "not an archive that can be read")
}
fn short(b: &[u8], i: usize) -> usize {
    u16::from_le_bytes([b[i], b[i + 1]]) as usize
}
fn word(b: &[u8], i: usize) -> u64 {
    u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]) as u64
}
/// The list of contents, which is found from the end, behind a possible comment.
pub fn entries(file: &mut BufReader<File>) -> io::Result<Vec<Entry>> {
    let long = file.get_ref().metadata()?.len();
    let tail = long.min(22 + 0xffff);
    file.seek(SeekFrom::Start(long - tail))?;
    let mut end = Vec::new();
    file.read_to_end(&mut end)?;
    let at = (0..end.len().saturating_sub(21)).rev().find(|&i| end[i..].starts_with(b"PK\x05\x06")).ok_or_else(odd)?;
    let (size, start) = (word(&end, at + 12), word(&end, at + 16));
    if start + size > long {
        return Err(odd());
    }
    file.seek(SeekFrom::Start(start))?;
    let mut list = vec![0; size as usize];
    file.read_exact(&mut list)?;
    let mut all = Vec::new();
    let mut rest = &list[..];
    while rest.len() >= 46 && rest.starts_with(b"PK\x01\x02") {
        let next = 46 + short(rest, 28) + short(rest, 30) + short(rest, 32);
        let name = rest.get(46..46 + short(rest, 28)).ok_or_else(odd)?;
        let name = String::from_utf8_lossy(name).into_owned();
        all.push(Entry { name, method: short(rest, 10), packed: word(rest, 20), size: word(rest, 24), at: word(rest, 42) });
        rest = rest.get(next..).ok_or_else(odd)?;
    }
    Ok(all)
}
/// What is in one of them. It never gives more than one byte over the length it is said to have.
pub fn plain<'a>(file: &'a mut BufReader<File>, e: &Entry) -> io::Result<Box<dyn Read + 'a>> {
    file.seek(SeekFrom::Start(e.at))?;
    let mut head = [0; 30];
    file.read_exact(&mut head)?;
    if !head.starts_with(b"PK\x03\x04") {
        return Err(odd());
    }
    file.seek_relative((short(&head, 26) + short(&head, 28)) as i64)?;
    let packed = file.take(e.packed);
    Ok(match e.method {
        0 => Box::new(packed.take(e.size + 1)),
        8 => Box::new(flate2::read::DeflateDecoder::new(packed).take(e.size + 1)),
        _ => return Err(odd()),
    })
}

/// Copies the only program inside the archive to `out`.
fn unzip(archive: &Path, out: impl Write) -> io::Result<()> {
    let mut file = BufReader::new(File::open(archive)?);
    let mut programs = entries(&mut file)?.into_iter().filter(|e| e.name.to_ascii_lowercase().ends_with(".exe"));
    let (Some(e), None) = (programs.next(), programs.next()) else { return Err(odd()) };
    if e.size == 0 || e.size > MOST {
        return Err(odd());
    }
    let mut out = io::BufWriter::new(out);
    if io::copy(&mut plain(&mut file, &e)?, &mut out)? != e.size {
        return Err(odd());
    }
    out.flush()
}

/// A file that goes away unless it is still needed.
struct Scrap(PathBuf);
impl Drop for Scrap {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

/// The new app, ready next to the one it takes the place of.
pub struct Staged(Scrap);

/// What went wrong, in words for the bubble.
fn denied(e: &io::Error) -> String {
    if e.kind() == io::ErrorKind::PermissionDenied {
        tr("Windows does not allow changes in the folder of Rustify. Close Rustify and try again.").into()
    } else {
        e.to_string()
    }
}

/// Takes the app out of the downloaded archive and puts it next to `target`.
/// It has to be whole and exactly the version that was offered.
fn stage(archive: &Path, version: &str, target: &Path, work: &Path) -> Result<Staged, String> {
    let id = uuid::Uuid::new_v4();
    let launcher = Scrap(work.join(format!("nacre-{id}.launcher")));
    let damaged = || tr("Update checksum mismatch").to_string();
    let mut file = File::create_new(&launcher.0).map_err(|e| denied(&e))?;
    unzip(archive, &mut file).map_err(|_| damaged())?;
    drop(file);
    let name = target.file_name().unwrap_or("Rustify.exe".as_ref()).to_string_lossy();
    let new = Scrap(target.with_file_name(format!("{name}.{id}.update")));
    let mut out = File::create_new(&new.0).map_err(|e| denied(&e))?;
    patch::unpack(&launcher.0, &mut out).map_err(|_| damaged())?;
    out.sync_all().map_err(|e| denied(&e))?;
    drop(out);
    // A release with the wrong app inside would be offered again and again.
    let sound = patch::describe(&new.0).is_some_and(|f| f.nacre.as_deref() == Some(version));
    sound.then_some(Staged(new)).ok_or_else(damaged)
}

fn fetch(release: &UpdateRelease, target: &Path, work: &Path, progress: &DownloadProgress) -> Result<Staged, String> {
    let dir = target.parent().ok_or("no folder")?;
    setup::check_space(dir, release.size * 4)?;
    let archive = Scrap(work.join(format!("nacre-{}.zip", uuid::Uuid::new_v4())));
    updater::download_to_part(release, &archive.0, progress).map_err(|e| {
        eprintln!("Nacre update: {e}");
        tr("Check your connection and try again.").to_string()
    })?;
    stage(&archive.0, &release.version, target, work)
}

type Answer<T> = mpsc::Receiver<Result<T, String>>;

#[derive(Default)]
pub struct Renew {
    check: Option<Answer<Option<UpdateRelease>>>,
    /// Somebody asked, so the answer is said aloud.
    asked: bool,
    /// The last look did not get through.
    lost: bool,
    checked: Option<f64>,
    /// The window is told when the answer is there, so it does not have to look for it.
    wakes: bool,
    offer: Option<UpdateRelease>,
    load: Option<(Arc<DownloadProgress>, Answer<Staged>)>,
    failed: Option<String>,
    /// The answer is shown again, although its notice was closed before.
    recall: bool,
    /// The bubble keeps its words while it leaves.
    words: (String, String),
}

impl Drop for Renew {
    fn drop(&mut self) {
        self.cancel();
    }
}

impl Renew {
    pub fn check(&mut self, asked: bool, waker: Option<rust_glass::context::Waker>) {
        self.asked |= asked;
        if self.check.is_some() || self.load.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.check = Some(rx);
        self.wakes = waker.is_some();
        std::thread::spawn(move || {
            if !asked {
                // The start of the app has more important things to load.
                std::thread::sleep(Duration::from_secs(4));
            }
            let _ = tx.send(look(nacre::VERSION));
            if let Some(w) = waker {
                w.wake()
            }
        });
    }

    pub fn checking(&self) -> bool {
        self.check.is_some()
    }

    fn cancel(&mut self) {
        if let Some((progress, _)) = self.load.take() {
            progress.stop();
        }
    }

    fn start(&mut self) {
        let Some(release) = self.offer.clone().filter(|_| self.load.is_none()) else { return };
        self.failed = None;
        self.recall = true;
        let progress = Arc::new(DownloadProgress::default());
        let (tx, rx) = mpsc::channel();
        self.load = Some((progress.clone(), rx));
        std::thread::spawn(move || {
            let go = || {
                let target = std::env::current_exe().map_err(|e| e.to_string())?;
                let work = user_data::data_dir().join("updates");
                fs::create_dir_all(&work).map_err(|e| denied(&e))?;
                fetch(&release, &target, &work, &progress)
            };
            let _ = tx.send(go());
        });
    }

    /// 0 to 1 while it downloads.
    fn share(&self) -> Option<f32> {
        let (progress, _) = self.load.as_ref()?;
        let size = self.offer.as_ref()?.size.max(1);
        Some((progress.bytes.load(Ordering::Relaxed) as f32 / size as f32).clamp(0., 1.))
    }

    /// One line about how things are, and one below it.
    fn say(&self) -> (String, String) {
        let Some(offer) = &self.offer else {
            let line = if self.checking() {
                tr("Checking for updates…").into()
            } else if self.lost {
                tr("Couldn’t check for updates").into()
            } else if self.checked.is_none() {
                format!("{} {}", nacre::NAME, nacre::VERSION)
            } else {
                tr("Nacre Patcher is up to date").into()
            };
            return (line, tr("New versions show up here and at the top of the window.").into());
        };
        if let Some(share) = self.share() {
            let line = if share < 1. {
                tf("Downloading {pct} %", &[("pct", &format!("{:.0}", share * 100.))])
            } else {
                tr("Moving in…").into()
            };
            (line, tr("Rustify starts again by itself.").into())
        } else if let Some(why) = &self.failed {
            (tr("Couldn’t install the update").into(), why.clone())
        } else {
            (
                tf("Nacre Patcher {version} is here", &[("version", &offer.version)]),
                tr("One click, then Rustify starts again by itself.").into(),
            )
        }
    }

    /// Reads what the threads have to say. Returns the new app once it is
    /// ready to take over.
    fn poll(&mut self, ctx: &mut Context) -> Option<Staged> {
        fn news<T>(rx: &Answer<T>) -> Option<Result<T, String>> {
            match rx.try_recv() {
                Ok(answer) => Some(answer),
                Err(mpsc::TryRecvError::Empty) => None,
                Err(mpsc::TryRecvError::Disconnected) => Some(Err(String::new())),
            }
        }
        if let Some(rx) = &self.check {
            match news(rx) {
                None if self.wakes => (),
                None => ctx.request_repaint_after(Duration::from_millis(500)),
                Some(answer) => {
                    self.check = None;
                    self.checked = Some(ctx.time);
                    self.lost = answer.is_err();
                    let asked = std::mem::take(&mut self.asked);
                    match answer {
                        Ok(Some(release)) => {
                            self.recall |= asked;
                            self.offer = Some(release);
                        }
                        Ok(None) => self.offer = None,
                        // Without a connection nothing is said unless asked.
                        Err(_) => (),
                    }
                    ctx.request_repaint();
                }
            }
        }
        let (_, rx) = self.load.as_ref()?;
        let answer = match news(rx) {
            None => {
                ctx.request_repaint_after(Duration::from_millis(50));
                return None;
            }
            Some(answer) => answer,
        };
        self.load = None;
        ctx.request_repaint();
        answer.map_err(|e| self.failed = Some(e)).ok()
    }

    /// The new app takes the place of this one and starts.
    fn swap(&mut self, ctx: &mut Context, updater: &mut updater::Updater, new: Staged) {
        if let Err(e) = updater.replace(ctx, new.0 .0.clone()) {
            eprintln!("Nacre update: {e}");
            self.failed = Some(tr("Windows does not allow changes in the folder of Rustify. Close Rustify and try again.").into());
        }
    }
}

/// The shell of the logo. A wave goes through its ribs on the way of `sweep` from 0 to 1. While
/// something is on its way, a ring closes around it.
fn shell(ui: &mut Ui, mark: &mut emblem::Emblem, c: Vec2, size: f32, sweep: f32, share: Option<f32>) {
    let busy = ui.ctx.animate_bool(Id::new("renew-busy"), share.is_some(), Tuning::new(0.35, 1.)).clamp(0., 1.);
    let part = ui.ctx.animate(Id::new("renew-part"), share.unwrap_or(0.), Tuning::new(0.3, 1.)).clamp(0., 1.);
    mark.mark(ui, c, size * (1. - 0.36 * busy), sweep, PEARL);
    let mut p = ui.painter();
    if busy > 0.01 {
        let r = size * 0.5 + 1.;
        p.arc(c, r, 2.4, 0., std::f32::consts::TAU, Color::white(0.14 * busy), Color::white(0.14 * busy));
        p.arc(c, r, 2.4, -std::f32::consts::FRAC_PI_2, part * std::f32::consts::TAU, SKY.fade(busy), MINT.fade(busy));
    }
}

const TALL: f32 = 78.;

impl Desk {
    /// How far the pearl of a new version is there, in the menu.
    pub fn news_pearl(&self, ui: &mut Ui) -> f32 {
        let there = self.fresh.offer.is_some();
        ui.ctx.animate_bool(Id::new("renew-pearl"), there, Tuning::new(0.7, 1.)).clamp(0., 1.)
    }

    /// Looks for new versions and tells about them at the top of the window.
    pub fn renew(&mut self, ctx: &mut Context) {
        // The first start of a new version says what is new.
        if self.extra.nacre != nacre::VERSION {
            let old = std::mem::replace(&mut self.extra.nacre, nacre::VERSION.into());
            if !old.is_empty() && version_newer(nacre::VERSION, &old) && self.v.welcome.is_none() {
                self.v.welcome = Some(nacre::Welcome { launcher: None, again: true });
                self.news_in_the_tour();
                ctx.request_repaint();
            }
            self.save();
        }
        let mut r = std::mem::take(&mut self.fresh);
        if let Some(new) = r.poll(ctx) {
            r.swap(ctx, &mut self.updater, new);
        }
        if std::mem::take(&mut r.recall) && !self.extra.renew_closed.is_empty() {
            self.extra.renew_closed.clear();
            self.save()
        }
        if let Some(left) = r.checked.map(|at| at + AGAIN - ctx.time).filter(|_| !cfg!(debug_assertions) && r.check.is_none()) {
            if left <= 0. {
                r.check(false, ctx.waker())
            } else {
                // One frame for each look, should nothing else move until then.
                ctx.request_repaint_after(Duration::from_secs_f64(left + 0.01))
            }
        }
        self.bubble(ctx, &mut r);
        self.fresh = r;
    }

    fn bubble(&mut self, ctx: &mut Context, r: &mut Renew) {
        let calm = !self.v.expanded
            && self.v.menu.is_none()
            && self.v.tour.is_none()
            && self.v.welcome.is_none()
            && self.news.is_none()
            && !self.dj.open
            // Results of the search open there.
            && !self.v.editing
            // The page says all of it itself.
            && self.route != Route::Nacre;
        let closed = r.load.is_none() && r.offer.as_ref().is_some_and(|o| o.version == self.extra.renew_closed);
        let show = r.offer.is_some() && !closed && calm;
        let still = ctx.theme.reduce_motion || self.extra.reduce;
        let t = ctx.animate_bool(Id::new("renew"), show, Tuning::new(0.5, 1.)).clamp(0., 1.);
        let t = if still { show as u8 as f32 } else { t };
        if t < 0.005 {
            return;
        }
        if show {
            r.words = r.say();
        }
        let screen = ctx.screen;
        let (label, main) = if r.load.is_some() {
            (tr("Cancel"), false)
        } else if r.failed.is_some() {
            (tr("Try again"), true)
        } else {
            (tr("Update"), true)
        };
        let go = ctx.measure(label, 15., Weight::Semibold).x.ceil() + 36.;
        let (title, about) = r.words.clone();
        // A reason can be long and gets a second line.
        let inner = ctx.measure(&title, 15.5, Weight::Semibold).x.max(ctx.measure(&about, 13., Weight::Regular).x.min(270.)).ceil() + 4.;
        // The cross is gone while it downloads, and so is its room.
        let end = if r.load.is_some() { 20. } else { 46. };
        let w = (74. + inner + 14. + go + end).min(screen.width() - 32.);
        if w < 200. || screen.height() < 300. {
            return;
        }
        let words = w - 74. - 14. - go - end;
        let lines = if ctx.measure(&about, 13., Weight::Regular).x > words { 2. } else { 1. };
        let w = ctx.animate(Id::new("renew-w"), w, Tuning::new(0.4, 1.));
        let tall = TALL + 18. * (lines - 1.);
        // Below what stands at the top, which differs between the looks.
        let menu = self.v.marks.places.unwrap_or_default();
        let head = self.v.floating[1..4].iter().chain([&menu]).filter(|f| f.width() > 1. && f.bottom() < 150.).map(|f| f.bottom()).fold(42., f32::max);
        // In the middle of the page, where that is also the place of the search.
        let field = self.v.floating[2];
        let mid = if field.width() > 1. && (field.center().x - screen.center().x).abs() < screen.width() * 0.17 { field.center().x } else { screen.center().x };
        let mid = mid.min(screen.right() - 16. - w * 0.5).max(16. + w * 0.5);
        // It comes down from the edge as a drop and opens on its way.
        let come = smooth(t);
        let wide = tall + (w - tall) * smooth((t - 0.15) / 0.85);
        let area = rect((mid - wide * 0.5).round(), head + 12. - (tall + 40.) * (1. - come), wide, tall);
        let words_in = smooth((t - 0.6) / 0.4);
        let mut press = false;
        let mut close = false;
        let mut mark = std::mem::take(&mut self.v.mark);
        Panel::new("renew", area).presence(t).order(Order::Popup).corner(28.).padding(0.).show(ctx, |ui| {
            ui.enabled &= show;
            let clip = ui.clip;
            ui.clip = clip.intersect(area);
            shell(ui, &mut mark, vec2(area.left() + 40., area.center().y), 34., come, r.share());
            let whole = ui.opacity;
            ui.opacity = whole * words_in;
            let top = area.center().y - 21. - 9. * (lines - 1.);
            text(ui, rect(area.left() + 74., top, words, 23.), &title, 15.5, Weight::Semibold, WHITE);
            let style = TextStyle::new(13.).wrap(words.max(1.));
            let about = ui.layout_text(&about, &style);
            ui.painter().text(vec2(area.left() + 74., (top + 24.).round()), &about, MUTED);
            let b = rect(area.right() - end - go, area.center().y - 20., go, 40.);
            press = nacre::button(ui, "renew-go", b, label, main);
            let x = Rect::from_center_size(vec2(area.right() - 24., area.center().y), vec2(30., 30.));
            // While it downloads there is only one way to stop it.
            if r.load.is_none() {
                let (hit, h) = hit(ui, "renew-close", x, tr("Not Now"));
                ui.painter().icon(x.center(), 15., Icon::Close, Color::white(0.45 + 0.5 * h));
                close = hit.clicked();
            }
            (ui.clip, ui.opacity) = (clip, whole);
        });
        self.v.mark = mark;
        if press {
            if r.load.is_some() {
                r.cancel()
            } else {
                r.start()
            }
            ctx.request_repaint();
        }
        if close {
            // It counts for this version, also after the next start. The pearl in the menu stays.
            self.extra.renew_closed = r.offer.as_ref().map(|o| o.version.clone()).unwrap_or_default();
            self.save();
            ctx.request_repaint();
        }
    }

    /// The same on the page of Nacre Patcher, where it is always to be found.
    pub fn renew_row(&mut self, ui: &mut Ui) {
        let mut r = std::mem::take(&mut self.fresh);
        let (title, about) = r.say();
        let label = if r.load.is_some() {
            tr("Cancel")
        } else if r.failed.is_some() {
            tr("Try again")
        } else if r.offer.is_some() {
            tr("Update")
        } else {
            tr("Check for updates")
        };
        let go = ui.ctx.measure(label, 15., Weight::Semibold).x.ceil() + 36.;
        let words = (ui.available_width() - 74. - go - 30.).max(60.);
        let about = ui.layout_text(&about, &TextStyle::new(13.).wrap(words));
        let a = row(ui, (54. + about.size.y).max(72.));
        let theme = css::active();
        let fill = theme.surface_bg.map(|c| c.fade(0.45)).unwrap_or(Color::white(0.044));
        ui.painter().fill(a, look::ROW, fill.fade(theme.surface_opacity.unwrap_or(1.)));
        let sweep = ui.ctx.animate_bool(Id::new("renew-row-wave"), r.checking() || r.load.is_some(), Tuning::new(0.62, 1.));
        let mut mark = std::mem::take(&mut self.v.mark);
        shell(ui, &mut mark, vec2(a.left() + 38., a.center().y), 32., sweep, r.share());
        self.v.mark = mark;
        let top = (a.center().y - (24. + about.size.y) * 0.5).round();
        text(ui, rect(a.left() + 74., top, words, 23.), &title, 15., Weight::Semibold, text_color());
        ui.painter().text(vec2(a.left() + 74., top + 24.), &about, muted_color());
        let main = r.offer.is_some() && r.load.is_none();
        let enabled = ui.enabled;
        ui.enabled &= !r.checking();
        let b = rect(a.right() - 15. - go, a.center().y - 20., go, 40.);
        if nacre::button(ui, "renew-row", b, label, main) {
            if r.load.is_some() {
                r.cancel()
            } else if r.offer.is_some() {
                r.start()
            } else {
                r.check(true, ui.ctx.waker())
            }
            ui.ctx.request_repaint();
        }
        ui.enabled = enabled;
        self.fresh = r;
    }
}

#[cfg(test)]
impl Renew {
    /// A version that does not exist, at one of its steps.
    pub fn pretend(step: usize) -> Self {
        let offer = UpdateRelease { version: "9.9.0".into(), asset: ASSET.into(), url: String::new(), size: 100, sha256: String::new() };
        let mut r = Self::default();
        r.checked = Some(0.);
        r.offer = (step > 0).then_some(offer);
        if step == 2 {
            let progress = Arc::new(DownloadProgress::default());
            progress.bytes.store(64, Ordering::Relaxed);
            let (tx, rx) = mpsc::channel();
            std::mem::forget(tx);
            r.load = Some((progress, rx));
        }
        if step == 3 {
            r.failed = Some(tr("Windows does not allow changes in the folder of Rustify. Close Rustify and try again.").into());
        }
        r
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    fn release(tag: &str, url: &str, digest: Option<&str>) -> Release {
        let asset = serde_json::json!({ "name": ASSET, "browser_download_url": url, "size": 5, "digest": digest });
        serde_json::from_value(serde_json::json!({ "tag_name": tag, "assets": [asset] })).unwrap()
    }

    #[test]
    fn only_a_newer_release_with_a_checksum_is_offered() {
        let url = format!("{FILES}v1.6.0/{ASSET}");
        let sum = format!("sha256:{}", "aB".repeat(32));
        let got = offered(release("v1.6.0", &url, Some(&sum)), "1.5.0").unwrap().unwrap();
        assert_eq!((got.version.as_str(), got.sha256), ("1.6.0", "ab".repeat(32)));
        for same in ["v1.5.0", "v1.4.9", "nonsense"] {
            assert!(offered(release(same, &url, Some(&sum)), "1.5.0").unwrap().is_none());
        }
        for bad in [None, Some("md5:12"), Some("sha256:12")] {
            assert!(offered(release("v1.6.0", &url, bad), "1.5.0").is_err());
        }
        let elsewhere = "https://github.com/someone/else/releases/download/v1.6.0/Nacre-Patcher.zip";
        assert!(offered(release("v1.6.0", elsewhere, Some(&sum)), "1.5.0").is_err());
    }

    /// An archive with the given files, stored or packed.
    pub fn zip(files: &[(&str, &[u8])], pack: bool) -> Vec<u8> {
        let (mut out, mut list) = (Vec::new(), Vec::new());
        for (name, data) in files {
            let body = if pack {
                let mut e = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
                e.write_all(data).unwrap();
                e.finish().unwrap()
            } else {
                data.to_vec()
            };
            let at = out.len() as u32;
            let method = if pack { 8u16 } else { 0 };
            let mut head = vec![20u8, 0, 0, 0];
            head.extend(method.to_le_bytes());
            head.extend([0; 8]);
            head.extend((body.len() as u32).to_le_bytes());
            head.extend((data.len() as u32).to_le_bytes());
            head.extend((name.len() as u16).to_le_bytes());
            head.extend([0; 2]);
            out.extend(b"PK\x03\x04");
            out.extend(&head);
            out.extend(name.as_bytes());
            out.extend(&body);
            list.extend(b"PK\x01\x02\x14\x00");
            list.extend(&head);
            list.extend([0; 10]);
            list.extend(at.to_le_bytes());
            list.extend(name.as_bytes());
        }
        let start = out.len() as u32;
        out.extend(&list);
        out.extend(b"PK\x05\x06\0\0\0\0");
        out.extend([files.len() as u8, 0, files.len() as u8, 0]);
        out.extend((list.len() as u32).to_le_bytes());
        out.extend(start.to_le_bytes());
        out.extend([0, 0]);
        out
    }

    #[test]
    fn the_program_comes_out_of_the_archive() {
        let dir = std::env::temp_dir().join(format!("nacre-zip-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("a.zip");
        let app: Vec<u8> = (0..300_000u32).map(|i| (i.wrapping_mul(i) % 251) as u8).collect();
        let take = |bytes: &[u8]| {
            fs::write(&file, bytes).unwrap();
            let mut out = Vec::new();
            unzip(&file, &mut out).map(|_| out)
        };
        for pack in [false, true] {
            let whole = zip(&[("read me.txt", b"hello"), ("Nacre Patcher.exe", &app)], pack);
            assert!(take(&whole).unwrap() == app);
            // Cut short anywhere, it is turned away and nothing breaks.
            for cut in [0, 3, 21, 30, whole.len() / 2, whole.len() - 1] {
                assert!(take(&whole[..cut]).is_err(), "{cut}");
            }
            assert!(take(&zip(&[("a.exe", &app), ("b.exe", &app)], pack)).is_err());
            assert!(take(&zip(&[("a.txt", &app)], pack)).is_err());
        }
        let mut wild = zip(&[("a.exe", &app)], true);
        for i in (0..wild.len()).step_by(97) {
            wild[i] ^= 0x5a;
            let _ = take(&wild);
        }
        fs::remove_dir_all(dir).unwrap();
    }

    /// The real way: the published release is found, downloaded, checked and
    /// put in the place of a copy. Only the start of the new app is left out,
    /// because it would talk to the Rustify that is open on this computer.
    #[test]
    #[ignore = "downloads the published Nacre Patcher"]
    fn the_published_release_takes_over() {
        let dir = std::env::temp_dir().join(format!("nacre-renew-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let target = dir.join("Rustify.exe");
        fs::write(&target, b"the old one").unwrap();
        let files = || fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect::<Vec<_>>();

        let release = look("1.0.0").unwrap().expect("there is a release");
        eprintln!("found {} with {} bytes", release.version, release.size);
        assert!(look("99.0.0").unwrap().is_none());

        // A single wrong digit in the checksum and nothing stays behind.
        let mut wrong = release.clone();
        wrong.sha256 = "0".repeat(64);
        assert!(fetch(&wrong, &target, &dir, &DownloadProgress::default()).is_err());
        assert_eq!(files(), ["Rustify.exe"]);

        let progress = DownloadProgress::default();
        let new = fetch(&release, &target, &dir, &progress).unwrap();
        assert_eq!(progress.bytes.load(Ordering::Relaxed), release.size);
        assert_eq!(files().len(), 2, "only the new app is left next to the old one");

        // It does not start: the old one is back.
        let nothing = dir.join("nothing.exe");
        let copy = dir.join("copy");
        fs::copy(&new.0 .0, &copy).unwrap();
        assert!(updater::put_in_place(copy, &target, &nothing).is_err());
        assert_eq!(fs::read(&target).unwrap(), b"the old one");

        // Any program that ends at once stands in for the start.
        let stand_in = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join(r"System32\whoami.exe");
        updater::put_in_place(new.0 .0.clone(), &target, &stand_in).unwrap();
        let now = patch::describe(&target).unwrap();
        assert_eq!(now.nacre.as_deref(), Some(release.version.as_str()));
        drop(new);
        assert!(target.is_file() && !patch::is_launcher(&target));
        fs::remove_dir_all(dir).unwrap();
    }
}
