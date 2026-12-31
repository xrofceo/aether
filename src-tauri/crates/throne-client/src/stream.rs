use std::collections::BTreeMap;
use std::time::Duration;

use serde::de::DeserializeOwned;

use crate::client::ClientConfig;
use crate::error::ThroneError;
use crate::transport::{RpcRequest, ThroneConnection};
use crate::types::{EventsResponse, LogsResponse};

const STREAM_TIMEOUT_MARGIN_SECS: u64 = 15;

async fn send_stream_request<T: DeserializeOwned>(
    config: &ClientConfig,
    conn_slot: &mut Option<ThroneConnection>,
    req: &RpcRequest,
    read_timeout: Duration,
) -> Result<T, ThroneError> {
    for attempt in 0..2 {
        let needs_connect = match conn_slot.as_ref() {
            None => true,
            Some(c) => c.is_idle_stale(),
        };
        if needs_connect {
            *conn_slot = None;
            let conn = ThroneConnection::connect(&config.addr(), config.key).await?;
            *conn_slot = Some(conn);
        }

        let conn = conn_slot.as_mut().expect("connection initialized above");
        match conn.request(req, read_timeout).await {
            Ok(resp) => {
                if (200..300).contains(&resp.status) {
                    return serde_json::from_value(resp.body)
                        .map_err(|e| ThroneError::Json(e.to_string()));
                }
                if let Some(err) = resp.error {
                    return Err(ThroneError::Api {
                        status: resp.status,
                        code: err.code,
                        message: err.message,
                    });
                }
                return Err(ThroneError::Api {
                    status: resp.status,
                    code: "unknown".to_string(),
                    message: format!("HTTP {} with no error payload", resp.status),
                });
            }
            Err(err) => {
                *conn_slot = None;
                if attempt == 0 && matches!(err, ThroneError::Transport(_)) {
                    continue;
                }
                return Err(err);
            }
        }
    }
    unreachable!("loop returns on attempt 0 or 1")
}

/// Dedicated long-poll client for `GET /v1/events` on its own TCP socket.
pub struct EventStreamClient {
    config: ClientConfig,
    conn: Option<ThroneConnection>,
    instance: Option<String>,
    cursor: u64,
}

impl EventStreamClient {
    pub fn new(config: ClientConfig) -> Self {
        Self {
            config,
            conn: None,
            instance: None,
            cursor: 0,
        }
    }

    pub fn instance(&self) -> Option<&str> {
        self.instance.as_deref()
    }

    pub fn cursor(&self) -> u64 {
        self.cursor
    }

    pub fn reset_cursor(&mut self) {
        self.instance = None;
        self.cursor = 0;
    }

    pub async fn next_events(&mut self, timeout_secs: u64) -> Result<EventsResponse, ThroneError> {
        let mut query = BTreeMap::new();
        query.insert("timeout".to_string(), timeout_secs.to_string());
        if let Some(ref instance) = self.instance {
            query.insert("instance".to_string(), instance.clone());
            query.insert("after".to_string(), self.cursor.to_string());
        }
        let req = RpcRequest::new("GET", "/v1/events", Some(query), None);
        let read_timeout = Duration::from_secs(timeout_secs.saturating_add(STREAM_TIMEOUT_MARGIN_SECS));

        let resp: EventsResponse =
            send_stream_request(&self.config, &mut self.conn, &req, read_timeout).await?;
        self.instance = Some(resp.instance.clone());
        self.cursor = resp.cursor;
        Ok(resp)
    }
}

/// Dedicated long-poll client for `GET /v1/logs` on its own TCP socket.
pub struct LogStreamClient {
    config: ClientConfig,
    conn: Option<ThroneConnection>,
    instance: Option<String>,
    cursor: u64,
}

impl LogStreamClient {
    pub fn new(config: ClientConfig) -> Self {
        Self {
            config,
            conn: None,
            instance: None,
            cursor: 0,
        }
    }

    pub fn instance(&self) -> Option<&str> {
        self.instance.as_deref()
    }

    pub fn cursor(&self) -> u64 {
        self.cursor
    }

    pub fn reset_cursor(&mut self) {
        self.instance = None;
        self.cursor = 0;
    }

    pub async fn next_logs(
        &mut self,
        limit: u32,
        timeout_secs: u64,
    ) -> Result<LogsResponse, ThroneError> {
        let mut query = BTreeMap::new();
        query.insert("limit".to_string(), limit.to_string());
        query.insert("timeout".to_string(), timeout_secs.to_string());
        if let Some(ref instance) = self.instance {
            query.insert("instance".to_string(), instance.clone());
            query.insert("after".to_string(), self.cursor.to_string());
        }
        let req = RpcRequest::new("GET", "/v1/logs", Some(query), None);
        let read_timeout = Duration::from_secs(timeout_secs.saturating_add(STREAM_TIMEOUT_MARGIN_SECS));

        let resp: LogsResponse =
            send_stream_request(&self.config, &mut self.conn, &req, read_timeout).await?;
        self.instance = Some(resp.instance.clone());
        self.cursor = resp.cursor;
        Ok(resp)
    }
}
