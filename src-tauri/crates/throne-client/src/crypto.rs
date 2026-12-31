use std::path::Path;

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
use hmac::{Hmac, Mac};
use sha2::Sha256;

use crate::error::ThroneError;

type HmacSha256 = Hmac<Sha256>;

pub const PROTOCOL_VERSION: u8 = 0x01;
pub const DEFAULT_PORT: u16 = 9095;
pub const KEY_LEN: usize = 32;
pub const HELLO_NONCE_LEN: usize = 16;
pub const MIN_FRAME_LEN: usize = 16;
pub const MAX_C2S_FRAME_LEN: usize = 1_048_576;
pub const MAX_S2C_FRAME_LEN: usize = 67_108_864;

const C2S_LABEL: &[u8] = b"throne-api/1 c2s";
const S2C_LABEL: &[u8] = b"throne-api/1 s2c";

/// Parses an unpadded base64url (RFC 4648 §5) 32-byte Throne key, ignoring surrounding whitespace.
pub fn parse_key_str(text: &str) -> Result<[u8; KEY_LEN], ThroneError> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err(ThroneError::InvalidKey("key is empty".to_string()));
    }
    let decoded = URL_SAFE_NO_PAD
        .decode(trimmed)
        .map_err(|e| ThroneError::InvalidKey(format!("invalid base64url: {e}")))?;
    if decoded.len() != KEY_LEN {
        return Err(ThroneError::InvalidKey(format!(
            "expected {KEY_LEN} bytes, got {}",
            decoded.len()
        )));
    }
    let mut key = [0u8; KEY_LEN];
    key.copy_from_slice(&decoded);
    Ok(key)
}

/// Reads and parses a Throne API key from disk.
pub fn load_key_file(path: &Path) -> Result<[u8; KEY_LEN], ThroneError> {
    let content = std::fs::read_to_string(path)
        .map_err(|e| ThroneError::KeyFileIo(format!("{}: {e}", path.display())))?;
    parse_key_str(&content)
}

/// Derives `(k_c2s, k_s2c)` via HMAC-SHA256 from the master key and both 16-byte hellos.
pub fn derive_session_keys(
    master_key: &[u8; KEY_LEN],
    server_hello: &[u8; HELLO_NONCE_LEN],
    client_nonce: &[u8; HELLO_NONCE_LEN],
) -> ([u8; KEY_LEN], [u8; KEY_LEN]) {
    let derive = |label: &[u8]| -> [u8; KEY_LEN] {
        let mut mac = <HmacSha256 as Mac>::new_from_slice(master_key)
            .expect("HMAC-SHA256 accepts any key length");
        mac.update(label);
        mac.update(server_hello);
        mac.update(client_nonce);
        let bytes = mac.finalize().into_bytes();
        let mut out = [0u8; KEY_LEN];
        out.copy_from_slice(&bytes);
        out
    };

    (derive(C2S_LABEL), derive(S2C_LABEL))
}

#[inline]
fn build_nonce(counter: u64) -> Nonce {
    let mut nonce = [0u8; 12];
    nonce[4..12].copy_from_slice(&counter.to_be_bytes());
    *Nonce::from_slice(&nonce)
}

/// Seals a plaintext frame as `u32_be(sealed_len) || ChaCha20-Poly1305(plaintext, aad=len_bytes)`.
pub fn seal_frame(
    key: &[u8; KEY_LEN],
    counter: u64,
    plaintext: &[u8],
    max_len: usize,
) -> Result<Vec<u8>, ThroneError> {
    let sealed_len = plaintext.len().checked_add(MIN_FRAME_LEN).ok_or_else(|| {
        ThroneError::FrameTooLarge {
            len: u32::MAX,
            max: max_len,
        }
    })?;
    if sealed_len > max_len {
        return Err(ThroneError::FrameTooLarge {
            len: sealed_len.min(u32::MAX as usize) as u32,
            max: max_len,
        });
    }
    let len_u32 = u32::try_from(sealed_len).map_err(|_| ThroneError::FrameTooLarge {
        len: u32::MAX,
        max: max_len,
    })?;
    let len_bytes = len_u32.to_be_bytes();

    let cipher = ChaCha20Poly1305::new(Key::from_slice(key));
    let nonce = build_nonce(counter);
    let sealed = cipher
        .encrypt(
            &nonce,
            Payload {
                msg: plaintext,
                aad: &len_bytes,
            },
        )
        .map_err(|_| ThroneError::Protocol("ChaCha20-Poly1305 encryption failed".to_string()))?;

    let mut wire = Vec::with_capacity(4 + sealed.len());
    wire.extend_from_slice(&len_bytes);
    wire.extend_from_slice(&sealed);
    Ok(wire)
}

/// Validates the frame length header and opens a sealed payload using constant-time AEAD verification.
pub fn open_frame_parts(
    key: &[u8; KEY_LEN],
    counter: u64,
    len_bytes: [u8; 4],
    sealed: &[u8],
    max_len: usize,
) -> Result<Vec<u8>, ThroneError> {
    let len = u32::from_be_bytes(len_bytes);
    if (len as usize) < MIN_FRAME_LEN {
        return Err(ThroneError::FrameTooShort(len));
    }
    if (len as usize) > max_len {
        return Err(ThroneError::FrameTooLarge { len, max: max_len });
    }
    if sealed.len() != len as usize {
        return Err(ThroneError::Protocol(format!(
            "frame payload length mismatch: header={len}, actual={}",
            sealed.len()
        )));
    }

    let cipher = ChaCha20Poly1305::new(Key::from_slice(key));
    let nonce = build_nonce(counter);
    cipher
        .decrypt(
            &nonce,
            Payload {
                msg: sealed,
                aad: &len_bytes,
            },
        )
        .map_err(|_| ThroneError::AuthFailed)
}

/// Opens a complete wire frame (`length || sealed`).
pub fn open_frame(
    key: &[u8; KEY_LEN],
    counter: u64,
    wire: &[u8],
    max_len: usize,
) -> Result<Vec<u8>, ThroneError> {
    if wire.len() < 4 {
        return Err(ThroneError::Protocol(format!(
            "frame too short for length header: {} bytes",
            wire.len()
        )));
    }
    let len_bytes = [wire[0], wire[1], wire[2], wire[3]];
    open_frame_parts(key, counter, len_bytes, &wire[4..], max_len)
}
