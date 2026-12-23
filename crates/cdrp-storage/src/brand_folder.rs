//! The folder where a company puts its brand (ADR-015).

use std::path::PathBuf;

use cdrp_presentation::BrandFiles;

/// Shows the brand of another folder, to try it before it is installed.
const FOLDER_ENV: &str = "CROSSDESK_BRAND";
const MAX_FILE_BYTES: u64 = 10 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct BrandFolder {
    folder: Option<PathBuf>,
}

impl BrandFolder {
    pub fn new(folder: PathBuf) -> Self {
        Self {
            folder: Some(folder),
        }
    }

    /// Next to the program on Windows, `/etc/crossdesk/brand` on Linux. Both can only be changed
    /// by an administrator, so nobody else can make the app look like another one.
    pub fn installed() -> Self {
        if let Some(folder) = std::env::var_os(FOLDER_ENV) {
            return Self::new(folder.into());
        }
        let beside_the_program = || {
            let program = std::env::current_exe().ok()?;
            Some(program.parent()?.join("brand"))
        };
        Self {
            folder: if cfg!(target_os = "windows") {
                beside_the_program()
            } else {
                Some(PathBuf::from("/etc/crossdesk/brand"))
            },
        }
    }
}

impl BrandFiles for BrandFolder {
    fn read(&self, file_name: &str) -> Option<Vec<u8>> {
        let path = self.folder.as_ref()?.join(file_name);
        let size = std::fs::metadata(&path).ok()?.len();
        if size > MAX_FILE_BYTES {
            tracing::warn!(file_name, "brand file is larger than 10 MB, not used");
            return None;
        }
        std::fs::read(path).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cdrp_presentation::Brand;

    #[test]
    fn a_brand_is_read_from_its_folder() {
        let dir = tempfile::tempdir().unwrap();
        let folder = BrandFolder::new(dir.path().to_path_buf());
        assert_eq!(Brand::load(&folder).unwrap().name, "CrossDesk");

        std::fs::write(
            dir.path().join("brand.json"),
            br##"{"name": "Oakfen Health", "logo": "logo.svg", "color": "#2c6e49"}"##,
        )
        .unwrap();
        assert!(Brand::load(&folder).is_err(), "the logo is missing");

        let logo = r#"<svg viewBox="0 0 8 8"><path d="M0 0h8v8H0z"/></svg>"#;
        std::fs::write(dir.path().join("logo.svg"), logo).unwrap();
        let brand = Brand::load(&folder).unwrap();
        assert_eq!(brand.name, "Oakfen Health");
        assert!(brand.logo.is_some());
    }
}
