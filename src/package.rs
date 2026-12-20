//! Where files go, and whether this copy was installed as an MSIX package
//! (the Microsoft Store build). A packaged app's own folder is read-only, so
//! the packaged build keeps its data and the web view's cache in
//! `%LOCALAPPDATA%\Glass`; the plain download keeps them next to the exe.

use std::io;
use std::path::PathBuf;
use std::sync::OnceLock;

pub fn is_packaged() -> bool {
    static PACKAGED: OnceLock<bool> = OnceLock::new();
    *PACKAGED.get_or_init(platform::has_package_identity)
}

/// `%LOCALAPPDATA%\Glass` on Windows, or `~/Library/Application Support/Glass` on macOS, created if missing.
#[cfg(windows)]
pub fn app_dir() -> io::Result<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA")
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "LOCALAPPDATA is not set"))?;
    let dir = PathBuf::from(base).join("Glass");
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

#[cfg(target_os = "macos")]
pub fn app_dir() -> io::Result<PathBuf> {
    let home = std::env::var_os("HOME")
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "HOME is not set"))?;
    let dir = PathBuf::from(home).join("Library").join("Application Support").join("Glass");
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn app_dir() -> io::Result<PathBuf> {
    let base = std::env::var_os("XDG_DATA_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local").join("share")))
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "HOME is not set"))?;
    let dir = base.join("glass");
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// Where the web view keeps its cache: only moved for the packaged build,
/// whose exe folder it cannot write to.
pub fn web_view_dir() -> Option<PathBuf> {
    if !is_packaged() {
        return None;
    }
    app_dir().map(|d| d.join("WebView2")).map_err(|e| eprintln!("could not make the web view folder: {e}")).ok()
}

/// The data file: `--data <path>` (what the sign-in entry passes), then the
/// `GLASS_DATA` variable, then the default for this kind of install.
pub fn data_path() -> io::Result<PathBuf> {
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--data" {
            let path = args.next().ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "--data needs a file path after it"))?;
            return std::path::absolute(path);
        }
    }
    if let Some(p) = std::env::var_os("GLASS_DATA") {
        return std::path::absolute(p);
    }
    if is_packaged() {
        return Ok(app_dir()?.join("dashboard.json"));
    }
    #[cfg(target_os = "macos")]
    {
        return Ok(app_dir()?.join("dashboard.json"));
    }
    #[cfg(not(target_os = "macos"))]
    {
        let exe = std::env::current_exe()?;
        let dir = exe.parent().map(PathBuf::from).unwrap_or_default();
        Ok(dir.join("dashboard.json"))
    }
}

#[cfg(windows)]
mod platform {
    use windows_sys::Win32::Storage::Packaging::Appx::GetCurrentPackageFullName;

    /// Returned when the process has no package identity.
    const APPMODEL_ERROR_NO_PACKAGE: i32 = 15700;

    pub fn has_package_identity() -> bool {
        let mut length = 0u32;
        // SAFETY: a zero length with a null buffer only asks how long the name is.
        let status = unsafe { GetCurrentPackageFullName(&mut length, std::ptr::null_mut()) };
        status as i32 != APPMODEL_ERROR_NO_PACKAGE
    }
}

#[cfg(not(windows))]
mod platform {
    pub fn has_package_identity() -> bool {
        false
    }
}
