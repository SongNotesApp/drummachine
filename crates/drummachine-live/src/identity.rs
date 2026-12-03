//! The drum machine's own identity: an ed25519 key kept in a file next to the settings.
use std::path::Path;
use weirdnet_net::Keypair;

/// The key in `path`, or a new one saved there (readable by you only).
pub fn load_or_create(path: &Path) -> Result<Keypair, String> {
    if let Ok(bytes) = std::fs::read(path) {
        return Keypair::from_protobuf_encoding(&bytes).map_err(|e| format!("{}: {e}", path.display()));
    }
    let key = Keypair::generate_ed25519();
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let bytes = key.to_protobuf_encoding().map_err(|e| e.to_string())?;
    let tmp = path.with_extension("part");
    std::fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600)).map_err(|e| e.to_string())?;
    }
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())?;
    Ok(key)
}
