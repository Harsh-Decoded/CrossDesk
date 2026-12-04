//! Where the H.264 codec comes from.
//!
//! Release builds use Cisco's prebuilt OpenH264 library. Cisco pays the H.264 patent
//! royalties for that binary, but only when it is downloaded from Cisco, so CrossDesk
//! fetches it on first use instead of shipping it. The `openh264` crate refuses to load any
//! file whose SHA-256 is not a known Cisco release.

use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use bzip2::read::BzDecoder;
use cdrp_application::ports::MediaError;
use openh264::OpenH264API;

const DOWNLOAD_BASE: &str = "http://ciscobinary.openh264.org/";
const MAX_LIBRARY_BYTES: u64 = 32 * 1024 * 1024;

#[derive(Debug, Clone)]
enum Source {
    Cisco(PathBuf),
    #[cfg(any(test, feature = "test-codec"))]
    BuiltIn,
}

/// The H.264 codec library used by encoders and decoders.
#[derive(Debug, Clone)]
pub struct CodecLibrary {
    source: Source,
}

impl CodecLibrary {
    /// Cisco's OpenH264 kept in `folder`. Nothing is downloaded until [`Self::ensure_ready`].
    pub fn cisco(folder: &Path) -> Self {
        let file_name = library_file_name().unwrap_or("openh264-unsupported-platform");
        Self {
            source: Source::Cisco(folder.join(file_name)),
        }
    }

    /// The codec compiled into test builds.
    #[cfg(any(test, feature = "test-codec"))]
    pub fn built_in() -> Self {
        Self {
            source: Source::BuiltIn,
        }
    }

    /// Downloads Cisco's library when it is missing or damaged. Blocks while downloading,
    /// so call it from a background thread.
    pub fn ensure_ready(&self) -> Result<(), MediaError> {
        match &self.source {
            Source::Cisco(path) if OpenH264API::from_blob_path(path).is_ok() => Ok(()),
            Source::Cisco(path) => download(path),
            #[cfg(any(test, feature = "test-codec"))]
            Source::BuiltIn => Ok(()),
        }
    }

    pub(crate) fn api(&self) -> Result<OpenH264API, MediaError> {
        match &self.source {
            Source::Cisco(path) => OpenH264API::from_blob_path(path).map_err(|error| {
                MediaError::Encoder(format!("The video codec is not ready: {error}"))
            }),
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
    let response = ureq::get(&url)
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
        let codec = CodecLibrary::cisco(&folder);
        assert!(codec.api().is_err());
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
        let codec = CodecLibrary::cisco(&folder);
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
