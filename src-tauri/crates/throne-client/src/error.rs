use thiserror::Error;

/// Errors returned by the Throne encrypted RPC client.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ThroneError {
    #[error("not connected to Throne RPC")]
    NotConnected,
    #[error("invalid Throne RPC key: {0}")]
    InvalidKey(String),
    #[error("failed to read Throne key file: {0}")]
    KeyFileIo(String),
    #[error("Throne handshake timed out")]
    HandshakeTimeout,
    #[error("Throne RPC request timed out")]
    Timeout,
    #[error("frame length too short: {0} bytes (minimum 16)")]
    FrameTooShort(u32),
    #[error("frame length too large: {len} bytes (maximum {max})")]
    FrameTooLarge { len: u32, max: usize },
    #[error("frame authentication failed")]
    AuthFailed,
    #[error("frame counter exhausted; connection must be closed")]
    CounterOverflow,
    #[error("transport error: {0}")]
    Transport(String),
    #[error("protocol error: {0}")]
    Protocol(String),
    #[error("JSON error: {0}")]
    Json(String),
    #[error("Throne API error {status} ({code}): {message}")]
    Api {
        status: u16,
        code: String,
        message: String,
    },
    #[error("{0} is not implemented")]
    Unimplemented(&'static str),
}
