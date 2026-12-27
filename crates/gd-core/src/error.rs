use thiserror::Error;

#[derive(Debug, Error)]
pub enum GdError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("unexpected end of file at offset {offset}, needed {needed} bytes")]
    UnexpectedEof { offset: usize, needed: usize },

    #[error("invalid magic header: expected 0x58434447 (GDCX), got 0x{0:08x}")]
    InvalidMagic(u32),

    #[error("unsupported {context} version: {version}")]
    UnsupportedVersion { context: &'static str, version: u32 },

    #[error("unexpected block id: expected {expected}, got {actual}")]
    UnexpectedBlockId { expected: u32, actual: u32 },

    #[error("block boundary mismatch: expected end at {expected}, cursor at {actual}")]
    BlockBoundaryMismatch { expected: usize, actual: usize },

    #[error("invalid block terminator: expected 0, got {0}")]
    InvalidBlockTerminator(u32),

    #[error("trailing data after final block: {0} unread bytes")]
    TrailingBytes(usize),

    #[error("invalid UTF-16 string at offset {0}")]
    InvalidUtf16(usize),

    #[error("invalid string length {length} at offset {offset}")]
    InvalidLength { offset: usize, length: u32 },

    #[error("source save changed outside the toolkit (expected sha256 {expected}, found {actual})")]
    SourceModifiedExternally { expected: String, actual: String },

    #[error("backup failed: {0}")]
    BackupFailed(String),

    #[error("validation failed: {0}")]
    ValidationFailed(String),

    #[error("Grim Dawn is currently running; close the game before editing, renaming, or restoring saves")]
    GameIsRunning,
}

pub type Result<T> = std::result::Result<T, GdError>;
