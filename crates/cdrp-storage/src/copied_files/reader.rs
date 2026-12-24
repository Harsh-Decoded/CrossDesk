//! Reads one copied file from some place on to its end.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};

use async_trait::async_trait;
use cdrp_application::ports::{CopiedFileError, CopiedFileReader};

use super::background::Background;
use super::on_disk::ListedFile;

const PIECE: u64 = 256 * 1024;

/// `None` after the last piece.
type Piece = Option<Vec<u8>>;

pub(super) struct LocalFileReader {
    /// The next piece is read while the one before is on its way.
    next: Background<(OpenedFile, Piece)>,
}

impl LocalFileReader {
    pub(super) async fn open(listed: ListedFile, start: u64) -> Result<Self, CopiedFileError> {
        let mut opening = Background::start(move || OpenedFile::open(listed, start));
        let file = opening.result().await?;
        let next = Background::start(move || file.read_on());
        Ok(Self { next })
    }
}

#[async_trait]
impl CopiedFileReader for LocalFileReader {
    async fn next(&mut self) -> Result<Piece, CopiedFileError> {
        let (file, piece) = self.next.result().await?;
        self.next = Background::start(move || file.read_on());
        Ok(piece)
    }
}

struct OpenedFile {
    file: File,
    listed: ListedFile,
    /// How much is still to come, as the list says it.
    rest: u64,
}

impl OpenedFile {
    fn open(listed: ListedFile, start: u64) -> Result<Self, CopiedFileError> {
        let mut file = listed.open()?;
        file.seek(SeekFrom::Start(start))
            .map_err(|_| CopiedFileError::Unreadable)?;
        let rest = listed.identity.size().saturating_sub(start);
        Ok(Self { file, listed, rest })
    }

    fn read_on(mut self) -> Result<(Self, Piece), CopiedFileError> {
        let wanted = self.rest.min(PIECE);
        let mut piece = Vec::with_capacity(wanted as usize);
        let read = (&mut self.file).take(wanted).read_to_end(&mut piece);
        read.map_err(|_| CopiedFileError::Unreadable)?;
        // After every piece and not only at the end: a long film that changed is not sent for
        // nothing, and nobody gets the last piece of a file that is a mixture of old and new.
        self.listed.check(&self.file)?;
        if (piece.len() as u64) < wanted {
            return Err(CopiedFileError::Changed);
        }
        self.rest -= wanted;
        Ok((self, Some(piece).filter(|piece| !piece.is_empty())))
    }
}
