//! What the program asks Windows.

use serde::Serialize;
use std::ffi::OsStr;
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::ptr::null;
use windows_registry::CURRENT_USER;
use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HANDLE, WAIT_OBJECT_0};
use windows_sys::Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, GetDriveTypeW};
use windows_sys::Win32::System::Threading::{
    CreateEventW, INFINITE, SetEvent, WaitForSingleObject,
};

fn wide(text: impl AsRef<OsStr>) -> Vec<u16> {
    text.as_ref().encode_wide().chain([0]).collect()
}

/// A signal with a name, which a second start of the program uses to call the first one.
pub struct Signal(HANDLE);

// SAFETY: a handle of an event may be used from any thread.
unsafe impl Send for Signal {}

impl Signal {
    /// `None` if the program runs already. It is told to show its window.
    pub fn first(home: &Path) -> io::Result<Option<Self>> {
        let id = plain_name(home);
        let name = wide(format!("Local\\FileMemory-{id}"));
        // SAFETY: the name ends with a zero and lives longer than the call.
        let handle = unsafe { CreateEventW(null(), 0, 0, name.as_ptr()) };
        // SAFETY: this only reads the last error of this thread.
        let exists = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
        if handle.is_null() {
            return Err(io::Error::last_os_error());
        }
        if exists {
            // SAFETY: the handle was checked above.
            unsafe { SetEvent(handle) };
            return Ok(None);
        }
        Ok(Some(Self(handle)))
    }

    /// Waits until the program is started once more.
    pub fn wait(&self) -> bool {
        // SAFETY: the handle is open as long as this value lives.
        unsafe { WaitForSingleObject(self.0, INFINITE) == WAIT_OBJECT_0 }
    }
}

/// Signs that are allowed in the name of a signal.
fn plain_name(home: &Path) -> String {
    (home.to_string_lossy().to_lowercase().chars())
        .map(|sign| if sign.is_alphanumeric() { sign } else { '-' })
        .collect()
}

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const NAME: &str = "File Memory";

pub fn starts_with_windows() -> bool {
    let key = CURRENT_USER.open(RUN);
    key.and_then(|key| key.get_string(NAME)).is_ok()
}

pub fn start_with_windows(wanted: bool) -> io::Result<()> {
    let key = CURRENT_USER.create(RUN)?;
    if wanted {
        let program = std::env::current_exe()?;
        key.set_string(NAME, format!("\"{}\" --hidden", program.display()))?;
    } else if starts_with_windows() {
        key.remove_value(NAME)?;
    }
    Ok(())
}

#[derive(Serialize)]
pub struct Drive {
    pub path: String,
    pub free: u64,
    /// A stick or another drive that can be pulled out.
    pub loose: bool,
}

pub fn drives() -> Vec<Drive> {
    const REMOVABLE: u32 = 2;
    const FIXED: u32 = 3;
    let mut all = Vec::new();
    for letter in 'A'..='Z' {
        let path = format!("{letter}:\\");
        let name = wide(&path);
        // SAFETY: the name ends with a zero and lives longer than the call.
        let kind = unsafe { GetDriveTypeW(name.as_ptr()) };
        if kind != REMOVABLE && kind != FIXED {
            continue;
        }
        let mut free = 0;
        // SAFETY: the name is as above, and `free` is a place for the answer.
        let done = unsafe {
            GetDiskFreeSpaceExW(
                name.as_ptr(),
                &raw mut free,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        if done != 0 {
            all.push(Drive {
                path,
                free,
                loose: kind == REMOVABLE,
            });
        }
    }
    all
}

/// Documents, desktop and pictures of this person, wherever they are.
pub fn own_folders() -> Vec<String> {
    let names = r"Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders";
    let home = std::env::var("USERPROFILE").unwrap_or_default();
    let Ok(key) = CURRENT_USER.open(names) else {
        return Vec::new();
    };
    (["Personal", "Desktop", "My Pictures"].iter())
        .filter_map(|name| key.get_string(name).ok())
        .map(|path| path.replace("%USERPROFILE%", &home))
        .filter(|path| Path::new(path).is_dir())
        .collect()
}

/// A good place for the memory: another drive than the one with the files, if there is one.
pub fn good_place() -> String {
    let system = std::env::var("SystemDrive").unwrap_or("C:".into());
    let other = (drives().into_iter())
        .filter(|drive| !drive.loose && !drive.path.starts_with(&system))
        .max_by_key(|drive| drive.free);
    let root = match other {
        Some(drive) => PathBuf::from(drive.path),
        None => PathBuf::from(std::env::var("USERPROFILE").unwrap_or(system + "\\")),
    };
    root.join("File Memory").display().to_string()
}

/// Shows a file in the Explorer.
pub fn show(path: &str) -> io::Result<()> {
    if !Path::new(path).exists() {
        return Err(io::Error::other("The file is not there any more."));
    }
    // The Explorer has its own rules for quotes, so the text goes to it as it is.
    use std::os::windows::process::CommandExt;
    let mut explorer = Command::new("explorer.exe");
    explorer.raw_arg(format!("/select,\"{path}\""));
    explorer.spawn().map(drop)
}
