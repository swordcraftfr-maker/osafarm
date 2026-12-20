//! Keep a copied executable independent of the build machine.
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

fn base_for(exe: &Path) -> PathBuf {
    let dir = exe.parent().unwrap_or(Path::new("."));
    // Lancer.cmd and Update-Test.cmd run the binary in target/release.
    if matches!(
        dir.file_name().and_then(|v| v.to_str()),
        Some("debug" | "release")
    ) {
        if let Some(target) = dir.parent().filter(|p| p.ends_with("target")) {
            if let Some(repo) = target.parent() {
                return repo.to_owned();
            }
        }
    }
    dir.to_owned()
}

pub fn base() -> &'static Path {
    static ROOT: OnceLock<PathBuf> = OnceLock::new();
    ROOT.get_or_init(|| {
        std::env::current_exe()
            .map(|exe| base_for(&exe))
            .unwrap_or_else(|_| PathBuf::from("."))
    })
}

pub fn tesseract() -> Option<PathBuf> {
    let local = base().join("runtime/ocr/5.5.0");
    let configured = std::fs::read_to_string(local.join("executable.txt"))
        .ok()
        .map(|s| PathBuf::from(s.trim()))
        .filter(|p| p.is_absolute());
    let candidates = [
        Some(local.join("tesseract.exe")),
        configured,
        std::env::var_os("ProgramFiles")
            .map(|dir| PathBuf::from(dir).join("Tesseract-OCR/tesseract.exe")),
        std::env::var_os("LOCALAPPDATA")
            .map(|dir| PathBuf::from(dir).join("Programs/Tesseract-OCR/tesseract.exe")),
    ];
    candidates
        .into_iter()
        .flatten()
        .find(|p| p.is_file() && p.with_file_name("tessdata/eng.traineddata").is_file())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn copied_binary_uses_its_own_directory() {
        for folder in ["OsaFarm portable", "copies/release", "backup/target/other"] {
            let dir = Path::new(folder);
            assert_eq!(base_for(&dir.join("OsaFarm.exe")), dir);
        }
    }
    #[test]
    fn cargo_launchers_share_the_existing_data_directory() {
        for profile in ["debug", "release"] {
            let exe = Path::new("checkout/target")
                .join(profile)
                .join("osafarm.exe");
            assert_eq!(base_for(&exe), Path::new("checkout"));
        }
    }
}
