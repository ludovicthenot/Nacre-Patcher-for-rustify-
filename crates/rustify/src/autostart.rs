//! The per-user Run command is the only persisted startup preference. Windows shows it in the Task
//! Manager too, where it can be turned off.
use std::{io, path::Path};
use windows_registry::CURRENT_USER;

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const NAME: &str = "Rustify";
const NORMAL: &str = "--autostart";
const MINIMIZED: &str = "--autostart-minimized";
/// Starts in the tray, without the window.
const QUIET: &str = "--quiet";
/// Where the Task Manager notes what it turned off.
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Off,
    Normal,
    Minimized,
    Tray,
}

impl Mode {
    pub fn from_arg(arg: Option<&str>) -> Self {
        match arg {
            Some(NORMAL) => Self::Normal,
            Some(MINIMIZED) => Self::Minimized,
            Some(QUIET) => Self::Tray,
            _ => Self::Off,
        }
    }

    pub fn current() -> io::Result<Self> {
        let mode = read(RUN, &std::env::current_exe()?)?;
        let note = CURRENT_USER.open(APPROVED).and_then(|k| k.get_value(NAME));
        Ok(if note.is_ok_and(|v| !approved(&v)) { Self::Off } else { mode })
    }

    pub fn apply(self) -> io::Result<()> {
        write(RUN, &std::env::current_exe()?, self)?;
        // An old "off" of the Task Manager would win.
        if self != Self::Off {
            if let Ok(k) = CURRENT_USER.options().read().write().open(APPROVED) {
                let _ = k.remove_value(NAME);
            }
        }
        Ok(())
    }
}

/// Whether what the Task Manager noted lets a program start.
fn approved(note: &[u8]) -> bool {
    note.first().is_none_or(|b| b & 1 == 0)
}

fn parse(value: &str) -> Option<(&str, &str)> {
    value.strip_prefix('"')?.split_once("\" ")
}

fn command(path: &Path, mode: Mode) -> io::Result<Option<String>> {
    let arg = match mode {
        Mode::Off => return Ok(None),
        Mode::Normal => NORMAL,
        Mode::Minimized => MINIMIZED,
        Mode::Tray => QUIET,
    };
    let path = path.to_str().ok_or(io::ErrorKind::InvalidInput)?;
    let command = format!("\"{path}\" {arg}");
    if command.encode_utf16().count() > 260 {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    Ok(Some(command))
}

fn read(key: &str, exe: &Path) -> io::Result<Mode> {
    let value = match CURRENT_USER.open(key).and_then(|k| k.get_string(NAME)) {
        Ok(value) => value,
        Err(error) => {
            let error = io::Error::from(error);
            return if error.kind() == io::ErrorKind::NotFound {
                Ok(Mode::Off)
            } else {
                Err(error)
            };
        }
    };
    let Some((path, arg)) = parse(&value) else {
        return Ok(Mode::Off);
    };
    if crate::setup::same_target(Path::new(path), exe) {
        Ok(Mode::from_arg(Some(arg)))
    } else {
        Ok(Mode::Off)
    }
}

fn write(key: &str, exe: &Path, mode: Mode) -> io::Result<()> {
    if let Some(command) = command(exe, mode)? {
        CURRENT_USER.create(key)?.set_string(NAME, command)?;
        return Ok(());
    }
    // An installed copy and a portable copy may coexist.
    if read(key, exe)? != Mode::Off {
        CURRENT_USER
            .options()
            .write()
            .open(key)?
            .remove_value(NAME)?;
    }
    Ok(())
}

pub fn clear_for(exe: &Path) -> io::Result<()> {
    write(RUN, exe, Mode::Off)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manual_and_update_launches_are_not_autostart() {
        for arg in [
            None,
            Some("--replace-instance"),
            Some("--install"),
            Some("--uninstall"),
        ] {
            assert_eq!(Mode::from_arg(arg), Mode::Off);
        }
    }

    #[test]
    fn parses_and_formats_the_run_command() {
        let value = r#""D:\Музыка и видео\Rustify portable.exe" --autostart-minimized"#;
        let (path, arg) = parse(value).unwrap();
        assert_eq!(
            Path::new(path),
            Path::new(r"D:\Музыка и видео\Rustify portable.exe")
        );
        assert_eq!(Mode::from_arg(Some(arg)), Mode::Minimized);
        assert_eq!(parse(r"C:\Rustify.exe --autostart"), None);
        assert_eq!(parse(r#""C:\Rustify.exe""#), None);
        assert_eq!(
            command(Path::new(r"C:\Rustify.exe"), Mode::Off).unwrap(),
            None
        );
        assert_eq!(
            command(Path::new(r"C:\Rustify\Rustify.exe"), Mode::Normal)
                .unwrap()
                .as_deref(),
            Some(r#""C:\Rustify\Rustify.exe" --autostart"#)
        );
        let long = format!(r"C:\{}\Rustify.exe", "a".repeat(260));
        assert!(command(Path::new(&long), Mode::Normal).is_err());
    }

    #[test]
    fn startup_round_trip() -> io::Result<()> {
        let key = format!(r"Software\RustifyTest-{}", uuid::Uuid::new_v4());
        let installed = Path::new(r"C:\Program Files\Rustify\Rustify.exe");
        let portable = Path::new(r"D:\Музыка и видео\Rustify portable.exe");
        assert_eq!(read(&key, installed)?, Mode::Off);
        write(&key, installed, Mode::Normal)?;
        assert_eq!(read(&key, installed)?, Mode::Normal);
        write(&key, portable, Mode::Minimized)?;
        write(&key, installed, Mode::Off)?;
        assert_eq!(read(&key, installed)?, Mode::Off);
        assert_eq!(read(&key, portable)?, Mode::Minimized);
        assert_eq!(
            CURRENT_USER.open(&key)?.get_string(NAME)?,
            r#""D:\Музыка и видео\Rustify portable.exe" --autostart-minimized"#
        );
        write(&key, portable, Mode::Off)?;
        write(&key, portable, Mode::Off)?;
        assert_eq!(read(&key, portable)?, Mode::Off);
        assert!(CURRENT_USER.open(&key)?.get_string(NAME).is_err());
        CURRENT_USER.remove_tree(key)?;
        Ok(())
    }
    #[test]
    fn the_task_manager_has_the_last_word() {
        assert!(approved(&[2, 0, 0, 0]));
        assert!(approved(&[]));
        assert!(!approved(&[3, 0, 0, 0, 9, 9]));
    }
    #[test]
    fn it_starts_without_a_window() {
        let c = command(Path::new(r"C:\Rustify.exe"), Mode::Tray).unwrap().unwrap();
        let (_, arg) = parse(&c).unwrap();
        assert_eq!((arg, Mode::from_arg(Some(arg))), (QUIET, Mode::Tray));
    }
}
