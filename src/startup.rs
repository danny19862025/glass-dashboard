//! "Open when I sign in": an entry under the current user's Run key, which
//! Windows starts at sign-in. The entry names this copy of the app and the data
//! file in use, so the widget comes back with the same tasks and settings.

use std::io;
use std::path::Path;

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const VALUE_NAME: &str = "Glass Dashboard";

pub fn command(exe: &Path, data: &Path) -> String {
    format!("\"{}\" --data \"{}\"", exe.display(), data.display())
}

pub fn is_on() -> bool {
    match registry::read() {
        Ok(entry) => entry.is_some(),
        Err(e) => {
            eprintln!("could not read the sign-in entry: {e}");
            false
        }
    }
}

pub fn set(on: bool, data: &Path) -> io::Result<()> {
    if on {
        registry::write(&command(&std::env::current_exe()?, data))
    } else {
        registry::remove()
    }
}

/// Points an existing entry at this copy of the app and data file, so moving
/// the app does not leave Windows starting a path that no longer exists.
pub fn keep_current(data: &Path) {
    let current = std::env::current_exe().map(|exe| command(&exe, data));
    if let (Ok(Some(entry)), Ok(current)) = (registry::read(), current) {
        if entry != current {
            if let Err(e) = registry::write(&current) {
                eprintln!("could not update the sign-in entry: {e}");
            }
        }
    }
}

#[cfg(windows)]
mod registry {
    use std::io;

    use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, WIN32_ERROR};
    use windows_sys::Win32::System::Registry::{
        RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ,
    };

    use super::{RUN_KEY, VALUE_NAME};

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    fn check(code: WIN32_ERROR) -> io::Result<()> {
        if code == ERROR_SUCCESS {
            Ok(())
        } else {
            Err(io::Error::from_raw_os_error(code as i32))
        }
    }

    pub fn read() -> io::Result<Option<String>> {
        let (key, name) = (wide(RUN_KEY), wide(VALUE_NAME));
        let mut size = 0u32;
        // SAFETY: the strings are NUL-terminated; a null buffer asks only for the size.
        let code = unsafe {
            RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), std::ptr::null_mut(), &mut size)
        };
        if code == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        check(code)?;
        let mut buffer = vec![0u16; (size as usize).div_ceil(2)];
        // SAFETY: `buffer` holds `size` bytes, as the call above reported.
        check(unsafe {
            RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), buffer.as_mut_ptr().cast(), &mut size)
        })?;
        let end = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
        Ok(Some(String::from_utf16_lossy(&buffer[..end])))
    }

    pub fn write(command: &str) -> io::Result<()> {
        let (key, name, data) = (wide(RUN_KEY), wide(VALUE_NAME), wide(command));
        let bytes = u32::try_from(data.len() * 2).map_err(|_| io::Error::other("start-up command is too long"))?;
        // SAFETY: all three strings are NUL-terminated and `bytes` covers `data` exactly.
        check(unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), REG_SZ, data.as_ptr().cast(), bytes) })
    }

    pub fn remove() -> io::Result<()> {
        let (key, name) = (wide(RUN_KEY), wide(VALUE_NAME));
        // SAFETY: both strings are NUL-terminated.
        let code = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr()) };
        if code == ERROR_FILE_NOT_FOUND {
            return Ok(());
        }
        check(code)
    }
}

#[cfg(not(windows))]
mod registry {
    use std::io;

    pub fn read() -> io::Result<Option<String>> {
        Ok(None)
    }

    pub fn write(_command: &str) -> io::Result<()> {
        Err(io::Error::new(io::ErrorKind::Unsupported, "opening at sign-in is only available on Windows"))
    }

    pub fn remove() -> io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    #[test]
    fn command_quotes_paths_with_spaces() {
        let cmd = super::command(Path::new(r"C:\Program Files\Glass\glass.exe"), Path::new(r"C:\My Data\dashboard.json"));
        assert_eq!(cmd, r#""C:\Program Files\Glass\glass.exe" --data "C:\My Data\dashboard.json""#);
    }
}
