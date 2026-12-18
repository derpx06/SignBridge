use super::*;

// ---- key storage: 0600 file under the config dir (no keyring crate in the lockfile) ----

pub(super) fn key_path(id: &str) -> Option<PathBuf> {
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric()) { return None; }
    directories::ProjectDirs::from("io.github", "voicio", "voicio").map(|d| d.config_dir().join("cloud").join(format!("{id}.key")))
}

pub fn save_key(id: &str, key: &str) -> std::io::Result<()> {
    let p = key_path(id).ok_or(std::io::ErrorKind::InvalidInput)?;
    let dir = p.parent().unwrap();
    crate::durable::private_dir(dir)?;
    #[cfg(unix)]
    std::fs::set_permissions(dir, std::os::unix::fs::PermissionsExt::from_mode(0o700))?;
    crate::durable::write(&p, key.trim().as_bytes()) // temp file, fsync, rename, 0600
}

/// The saved key. The custom server may have none: it then counts as "connected" (`Some("")`) while its
/// address is saved, so the agent (which only asks "is there a key?") still sends audio to it.
pub fn load_key(id: &str) -> Option<String> {
    let key = load_key_file(id);
    if id == CUSTOM && key.is_none() {
        return (!crate::config::Config::load().cloud_custom_url.trim().is_empty()).then(String::new);
    }
    key
}

pub(super) fn load_key_file(id: &str) -> Option<String> {
    let path = key_path(id)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        // a key file made by hand or an older version: tighten it to owner-only
        if std::fs::metadata(&path).is_ok_and(|m| m.permissions().mode() & 0o077 != 0) {
            let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
        }
    }
    std::fs::read_to_string(path).ok().map(|k| k.trim().to_string()).filter(|k| !k.is_empty())
}

pub fn delete_key(id: &str) {
    if let Some(p) = key_path(id) { let _ = std::fs::remove_file(p); }
}
