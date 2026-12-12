//! The user's folders, and opening things in them.

use std::path::{Path, PathBuf};
use std::process::Command;

/// Starts a program and forgets it. The library Sunbird put into Discord stays out of it.
fn start(command: &mut Command) -> Result<String, String> {
    let child = command.env_remove("LD_PRELOAD").env_remove("DYLD_INSERT_LIBRARIES").spawn();
    let mut child = child.map_err(|err| err.to_string())?;
    // Waited for elsewhere, so no dead process stays behind on Unix.
    std::thread::spawn(move || child.wait());
    Ok(String::new())
}

#[cfg(windows)]
mod os {
    use std::ffi::{OsString, c_void};
    use std::os::windows::ffi::OsStringExt as _;
    use std::os::windows::process::CommandExt as _;

    use super::{Command, Path, PathBuf, start};

    #[repr(C)]
    struct Guid(u32, u16, u16, [u8; 8]);

    /// `FOLDERID_Downloads`
    static DOWNLOADS: Guid =
        Guid(0x374D_E290, 0x123F, 0x4565, [0x91, 0x64, 0x39, 0xC4, 0x92, 0x5E, 0x46, 0x7B]);

    #[link(name = "shell32")]
    unsafe extern "system" {
        fn SHGetKnownFolderPath(id: *const Guid, flags: u32, token: *mut c_void, path: *mut *mut u16) -> i32;
    }

    #[link(name = "ole32")]
    unsafe extern "system" {
        fn CoTaskMemFree(memory: *mut c_void);
    }

    pub fn home() -> Option<PathBuf> {
        std::env::var_os("USERPROFILE").map(PathBuf::from)
    }

    pub fn downloads() -> Option<PathBuf> {
        let mut path = std::ptr::null_mut();
        // SAFETY: the id and the slot for the answer live through the call.
        let status = unsafe { SHGetKnownFolderPath(&raw const DOWNLOADS, 0, std::ptr::null_mut(), &raw mut path) };
        let found = (status == 0 && !path.is_null()).then(|| {
            let mut len = 0;
            // SAFETY: Windows answers with a string that ends in a zero.
            while unsafe { *path.add(len) } != 0 {
                len += 1;
            }
            // SAFETY: `len` units before that zero belong to the string.
            PathBuf::from(OsString::from_wide(unsafe { std::slice::from_raw_parts(path, len) }))
        });
        // SAFETY: the string is ours to free, and freeing null does nothing.
        unsafe { CoTaskMemFree(path.cast()) };
        found.or_else(|| home().map(|home| home.join("Downloads")))
    }

    pub fn open(path: &Path) -> Result<String, String> {
        // Explorer reads its own quoting, where a bare comma ends a path. A Windows path never
        // holds a quote.
        start(Command::new("explorer.exe").raw_arg(format!("\"{}\"", path.display())))
    }

    pub fn reveal(path: &Path) -> Result<String, String> {
        start(Command::new("explorer.exe").raw_arg(format!("/select,\"{}\"", path.display())))
    }
}

#[cfg(not(windows))]
mod os {
    use super::{Command, Path, PathBuf, start};

    pub fn home() -> Option<PathBuf> {
        std::env::var_os("HOME").filter(|home| !home.is_empty()).map(PathBuf::from)
    }

    pub fn downloads() -> Option<PathBuf> {
        let home = home()?;
        if cfg!(target_os = "macos") {
            return Some(home.join("Downloads"));
        }
        let config = std::env::var_os("XDG_CONFIG_HOME").map_or_else(|| home.join(".config"), PathBuf::from);
        let named = std::fs::read_to_string(config.join("user-dirs.dirs")).ok().and_then(|dirs| {
            let line = dirs.lines().find_map(|line| line.trim().strip_prefix("XDG_DOWNLOAD_DIR="))?;
            let path = line.trim().trim_matches('"');
            Some(match path.strip_prefix("$HOME") {
                Some(rest) => home.join(rest.trim_start_matches('/')),
                None => PathBuf::from(path),
            })
        });
        Some(named.filter(|path| path.is_absolute()).unwrap_or_else(|| home.join("Downloads")))
    }

    pub fn open(path: &Path) -> Result<String, String> {
        start(Command::new(if cfg!(target_os = "macos") { "open" } else { "xdg-open" }).arg(path))
    }

    pub fn reveal(path: &Path) -> Result<String, String> {
        if cfg!(target_os = "macos") {
            return start(Command::new("open").arg("-R").arg(path));
        }
        open(path.parent().unwrap_or(path))
    }
}

pub use os::{downloads, home};

#[allow(clippy::needless_pass_by_value, reason = "the calls hand their path over")]
pub fn open(path: PathBuf) -> Result<String, String> {
    os::open(&path)
}

#[allow(clippy::needless_pass_by_value, reason = "the calls hand their path over")]
pub fn reveal(path: PathBuf) -> Result<String, String> {
    os::reveal(&path)
}
