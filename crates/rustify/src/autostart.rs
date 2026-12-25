//! Rustify starts together with Windows, if that is wanted. Windows keeps the
//! list of these programs, so it also shows up in the Task Manager and can be
//! turned off there.
use super::setup::install::CURRENT_USER;

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// Where the Task Manager notes what it turned off.
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const NAME: &str = "Rustify";
/// Starts in the tray, without the window.
pub const QUIET: &str = "--quiet";

fn command() -> Option<String> {
    Some(format!("\"{}\" {QUIET}", std::env::current_exe().ok()?.display()))
}

/// Whether what the Task Manager noted lets a program start.
fn approved(note: &[u8]) -> bool {
    note.first().is_none_or(|b| b & 1 == 0)
}

pub fn on() -> bool {
    let listed = CURRENT_USER.open(RUN).and_then(|k| k.get_string(NAME)).is_ok();
    let off = CURRENT_USER.open(APPROVED).and_then(|k| k.get_value(NAME)).is_ok_and(|v: windows_registry::Value| !approved(&v));
    listed && !off
}

/// Returns whether it worked.
pub fn set(on: bool) -> bool {
    if !on {
        remove();
        return !self::on();
    }
    let Some(command) = command() else { return false };
    let done = CURRENT_USER.create(RUN).and_then(|k| k.set_string(NAME, &command)).is_ok();
    // An old "off" of the Task Manager would win.
    if let Ok(k) = CURRENT_USER.options().read().write().open(APPROVED) {
        let _ = k.remove_value(NAME);
    }
    done
}

pub fn remove() {
    if let Ok(k) = CURRENT_USER.options().read().write().open(RUN) {
        let _ = k.remove_value(NAME);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_task_manager_has_the_last_word() {
        assert!(approved(&[2, 0, 0, 0]));
        assert!(approved(&[]));
        assert!(!approved(&[3, 0, 0, 0, 9, 9]));
    }
    #[test]
    fn it_starts_without_a_window() {
        let c = command().unwrap();
        assert!(c.starts_with('"') && c.ends_with(&format!("\" {QUIET}")));
    }
}
