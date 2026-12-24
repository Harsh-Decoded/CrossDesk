//! Ports: interfaces the application needs from the outside world.
//!
//! Adapters (QUIC, OS capture, storage, UI) implement these traits. The application
//! never depends on a concrete adapter (Dependency Inversion).

mod copied_files;
mod media;
mod sound;
mod storage;
mod system;
mod transport;
mod ui;

pub use copied_files::{
    CopiedFileError, CopiedFileReader, CopiedFiles, CopiedFilesPorts, CopiedHere,
    FileClipboardPort, ListError, LocalFilesPort, OfferedFiles,
};
pub use media::{
    MediaError, RawFrame, ScreenCapture, VideoEncoder, VideoSink, VideoSource, VideoSourceFactory,
};
pub use sound::{SoundError, SoundPlayer, SoundRecorder};
pub use storage::{
    AuditEvent, AuditKind, AuditLog, AuditRecord, ChangedSetting, DownloadStore, IncomingFile,
    NewFolder, OutgoingFile, StorageError, TrustStore,
};
pub use system::{ClipboardPort, InputInjector, SystemError};
pub use transport::{
    ByteReceiver, ByteSender, Dialer, IncomingStream, Listener, PeerConnection, TransportError,
};
pub use ui::{
    ConsentDecision, ConsentPrompt, ConsentRequest, HostEvent, HostObserver, PasteProblem,
    TransferState, TransferUpdate, ViewerEvent, ViewerObserver,
};
