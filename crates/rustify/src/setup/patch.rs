//! What the launcher of Nacre Patcher does on this computer. It looks for
//! Rustify, brings it to the version the patch was made from, keeps the
//! original next to it and puts the patched app in its place.
//!
//! The launcher is this very app with a short tail: the SHA-256 of what comes
//! before it, and a name. So there is only one file to download.
use super::install::{self, Result};
use crate::{
    i18n::{tf, tr},
    nacre,
    updater::{self, version_newer},
};
use std::{
    fs::{self, File},
    io::{self, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicU8, Ordering},
    time::Duration,
};

const NAME: &[u8; 16] = b"Nacre.Launcher.1";
const TAIL: u64 = 32 + NAME.len() as u64;
/// The untouched app, kept for the way back.
pub const ORIGINAL: &str = "Rustify.original.exe";
/// The Rustify this patch was made from, as its author published it.
pub const BASE: &str = "0.2.2";
pub const BASE_SIZE: u64 = 48_208_896;
const BASE_SHA256: &str = "e2d98b3d3ef4f29f2cba131ac6ebb59c8bb52314ba1779d7c5285684f15ffdf1";

fn base() -> updater::UpdateRelease {
    let asset = format!("Rustify-{BASE}-windows-x86_64.exe");
    updater::UpdateRelease {
        version: BASE.into(),
        url: format!("https://github.com/Davidonchik/rustify/releases/download/v{BASE}/{asset}"),
        asset,
        size: BASE_SIZE,
        sha256: BASE_SHA256.into(),
    }
}

/// Whether `path` is a launcher of ours.
pub fn is_launcher(path: &Path) -> bool {
    let read = || -> io::Result<bool> {
        let mut tail = [0; NAME.len()];
        let mut file = File::open(path)?;
        file.seek(SeekFrom::End(-(tail.len() as i64)))?;
        file.read_exact(&mut tail)?;
        Ok(&tail == NAME)
    };
    read().unwrap_or(false)
}

/// Reads the app inside the launcher and copies it to `out`. Fails when a
/// single byte of it is not what it was.
pub fn unpack(launcher: &Path, mut out: impl Write) -> Result<()> {
    let broken = || tr("This launcher is damaged. Download it again.").to_string();
    let mut file = File::open(launcher)?;
    let size = file.metadata()?.len().checked_sub(TAIL).ok_or_else(broken)?;
    let mut hash = ring::digest::Context::new(&ring::digest::SHA256);
    let mut buf = vec![0; 1 << 18];
    let mut left = size;
    while left > 0 {
        let n = file.read(&mut buf[..(1 << 18).min(left) as usize])?;
        if n == 0 {
            return Err(broken().into());
        }
        hash.update(&buf[..n]);
        out.write_all(&buf[..n])?;
        left -= n as u64;
    }
    let mut tail = [0; TAIL as usize];
    file.read_exact(&mut tail)?;
    if &tail[32..] != NAME || hash.finish().as_ref() != &tail[..32] {
        return Err(broken().into());
    }
    Ok(())
}

/// A Rustify on this computer.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub exe: PathBuf,
    pub version: String,
    /// The version of the patch when it is in there already.
    pub nacre: Option<String>,
}

/// Reads version and patch out of an app file.
pub fn describe(exe: &Path) -> Option<Found> {
    use windows::{
        core::{HSTRING, PCWSTR},
        Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW},
    };
    let name = HSTRING::from(exe.as_os_str());
    let mut block = unsafe {
        let mut block = vec![0u8; GetFileVersionInfoSizeW(&name, None) as usize];
        if block.is_empty() {
            return None;
        }
        GetFileVersionInfoW(&name, None, block.len() as u32, block.as_mut_ptr().cast()).ok()?;
        block
    };
    let mut read = |key: &str| -> Option<String> {
        let path = HSTRING::from(format!(r"\StringFileInfo\040904b0\{key}"));
        let (mut at, mut len) = (std::ptr::null_mut(), 0u32);
        unsafe {
            if !VerQueryValueW(block.as_mut_ptr().cast(), PCWSTR(path.as_ptr()), &mut at, &mut len).as_bool() || at.is_null() {
                return None;
            }
            let text = std::slice::from_raw_parts(at.cast::<u16>(), len as usize);
            Some(String::from_utf16_lossy(text).trim_end_matches('\0').trim().to_owned())
        }
    };
    if read("ProductName")? != "Rustify" {
        return None;
    }
    Some(Found { version: read("FileVersion")?, nacre: read("NacrePatcher").filter(|s| !s.is_empty()), exe: exe.into() })
}

/// What has to happen before the patch fits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Case {
    Missing,
    Older,
    Same,
    Newer,
    Patched,
}

pub fn case(found: Option<&Found>) -> Case {
    match found {
        None => Case::Missing,
        Some(f) if f.nacre.is_some() => Case::Patched,
        Some(f) if version_newer(BASE, &f.version) => Case::Older,
        Some(f) if version_newer(&f.version, BASE) => Case::Newer,
        Some(_) => Case::Same,
    }
}

/// The version of the patch that is there, against the one of this launcher.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mine {
    None,
    Older,
    Same,
    Newer,
}

pub fn mine(found: Option<&Found>) -> Mine {
    match found.and_then(|f| f.nacre.as_deref()) {
        None => Mine::None,
        Some(v) if version_newer(nacre::VERSION, v) => Mine::Older,
        Some(v) if version_newer(v, nacre::VERSION) => Mine::Newer,
        Some(_) => Mine::Same,
    }
}

/// How far the work is, for the window.
#[derive(Default)]
pub struct Progress {
    /// 0 before anything, 1 while Rustify is downloaded, 2 while the patch is
    /// put in, 3 when all is in place.
    pub stage: AtomicU8,
    pub load: updater::DownloadProgress,
}
impl Progress {
    pub fn loaded(&self) -> f32 {
        self.load.bytes.load(Ordering::Relaxed) as f32 / BASE_SIZE as f32
    }
}

/// Everything outside of the launcher it touches.
#[derive(Clone)]
pub struct Place {
    pub source: PathBuf,
    key: String,
    home: PathBuf,
    menu: PathBuf,
    desktop: PathBuf,
    data: PathBuf,
}

impl Place {
    pub fn here() -> Result<Self> {
        Ok(Self {
            source: std::env::current_exe()?,
            key: install::KEY.into(),
            home: install::default_dir(),
            menu: install::folder(&install::FOLDERID_Programs)?.join("Rustify.lnk"),
            desktop: install::folder(&install::FOLDERID_Desktop)?.join("Rustify.lnk"),
            data: rustify_core::user_data::data_dir(),
        })
    }

    /// Whether the launcher itself arrived whole.
    pub fn check(&self) -> std::result::Result<(), String> {
        unpack(&self.source, io::sink()).map_err(|e| e.to_string())
    }

    pub fn find(&self) -> Option<Found> {
        let registered = install::CURRENT_USER
            .open(&self.key)
            .and_then(|k| k.get_string("InstallLocation"))
            .ok()
            .map(PathBuf::from);
        registered.into_iter().chain([self.home.clone()]).find_map(|dir| describe(&dir.join("Rustify.exe")))
    }

    /// Puts the patched app in place and returns its path. When something
    /// fails, everything is as it was before.
    pub fn apply(&self, desktop: bool, progress: &Progress) -> std::result::Result<PathBuf, String> {
        self.patch(desktop, progress).map_err(|e| {
            if e.downcast_ref::<io::Error>().is_some_and(|e| e.kind() == io::ErrorKind::PermissionDenied) {
                tr("Windows does not allow changes in the folder of Rustify. Close Rustify and try again.").into()
            } else {
                e.to_string()
            }
        })
    }

    fn patch(&self, desktop: bool, progress: &Progress) -> Result<PathBuf> {
        let _apt = install::apartment()?;
        let found = self.find();
        let case = case(found.as_ref());
        let dir = match &found {
            Some(f) => f.exe.parent().unwrap_or(&self.home).to_owned(),
            None => self.home.clone(),
        };
        let (exe, original) = (dir.join("Rustify.exe"), dir.join(ORIGINAL));
        if found.is_none() && exe.try_exists()? {
            return Err(tf("Another file is in the way: {path}", &[("path", &exe.display().to_string())]).into());
        }
        // The original that is kept: their own copy when it fits, else the one
        // its author published.
        let load = match case {
            Case::Missing | Case::Older => true,
            // Also when the one that is kept is older than what this patch is made for.
            Case::Patched => describe(&original).map_or(true, |o| version_newer(BASE, &o.version)),
            Case::Same | Case::Newer => false,
        };
        let size = self.source.metadata()?.len();
        super::drives::check_space(&dir, size + if load { BASE_SIZE } else { 0 })?;
        let fresh = !dir.try_exists()?;
        fs::create_dir_all(&dir)?;
        let id = uuid::Uuid::new_v4();
        let part = |what: &str| dir.join(format!("{id}.{what}.tmp"));
        let (published, stage, aside) = (part("rustify"), part("nacre"), part("before"));
        // Renames that are done, to be turned back in reverse.
        let mut moves: Vec<(PathBuf, PathBuf)> = Vec::new();
        let mut links = Vec::new();
        let result = (|| -> Result<()> {
            if load {
                progress.stage.store(1, Ordering::Relaxed);
                updater::download_to_part(&base(), &published, &progress.load)?;
            }
            progress.stage.store(2, Ordering::Relaxed);
            let mut out = File::create_new(&stage)?;
            unpack(&self.source, &mut out)?;
            out.sync_all()?;
            drop(out);
            if found.is_some() {
                crate::instance::close_running(Some(&exe)).map_err(io::Error::other)?;
            }
            let mut step = |from: &Path, to: &Path| -> Result<()> {
                fs::rename(from, to)?;
                moves.push((from.into(), to.into()));
                Ok(())
            };
            if found.is_some() {
                step(&exe, &aside)?;
            }
            step(&stage, &exe)?;
            if load {
                if original.is_file() {
                    step(&original, &part("original"))?;
                }
                step(&published, &original)?;
            } else if case != Case::Patched {
                if original.is_file() {
                    step(&original, &part("original"))?;
                }
                step(&aside, &original)?;
            }
            if found.is_none() {
                // Another shortcut with this name stays what it is.
                for link in [Some(&self.menu), desktop.then_some(&self.desktop)].into_iter().flatten() {
                    if install::shortcut(link, &exe, true).unwrap_or(false) {
                        links.push(link);
                    }
                }
            }
            let key = install::CURRENT_USER.create(&self.key)?;
            install::register(&key, &exe)?;
            if found.is_none() {
                key.set_u32("DesktopShortcut", desktop as u32)?;
            }
            Ok(())
        })();
        if result.is_err() {
            for link in links {
                let _ = fs::remove_file(link);
            }
            for (from, to) in moves.iter().rev() {
                let _ = fs::rename(to, from);
            }
            if found.is_none() {
                let _ = install::CURRENT_USER.remove_tree(&self.key);
            }
        }
        for file in [&published, &stage, &aside, &part("original")] {
            let _ = fs::remove_file(file);
        }
        sweep(&dir);
        if result.is_err() && fresh {
            let _ = fs::remove_dir(&dir);
        }
        result?;
        // One Rustify runs at a time, also when it was started elsewhere.
        if !cfg!(test) {
            crate::instance::close_running(None).map_err(io::Error::other)?;
        }
        progress.stage.store(3, Ordering::Relaxed);
        Ok(exe)
    }

    /// Leaves word for the tour and opens Rustify.
    /// `again` when Nacre was there before: the tour goes straight to its end.
    pub fn open(&self, exe: &Path, again: bool) -> Result<()> {
        fs::create_dir_all(&self.data)?;
        let note = serde_json::to_vec(&nacre::Welcome { launcher: Some(self.source.clone()), again })?;
        fs::write(self.data.join(nacre::WELCOME), note)?;
        let dir = exe.parent().unwrap_or(&self.home);
        Command::new(exe).arg("--replace-instance").current_dir(dir).spawn()?;
        Ok(())
    }
}

/// Deletes what an earlier run had to leave behind because the app was still open. Only files with a name
/// that a run gives them.
fn sweep(dir: &Path) {
    for file in fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = file.file_name().to_string_lossy().into_owned();
        let mut parts = name.splitn(2, '.');
        let id = parts.next().is_some_and(|id| id.len() == 36 && uuid::Uuid::parse_str(id).is_ok());
        if id && matches!(parts.next(), Some("before.tmp" | "nacre.tmp" | "rustify.tmp" | "original.tmp")) {
            let _ = fs::remove_file(file.path());
        }
    }
}

/// Deletes the launcher once the tour is over. Nothing else is ever deleted:
/// the file has to be a launcher.
pub fn remove_launcher(path: &Path) -> std::result::Result<(), String> {
    for wait in 0..20 {
        if !path.try_exists().unwrap_or(true) {
            return Ok(());
        }
        if !is_launcher(path) {
            return Err("not a launcher".into());
        }
        match fs::remove_file(path) {
            Ok(()) => return Ok(()),
            // It may still be closing.
            Err(e) if wait == 19 => return Err(e.to_string()),
            Err(_) => std::thread::sleep(Duration::from_millis(150)),
        }
    }
    Ok(())
}

/// The original Rustify next to this app, if it was kept.
pub fn original() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    Some(exe.with_file_name(ORIGINAL)).filter(|p| p.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;
    use install::CURRENT_USER;

    fn launcher(path: &Path, app: &[u8]) {
        let hash = ring::digest::digest(&ring::digest::SHA256, app);
        fs::write(path, [app, hash.as_ref(), NAME].concat()).unwrap();
    }

    fn place(dir: &Path, source: PathBuf) -> Place {
        Place {
            source,
            key: format!(r"Software\RustifyTest-{}", uuid::Uuid::new_v4()),
            home: dir.join("Programs").join("Rustify"),
            menu: dir.join("Menu.lnk"),
            desktop: dir.join("Desktop.lnk"),
            data: dir.join("data"),
        }
    }

    #[test]
    fn a_launcher_with_a_wrong_byte_is_turned_away() {
        let dir = std::env::temp_dir().join(format!("nacre-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("Nacre Patcher.exe");
        let app: Vec<u8> = (0..700_000u32).map(|i| (i % 251) as u8).collect();
        launcher(&file, &app);
        let mut out = Vec::new();
        unpack(&file, &mut out).unwrap();
        assert!(out == app && is_launcher(&file));
        let mut bytes = fs::read(&file).unwrap();
        bytes[400_000] ^= 1;
        fs::write(&file, &bytes).unwrap();
        assert!(unpack(&file, io::sink()).is_err());
        // Only launchers are ever deleted.
        let other = dir.join("Other.exe");
        fs::write(&other, &app).unwrap();
        assert!(remove_launcher(&other).is_err() && other.is_file());
        assert!(remove_launcher(&file).is_ok() && !file.exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn only_leftovers_of_a_run_are_swept() {
        let dir = std::env::temp_dir().join(format!("nacre-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let old = dir.join(format!("{}.before.tmp", uuid::Uuid::new_v4()));
        let kept = ["Rustify.exe", ORIGINAL, "mine.before.tmp", "notes.tmp"].map(|n| dir.join(n));
        for file in kept.iter().chain([&old]) {
            fs::write(file, b"x").unwrap()
        }
        sweep(&dir);
        assert!(!old.exists() && kept.iter().all(|f| f.is_file()));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn every_version_has_its_way() {
        assert_eq!(BASE, updater::CURRENT_VERSION, "a new base needs the size and SHA-256 of its published file");
        let at = |v: &str, nacre: Option<&str>| Found { exe: "Rustify.exe".into(), version: v.into(), nacre: nacre.map(Into::into) };
        assert_eq!(case(None), Case::Missing);
        assert_eq!(case(Some(&at("0.2.1", None))), Case::Older);
        assert_eq!(case(Some(&at(BASE, None))), Case::Same);
        assert_eq!(case(Some(&at("0.2.3", None))), Case::Newer);
        assert_eq!(case(Some(&at(BASE, Some("0.1.0")))), Case::Patched);
    }

    /// The whole way with the real files: `NACRE_LAUNCHER` is a launcher made
    /// by `scripts/package-nacre.ps1`, `RUSTIFY_OLD` a published older Rustify.
    #[test]
    #[ignore = "downloads the published Rustify and patches copies of it"]
    fn the_real_files_go_the_whole_way() {
        let source = PathBuf::from(std::env::var_os("NACRE_LAUNCHER").expect("NACRE_LAUNCHER"));
        let old = PathBuf::from(std::env::var_os("RUSTIFY_OLD").expect("RUSTIFY_OLD"));
        let dir = std::env::temp_dir().join(format!("nacre-way-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("Nacre Patcher.exe");
        fs::copy(source, &file).unwrap();
        let place = place(&dir, file.clone());
        place.check().unwrap();
        let (exe, original) = (place.home.join("Rustify.exe"), place.home.join(ORIGINAL));
        let files = || {
            let mut v: Vec<String> = fs::read_dir(&place.home).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
            v.sort();
            v
        };
        let sound = || {
            assert_eq!(files(), ["Rustify.exe", ORIGINAL]);
            let (now, kept) = (describe(&exe).unwrap(), describe(&original).unwrap());
            assert_eq!((now.version.as_str(), now.nacre.as_deref()), (BASE, Some(nacre::VERSION)));
            assert_eq!(kept.nacre, None);
            let key = CURRENT_USER.open(&place.key).unwrap();
            assert_eq!(key.get_string("InstallLocation").unwrap(), place.home.to_string_lossy());
            assert_eq!(key.get_string("DisplayVersion").unwrap(), BASE);
            kept.version
        };
        eprintln!("nothing installed");
        assert_eq!(case(place.find().as_ref()), Case::Missing);
        let progress = Progress::default();
        place.apply(true, &progress).unwrap();
        assert!(progress.loaded() == 1. && progress.stage.load(Ordering::Relaxed) == 3);
        assert_eq!(sound(), BASE);
        assert!(place.menu.is_file() && place.desktop.is_file());

        eprintln!("already patched");
        assert_eq!(case(place.find().as_ref()), Case::Patched);
        place.apply(true, &Progress::default()).unwrap();
        assert_eq!(sound(), BASE);

        eprintln!("patched, on an older original");
        fs::copy(&old, &original).unwrap();
        let progress = Progress::default();
        place.apply(true, &progress).unwrap();
        assert!(progress.loaded() == 1. && sound() == BASE);

        eprintln!("the original, same version");
        fs::rename(&original, &exe).unwrap();
        assert_eq!(case(place.find().as_ref()), Case::Same);
        let progress = Progress::default();
        place.apply(true, &progress).unwrap();
        assert!(progress.loaded() == 0. && sound() == BASE);

        eprintln!("an older one");
        fs::remove_file(&original).unwrap();
        fs::copy(&old, &exe).unwrap();
        assert_eq!(case(place.find().as_ref()), Case::Older);
        // Something in the way of the last step: all is turned back.
        fs::create_dir(&original).unwrap();
        assert!(place.apply(true, &Progress::default()).is_err());
        assert!(fs::read(&exe).unwrap() == fs::read(&old).unwrap() && files().len() == 2);
        fs::remove_dir(&original).unwrap();
        place.apply(true, &Progress::default()).unwrap();
        assert_eq!(sound(), BASE);

        assert!(remove_launcher(&file).is_ok() && !file.exists());
        CURRENT_USER.remove_tree(&place.key).unwrap();
        fs::remove_dir_all(dir).unwrap();
    }
}
