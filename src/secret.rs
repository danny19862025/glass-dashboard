//! Keeps one secret, the mail app password, in Windows Credential Manager, so
//! it never sits in the data file. It is stored for this Windows user only.

use std::io;

/// The entry's name in Credential Manager (Control Panel > Credential Manager > Windows Credentials).
const TARGET: &str = "Glass/mail";

#[cfg(windows)]
mod platform {
    use std::io;

    use windows_sys::Win32::Foundation::ERROR_NOT_FOUND;
    use windows_sys::Win32::Security::Credentials::{
        CredDeleteW, CredFree, CredReadW, CredWriteW, CREDENTIALW, CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC,
    };

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    pub fn save(target: &str, user: &str, secret: &str) -> io::Result<()> {
        let mut target = wide(target);
        let mut user = wide(user);
        let mut blob = secret.as_bytes().to_vec();
        let credential = CREDENTIALW {
            Type: CRED_TYPE_GENERIC,
            TargetName: target.as_mut_ptr(),
            UserName: user.as_mut_ptr(),
            CredentialBlobSize: blob.len() as u32,
            CredentialBlob: blob.as_mut_ptr(),
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            // SAFETY: CREDENTIALW is plain data; every field not set above is valid as zero.
            ..unsafe { std::mem::zeroed() }
        };
        // SAFETY: the struct and the buffers it points into outlive the call.
        if unsafe { CredWriteW(&credential, 0) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    pub fn load(target: &str) -> io::Result<Option<String>> {
        let target = wide(target);
        let mut found: *mut CREDENTIALW = std::ptr::null_mut();
        // SAFETY: target is NUL-terminated; on success Windows gives us a buffer we free below.
        if unsafe { CredReadW(target.as_ptr(), CRED_TYPE_GENERIC, 0, &mut found) } == 0 {
            let error = io::Error::last_os_error();
            return match error.raw_os_error() {
                Some(code) if code as u32 == ERROR_NOT_FOUND => Ok(None),
                _ => Err(error),
            };
        }
        // SAFETY: CredReadW succeeded, so found points at a credential whose blob holds
        // CredentialBlobSize bytes; it is freed once and not used afterwards.
        let secret = unsafe {
            let bytes = std::slice::from_raw_parts((*found).CredentialBlob, (*found).CredentialBlobSize as usize).to_vec();
            CredFree(found.cast());
            bytes
        };
        String::from_utf8(secret).map(Some).map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "the saved password is not text"))
    }

    pub fn delete(target: &str) -> io::Result<()> {
        let target = wide(target);
        // SAFETY: target is NUL-terminated and outlives the call.
        if unsafe { CredDeleteW(target.as_ptr(), CRED_TYPE_GENERIC, 0) } == 0 {
            let error = io::Error::last_os_error();
            if error.raw_os_error().map(|c| c as u32) != Some(ERROR_NOT_FOUND) {
                return Err(error);
            }
        }
        Ok(())
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use std::io::{self, Write};
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;
    use std::process::{Command, Stdio};

    fn fallback_path(target: &str) -> io::Result<PathBuf> {
        let safe: String = target.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
        Ok(crate::package::app_dir()?.join(format!(".secret_{safe}")))
    }

    fn save_keyring(target: &str, user: &str, secret: &str) -> bool {
        let Ok(mut child) = Command::new("secret-tool")
            .args(["store", "--label", "Glass Mail", "service", "glass", "target", target, "user", user])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        else {
            return false;
        };
        if let Some(mut stdin) = child.stdin.take() {
            if stdin.write_all(secret.as_bytes()).is_err() {
                return false;
            }
        }
        child.wait().map(|s| s.success()).unwrap_or(false)
    }

    fn load_keyring(target: &str) -> Option<String> {
        let output = Command::new("secret-tool")
            .args(["lookup", "service", "glass", "target", target])
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        let text = String::from_utf8(output.stdout).ok()?;
        let trimmed = text.trim_end_matches(['\r', '\n']);
        (!trimmed.is_empty()).then(|| trimmed.to_string())
    }

    fn delete_keyring(target: &str) {
        let _ = Command::new("secret-tool")
            .args(["clear", "service", "glass", "target", target])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }

    pub fn save(target: &str, user: &str, secret: &str) -> io::Result<()> {
        if save_keyring(target, user, secret) {
            let _ = std::fs::remove_file(fallback_path(target)?);
            return Ok(());
        }
        let path = fallback_path(target)?;
        std::fs::write(&path, secret.as_bytes())?;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
        Ok(())
    }

    pub fn load(target: &str) -> io::Result<Option<String>> {
        if let Some(secret) = load_keyring(target) {
            return Ok(Some(secret));
        }
        let path = fallback_path(target)?;
        match std::fs::read_to_string(&path) {
            Ok(s) if !s.is_empty() => Ok(Some(s)),
            Ok(_) => Ok(None),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }

    pub fn delete(target: &str) -> io::Result<()> {
        delete_keyring(target);
        let path = fallback_path(target)?;
        match std::fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e),
        }
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
mod platform {
    use std::io;

    pub fn save(_target: &str, _user: &str, _secret: &str) -> io::Result<()> {
        Err(io::Error::other("saving passwords needs Windows or Linux"))
    }

    pub fn load(_target: &str) -> io::Result<Option<String>> {
        Ok(None)
    }

    pub fn delete(_target: &str) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[cfg(target_os = "linux")]
    #[test]
    fn linux_secret_roundtrip() {
        let target = "Glass/test-roundtrip";
        super::platform::save(target, "test@example.com", "s3cr3t-pass").expect("save secret");
        assert_eq!(super::platform::load(target).expect("load secret").as_deref(), Some("s3cr3t-pass"));
        super::platform::delete(target).expect("delete secret");
        assert_eq!(super::platform::load(target).expect("load after delete"), None);
    }
}

pub fn save_mail_password(address: &str, password: &str) -> io::Result<()> {
    platform::save(TARGET, address, password)
}

pub fn mail_password() -> io::Result<Option<String>> {
    platform::load(TARGET)
}

pub fn forget_mail_password() -> io::Result<()> {
    platform::delete(TARGET)
}

#[cfg(all(test, windows))]
mod tests {
    use super::platform;

    /// Uses its own entry name, so a real saved mail password is never touched.
    #[test]
    #[ignore = "writes to this user's Credential Manager"]
    fn passwords_round_trip_and_are_removed() {
        let target = format!("Glass/test-{}", std::process::id());
        platform::save(&target, "me@example.org", "app pw 123").expect("save");
        assert_eq!(platform::load(&target).expect("load").as_deref(), Some("app pw 123"));
        platform::delete(&target).expect("delete");
        assert_eq!(platform::load(&target).expect("load after delete"), None);
        platform::delete(&target).expect("deleting twice is fine");
    }
}
