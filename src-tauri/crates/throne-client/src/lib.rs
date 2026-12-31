//! Headless Throne API v1 ChaCha20-Poly1305 encrypted local RPC client.

pub mod client;
pub mod crypto;
pub mod error;
pub mod stream;
pub mod transport;
pub mod types;

pub use client::{ClientConfig, ThroneClient};
pub use crypto::{
    derive_session_keys, load_key_file, open_frame, open_frame_parts, parse_key_str, seal_frame,
    DEFAULT_PORT, HELLO_NONCE_LEN, KEY_LEN, MAX_C2S_FRAME_LEN, MAX_S2C_FRAME_LEN, MIN_FRAME_LEN,
    PROTOCOL_VERSION,
};
pub use error::ThroneError;
pub use stream::{EventStreamClient, LogStreamClient};
pub use transport::{RpcErrorBody, RpcRequest, RpcResponse, ThroneConnection, HANDSHAKE_TIMEOUT, IDLE_STALE_AFTER};
pub use types::*;
