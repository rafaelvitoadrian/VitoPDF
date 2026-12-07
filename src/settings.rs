use std::io::Write;
use std::path::{Path, PathBuf};

pub fn portable_base() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf))
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(std::env::temp_dir)
}

pub fn load_output_dir(base: &Path) -> PathBuf {
    let default = base.join("vitopdf_output");
    let Ok(bytes) = std::fs::read(base.join("vitopdf-settings.json")) else {
        return default;
    };
    let Ok(config) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
        return default;
    };
    let Some(path) = config["output_dir"]
        .as_str()
        .filter(|value| !value.is_empty())
    else {
        return default;
    };
    let path = Path::new(path);
    if path.is_absolute() {
        path.to_owned()
    } else {
        base.join(path)
    }
}

pub fn save_output_dir(base: &Path, output: &Path) -> Result<(), String> {
    let destination = std::fs::canonicalize(output)
        .map_err(|e| format!("Folder hasil tidak bisa dibuka: {e}"))?;
    if !destination.is_dir() {
        return Err("Lokasi hasil harus berupa folder.".into());
    }
    // A path under the EXE moves along with the portable directory.
    let base = std::fs::canonicalize(base).map_err(|e| e.to_string())?;
    let path = destination
        .strip_prefix(&base)
        .ok()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or(&destination);
    let path = path.to_str().ok_or("Nama folder harus berupa Unicode.")?;
    let mut file = tempfile::NamedTempFile::new_in(&base)
        .map_err(|e| format!("Gagal menulis pengaturan di sebelah EXE: {e}"))?;
    serde_json::to_writer_pretty(file.as_file_mut(), &serde_json::json!({"output_dir":path}))
        .map_err(|e| e.to_string())?;
    file.write_all(b"\n")
        .and_then(|()| file.as_file().sync_all())
        .map_err(|e| e.to_string())?;
    file.persist(base.join("vitopdf-settings.json"))
        .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn reset_output_dir(base: &Path) -> Result<(), String> {
    match std::fs::remove_file(base.join("vitopdf-settings.json")) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!("Gagal mengatur ulang folder hasil: {error}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stores_relative_portable_paths_and_can_reset() {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join("Ekspor");
        std::fs::create_dir(&folder).unwrap();
        save_output_dir(root.path(), &folder).unwrap();
        assert_eq!(load_output_dir(root.path()), folder);
        assert!(
            std::fs::read_to_string(root.path().join("vitopdf-settings.json"))
                .unwrap()
                .contains("\"Ekspor\"")
        );
        reset_output_dir(root.path()).unwrap();
        assert_eq!(
            load_output_dir(root.path()),
            root.path().join("vitopdf_output")
        );
    }

    #[test]
    fn external_absolute_path_and_invalid_settings() {
        let root = tempfile::tempdir().unwrap();
        let external = tempfile::tempdir().unwrap();
        save_output_dir(root.path(), external.path()).unwrap();
        assert_eq!(
            std::fs::canonicalize(load_output_dir(root.path())).unwrap(),
            std::fs::canonicalize(external.path()).unwrap()
        );
        std::fs::write(root.path().join("vitopdf-settings.json"), b"{broken").unwrap();
        assert_eq!(
            load_output_dir(root.path()),
            root.path().join("vitopdf_output")
        );
        assert!(save_output_dir(root.path(), &root.path().join("missing")).is_err());
    }
}
