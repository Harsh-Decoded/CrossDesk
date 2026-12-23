//! Where the H.264 codec comes from.
//!
//! Release builds use Cisco's prebuilt OpenH264 library. Cisco pays the H.264 patent
//! royalties for that binary, but only when it is downloaded from Cisco, so CrossDesk
//! never ships it. The installer fetches it from Cisco into an installed folder; the app
//! fetches it on first use when that did not work. The `openh264` crate refuses to load any
//! file whose SHA-256 is not a known Cisco release.

use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use bzip2::read::BzDecoder;
use cdrp_application::ports::MediaError;
use openh264::OpenH264API;

const DOWNLOAD_BASE: &str = "http://ciscobinary.openh264.org/";
const MAX_LIBRARY_BYTES: u64 = 32 * 1024 * 1024;
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(120);

#[derive(Debug, Clone)]
enum Source {
    Cisco {
        /// Fetched by the installer. Read-only for the app.
        installed: Option<PathBuf>,
        /// Fetched by the app itself when the installed copy is missing.
        own: PathBuf,
    },
    #[cfg(any(test, feature = "test-codec"))]
    BuiltIn,
}

/// The H.264 codec library used by encoders and decoders.
#[derive(Debug, Clone)]
pub struct CodecLibrary {
    source: Source,
    /// Held during a download. All copies of this value share it.
    downloading: Arc<Mutex<()>>,
}

impl CodecLibrary {
    /// Cisco's OpenH264, looked up in `installed_folder` first, then in `own_folder`.
    /// Nothing is downloaded until [`Self::ensure_ready`].
    pub fn cisco(own_folder: &Path, installed_folder: Option<&Path>) -> Self {
        let file_name = library_file_name().unwrap_or("openh264-unsupported-platform");
        Self {
            source: Source::Cisco {
                installed: installed_folder.map(|folder| folder.join(file_name)),
                own: own_folder.join(file_name),
            },
            downloading: Arc::default(),
        }
    }

    /// The codec compiled into test builds.
    #[cfg(any(test, feature = "test-codec"))]
    pub fn built_in() -> Self {
        Self {
            source: Source::BuiltIn,
            downloading: Arc::default(),
        }
    }

    /// Downloads Cisco's library when it is missing or damaged. Blocks while downloading,
    /// so call it from a background thread.
    pub fn ensure_ready(&self) -> Result<(), MediaError> {
        self.ensure_ready_with(download)
    }

    fn ensure_ready_with(
        &self,
        download: impl FnOnce(&Path) -> Result<(), MediaError>,
    ) -> Result<(), MediaError> {
        // Two downloads would write to the same file. Whoever waited here finds it ready.
        let _one_at_a_time = self
            .downloading
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        match &self.source {
            Source::Cisco { own, .. } if self.api().is_err() => download(own),
            _ => Ok(()),
        }
    }

    pub(crate) fn api(&self) -> Result<OpenH264API, MediaError> {
        match &self.source {
            Source::Cisco { installed, own } => installed
                .iter()
                .chain(std::iter::once(own))
                .find_map(|path| OpenH264API::from_blob_path(path).ok())
                .ok_or_else(|| MediaError::Encoder("The video codec is not ready.".to_owned())),
            #[cfg(any(test, feature = "test-codec"))]
            Source::BuiltIn => Ok(OpenH264API::from_source()),
        }
    }
}

/// Cisco's file name for this platform, from the list the `openh264` crate accepts.
fn library_file_name() -> Option<&'static str> {
    if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        Some("libopenh264-2.7.0-linux64.8.so")
    } else if cfg!(all(target_os = "linux", target_arch = "aarch64")) {
        Some("libopenh264-2.7.0-linux-arm64.8.so")
    } else if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
        Some("openh264-2.7.0-win64.dll")
    } else if cfg!(all(target_os = "windows", target_arch = "aarch64")) {
        Some("openh264-2.7.0-win-arm64.dll")
    } else {
        None
    }
}

fn download(destination: &Path) -> Result<(), MediaError> {
    let unavailable = |detail: String| {
        MediaError::Encoder(format!(
            "Could not download the video codec from Cisco ({detail}). Check the internet connection and try again."
        ))
    };
    let file_name = library_file_name()
        .ok_or_else(|| unavailable("this platform has no Cisco build".to_owned()))?;
    if let Some(folder) = destination.parent() {
        fs::create_dir_all(folder).map_err(|e| unavailable(e.to_string()))?;
    }

    tracing::info!(file_name, "downloading Cisco OpenH264");
    let url = format!("{DOWNLOAD_BASE}{file_name}.bz2");
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(DOWNLOAD_TIMEOUT))
        .build()
        .into();
    let response = agent
        .get(&url)
        .call()
        .map_err(|e| unavailable(e.to_string()))?;
    let compressed = response.into_body().into_reader();
    let mut library = BzDecoder::new(compressed).take(MAX_LIBRARY_BYTES);

    let partial = destination.with_extension("part");
    let written = File::create(&partial).and_then(|mut file| {
        io::copy(&mut library, &mut file)?;
        file.sync_all()
    });
    if let Err(error) = written {
        let _ = fs::remove_file(&partial);
        return Err(unavailable(error.to_string()));
    }

    // Only a file with a known Cisco hash may take the library's place.
    if let Err(error) = OpenH264API::from_blob_path(&partial) {
        let _ = fs::remove_file(&partial);
        return Err(unavailable(format!("unexpected file: {error}")));
    }
    fs::rename(&partial, destination).map_err(|e| unavailable(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cisco_library_is_not_ready_before_download() {
        let folder = std::env::temp_dir().join("crossdesk-codec-test-missing");
        let codec = CodecLibrary::cisco(&folder, Some(&folder.join("installed")));
        assert!(codec.api().is_err());
    }

    #[test]
    fn copies_of_the_library_download_one_after_the_other() {
        let folder = std::env::temp_dir().join("crossdesk-codec-test-missing");
        let codec = CodecLibrary::cisco(&folder, None);
        let copy = codec.clone();
        codec
            .ensure_ready_with(|_| {
                assert!(copy.downloading.try_lock().is_err());
                Ok(())
            })
            .unwrap();
        assert!(copy.downloading.try_lock().is_ok());
    }

    #[test]
    fn every_supported_desktop_has_a_cisco_file_name() {
        if cfg!(any(target_os = "linux", target_os = "windows"))
            && cfg!(any(target_arch = "x86_64", target_arch = "aarch64"))
        {
            assert!(library_file_name().is_some());
        }
    }

    /// Needs internet access: `cargo test -p cdrp-media -- --ignored`.
    #[test]
    #[ignore = "downloads from ciscobinary.openh264.org"]
    fn downloads_and_loads_cisco_library() {
        let folder = std::env::temp_dir().join(format!("crossdesk-codec-{}", std::process::id()));
        let codec = CodecLibrary::cisco(&folder, None);
        codec.ensure_ready().unwrap();
        assert!(codec.api().is_ok());
        let mut encoder =
            crate::OpenH264Encoder::new(&codec, cdrp_domain::VideoSettings::default()).unwrap();
        let frame = cdrp_application::ports::RawFrame {
            width: 64,
            height: 64,
            stride: 256,
            bgra: vec![128; 64 * 64 * 4],
        };
        use cdrp_application::ports::VideoEncoder;
        assert!(encoder.encode(&frame, 0, true).unwrap().unwrap().keyframe);
        let _ = std::fs::remove_dir_all(folder);
    }
}
