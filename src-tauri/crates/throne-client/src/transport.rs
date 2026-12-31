use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use rand::rngs::OsRng;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::TcpStream;

use crate::crypto::{
    derive_session_keys, open_frame_parts, seal_frame, HELLO_NONCE_LEN, KEY_LEN,
    MAX_C2S_FRAME_LEN, MAX_S2C_FRAME_LEN, MIN_FRAME_LEN, PROTOCOL_VERSION,
};
use crate::error::ThroneError;

pub const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);
pub const IDLE_STALE_AFTER: Duration = Duration::from_secs(55);

#[derive(Debug, Clone, Serialize)]
pub struct RpcRequest {
    pub method: String,
    pub path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub query: Option<BTreeMap<String, String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub body: Option<Value>,
}

impl RpcRequest {
    pub fn new(
        method: impl Into<String>,
        path: impl Into<String>,
        query: Option<BTreeMap<String, String>>,
        body: Option<Value>,
    ) -> Self {
        Self {
            method: method.into(),
            path: path.into(),
            query,
            body,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct RpcErrorBody {
    pub code: String,
    pub message: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RpcResponse {
    pub status: u16,
    #[serde(default)]
    pub body: Value,
    #[serde(default)]
    pub error: Option<RpcErrorBody>,
}

/// Authenticated ChaCha20-Poly1305 Throne API v1 TCP session.
pub struct ThroneConnection {
    reader: OwnedReadHalf,
    writer: OwnedWriteHalf,
    k_c2s: [u8; KEY_LEN],
    k_s2c: [u8; KEY_LEN],
    c2s_counter: u64,
    s2c_counter: u64,
    last_activity: Instant,
}

impl ThroneConnection {
    /// Opens a TCP connection and exchanges ClientHello/ServerHello simultaneously under a 10s timeout.
    pub async fn connect(addr: &str, key: [u8; KEY_LEN]) -> Result<Self, ThroneError> {
        let stream = tokio::time::timeout(HANDSHAKE_TIMEOUT, TcpStream::connect(addr))
            .await
            .map_err(|_| ThroneError::HandshakeTimeout)?
            .map_err(|e| ThroneError::Transport(format!("connect {addr}: {e}")))?;
        stream
            .set_nodelay(true)
            .map_err(|e| ThroneError::Transport(format!("set_nodelay: {e}")))?;

        let (mut reader, mut writer) = stream.into_split();

        let mut client_nonce = [0u8; HELLO_NONCE_LEN];
        OsRng.fill_bytes(&mut client_nonce);
        let mut client_hello = [0u8; 1 + HELLO_NONCE_LEN];
        client_hello[0] = PROTOCOL_VERSION;
        client_hello[1..].copy_from_slice(&client_nonce);

        let send_hello = async {
            writer
                .write_all(&client_hello)
                .await
                .map_err(|e| ThroneError::Transport(format!("write ClientHello: {e}")))?;
            writer
                .flush()
                .await
                .map_err(|e| ThroneError::Transport(format!("flush ClientHello: {e}")))?;
            Ok::<(), ThroneError>(())
        };

        let recv_hello = async {
            let mut server_hello = [0u8; HELLO_NONCE_LEN];
            reader
                .read_exact(&mut server_hello)
                .await
                .map_err(|e| ThroneError::Transport(format!("read ServerHello: {e}")))?;
            Ok::<[u8; HELLO_NONCE_LEN], ThroneError>(server_hello)
        };

        let ((), server_hello) =
            tokio::time::timeout(HANDSHAKE_TIMEOUT, async { tokio::try_join!(send_hello, recv_hello) })
                .await
                .map_err(|_| ThroneError::HandshakeTimeout)??;

        let (k_c2s, k_s2c) = derive_session_keys(&key, &server_hello, &client_nonce);

        Ok(Self {
            reader,
            writer,
            k_c2s,
            k_s2c,
            c2s_counter: 0,
            s2c_counter: 0,
            last_activity: Instant::now(),
        })
    }

    /// Returns true when the connection is close to the server's 60-second idle limit.
    pub fn is_idle_stale(&self) -> bool {
        self.last_activity.elapsed() >= IDLE_STALE_AFTER
    }

    /// Sends one encrypted JSON RPC request and reads its single encrypted response.
    pub async fn request(
        &mut self,
        req: &RpcRequest,
        read_timeout: Duration,
    ) -> Result<RpcResponse, ThroneError> {
        if self.c2s_counter == u64::MAX || self.s2c_counter == u64::MAX {
            return Err(ThroneError::CounterOverflow);
        }

        let plaintext = serde_json::to_vec(req).map_err(|e| ThroneError::Json(e.to_string()))?;
        let wire = seal_frame(&self.k_c2s, self.c2s_counter, &plaintext, MAX_C2S_FRAME_LEN)?;

        self.writer
            .write_all(&wire)
            .await
            .map_err(|e| ThroneError::Transport(format!("write request frame: {e}")))?;
        self.writer
            .flush()
            .await
            .map_err(|e| ThroneError::Transport(format!("flush request frame: {e}")))?;
        self.c2s_counter += 1;

        let deadline = tokio::time::Instant::now() + read_timeout;

        let mut len_bytes = [0u8; 4];
        tokio::time::timeout_at(deadline, self.reader.read_exact(&mut len_bytes))
            .await
            .map_err(|_| ThroneError::Timeout)?
            .map_err(|e| ThroneError::Transport(format!("read response length: {e}")))?;

        let len = u32::from_be_bytes(len_bytes);
        if (len as usize) < MIN_FRAME_LEN {
            return Err(ThroneError::FrameTooShort(len));
        }
        if (len as usize) > MAX_S2C_FRAME_LEN {
            return Err(ThroneError::FrameTooLarge {
                len,
                max: MAX_S2C_FRAME_LEN,
            });
        }

        let mut sealed = vec![0u8; len as usize];
        tokio::time::timeout_at(deadline, self.reader.read_exact(&mut sealed))
            .await
            .map_err(|_| ThroneError::Timeout)?
            .map_err(|e| ThroneError::Transport(format!("read response body: {e}")))?;

        let resp_bytes = open_frame_parts(
            &self.k_s2c,
            self.s2c_counter,
            len_bytes,
            &sealed,
            MAX_S2C_FRAME_LEN,
        )?;
        self.s2c_counter += 1;
        self.last_activity = Instant::now();

        serde_json::from_slice::<RpcResponse>(&resp_bytes)
            .map_err(|e| ThroneError::Json(format!("invalid response JSON: {e}")))
    }

    #[cfg(test)]
    pub(crate) fn set_counters_for_test(&mut self, c2s: u64, s2c: u64) {
        self.c2s_counter = c2s;
        self.s2c_counter = s2c;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::net::TcpListener;

    #[tokio::test]
    async fn counter_overflow_guard_blocks_wrap() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let key = [0x42u8; KEY_LEN];

        let server = tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.unwrap();
            let mut client_hello = [0u8; 1 + HELLO_NONCE_LEN];
            sock.write_all(&[0x11u8; HELLO_NONCE_LEN]).await.unwrap();
            sock.read_exact(&mut client_hello).await.unwrap();
            // Keep socket open briefly while client checks counter.
            tokio::time::sleep(Duration::from_millis(50)).await;
        });

        let mut conn = ThroneConnection::connect(&addr.to_string(), key)
            .await
            .unwrap();
        let req = RpcRequest::new("GET", "/v1/status", None, None);

        conn.set_counters_for_test(u64::MAX, 0);
        assert_eq!(
            conn.request(&req, Duration::from_secs(2)).await.unwrap_err(),
            ThroneError::CounterOverflow
        );

        conn.set_counters_for_test(0, u64::MAX);
        assert_eq!(
            conn.request(&req, Duration::from_secs(2)).await.unwrap_err(),
            ThroneError::CounterOverflow
        );

        server.await.unwrap();
    }
}
