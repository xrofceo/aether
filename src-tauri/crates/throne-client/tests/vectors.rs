use std::path::Path;
use std::time::Duration;

use serde::Deserialize;
use serde_json::{json, Value};
use throne_client::{
    derive_session_keys, open_frame, parse_key_str, seal_frame, ClientConfig, EventStreamClient,
    LogStreamClient, ThroneClient, ThroneError, HELLO_NONCE_LEN, KEY_LEN, MAX_C2S_FRAME_LEN,
    MAX_S2C_FRAME_LEN, PROTOCOL_VERSION,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

#[derive(Deserialize)]
struct VectorFile {
    protocol: String,
    cases: Vec<VectorCase>,
}

#[derive(Deserialize)]
struct VectorCase {
    name: String,
    key: String,
    server_hello: String,
    client_hello: String,
    k_c2s: String,
    k_s2c: String,
    frames: Vec<VectorFrame>,
    #[serde(default)]
    invalid: Vec<VectorInvalid>,
}

#[derive(Deserialize)]
struct VectorFrame {
    dir: String,
    counter: u64,
    plaintext: String,
    wire: String,
}

#[derive(Deserialize)]
struct VectorInvalid {
    name: String,
    dir: String,
    counter: u64,
    wire: String,
}

fn load_vectors() -> VectorFile {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../docs/throne-spec/vectors/v1.json");
    let text = std::fs::read_to_string(&path).expect("read vectors/v1.json");
    serde_json::from_str(&text).expect("parse vectors/v1.json")
}

fn decode_hex_arr<const N: usize>(s: &str) -> [u8; N] {
    let bytes = hex::decode(s).expect("valid hex");
    assert_eq!(bytes.len(), N, "hex length mismatch");
    let mut out = [0u8; N];
    out.copy_from_slice(&bytes);
    out
}

#[test]
fn protocol_vectors_v1_pass() {
    let vf = load_vectors();
    assert_eq!(vf.protocol, "throne-api/1");
    assert!(!vf.cases.is_empty());

    let mut total_invalid = 0usize;

    for case in &vf.cases {
        let key = parse_key_str(&case.key).expect("parse vector key");
        let server_hello: [u8; HELLO_NONCE_LEN] = decode_hex_arr(&case.server_hello);
        let client_hello_bytes = hex::decode(&case.client_hello).expect("valid client_hello hex");
        assert_eq!(client_hello_bytes.len(), 1 + HELLO_NONCE_LEN);
        assert_eq!(client_hello_bytes[0], PROTOCOL_VERSION);

        let mut client_nonce = [0u8; HELLO_NONCE_LEN];
        client_nonce.copy_from_slice(&client_hello_bytes[1..]);

        let expected_c2s: [u8; KEY_LEN] = decode_hex_arr(&case.k_c2s);
        let expected_s2c: [u8; KEY_LEN] = decode_hex_arr(&case.k_s2c);
        let (k_c2s, k_s2c) = derive_session_keys(&key, &server_hello, &client_nonce);

        assert_eq!(k_c2s, expected_c2s, "k_c2s mismatch in case '{}'", case.name);
        assert_eq!(k_s2c, expected_s2c, "k_s2c mismatch in case '{}'", case.name);

        for frame in &case.frames {
            let (fkey, max_len) = match frame.dir.as_str() {
                "c2s" => (&k_c2s, MAX_C2S_FRAME_LEN),
                "s2c" => (&k_s2c, MAX_S2C_FRAME_LEN),
                other => panic!("unexpected dir {other}"),
            };
            let expected_wire = hex::decode(&frame.wire).expect("valid wire hex");
            let sealed = seal_frame(fkey, frame.counter, frame.plaintext.as_bytes(), max_len)
                .expect("seal vector frame");
            assert_eq!(
                sealed, expected_wire,
                "sealed wire mismatch in case '{}' dir={} counter={}",
                case.name, frame.dir, frame.counter
            );

            let opened = open_frame(fkey, frame.counter, &expected_wire, max_len)
                .expect("open vector frame");
            assert_eq!(
                opened,
                frame.plaintext.as_bytes(),
                "opened plaintext mismatch in case '{}' dir={} counter={}",
                case.name,
                frame.dir,
                frame.counter
            );
        }

        for inv in &case.invalid {
            total_invalid += 1;
            let (fkey, max_len) = match inv.dir.as_str() {
                "c2s" => (&k_c2s, MAX_C2S_FRAME_LEN),
                "s2c" => (&k_s2c, MAX_S2C_FRAME_LEN),
                other => panic!("unexpected dir {other}"),
            };
            let wire = hex::decode(&inv.wire).expect("valid invalid wire hex");
            let res = open_frame(fkey, inv.counter, &wire, max_len);
            assert!(
                res.is_err(),
                "invalid frame '{}' in case '{}' MUST be rejected",
                inv.name,
                case.name
            );
        }
    }

    assert_eq!(total_invalid, 9, "expected all 9 invalid vector entries");
}

#[test]
fn key_parsing_validation_and_trimming() {
    let valid = "AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8";
    let parsed = parse_key_str(&format!("  \n\t{valid}\r\n  ")).expect("trim valid key");
    let expected: [u8; 32] = core::array::from_fn(|i| i as u8);
    assert_eq!(parsed, expected);

    // Padded base64url must be rejected.
    assert!(matches!(
        parse_key_str(&format!("{valid}=")),
        Err(ThroneError::InvalidKey(_))
    ));
    // Wrong length (31 bytes).
    assert!(matches!(
        parse_key_str("AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHg"),
        Err(ThroneError::InvalidKey(_))
    ));
    // Empty / whitespace only.
    assert!(matches!(parse_key_str("   \n"), Err(ThroneError::InvalidKey(_))));
    // Standard base64 chars '+' / '/' must be rejected by base64url.
    assert!(matches!(
        parse_key_str("+++++++++++++++++++++++++++++++++++++++++++"),
        Err(ThroneError::InvalidKey(_))
    ));
}

async fn run_mock_server_connection(
    mut sock: TcpStream,
    master_key: [u8; KEY_LEN],
    instance: String,
    handler: impl Fn(&Value, u64) -> Value,
) {
    let server_hello = [0xA5u8; HELLO_NONCE_LEN];
    sock.write_all(&server_hello).await.unwrap();
    sock.flush().await.unwrap();

    let mut client_hello = [0u8; 1 + HELLO_NONCE_LEN];
    sock.read_exact(&mut client_hello).await.unwrap();
    assert_eq!(client_hello[0], PROTOCOL_VERSION);

    let mut client_nonce = [0u8; HELLO_NONCE_LEN];
    client_nonce.copy_from_slice(&client_hello[1..]);
    let (k_c2s, k_s2c) = derive_session_keys(&master_key, &server_hello, &client_nonce);

    let mut c2s_counter = 0u64;
    let mut s2c_counter = 0u64;
    let _ = &instance;

    loop {
        let mut len_bytes = [0u8; 4];
        if sock.read_exact(&mut len_bytes).await.is_err() {
            break;
        }
        let len = u32::from_be_bytes(len_bytes) as usize;
        let mut sealed = vec![0u8; len];
        if sock.read_exact(&mut sealed).await.is_err() {
            break;
        }
        let mut wire = Vec::with_capacity(4 + len);
        wire.extend_from_slice(&len_bytes);
        wire.extend_from_slice(&sealed);

        let pt = open_frame(&k_c2s, c2s_counter, &wire, MAX_C2S_FRAME_LEN)
            .expect("server opens valid client frame");
        c2s_counter += 1;

        let req_json: Value = serde_json::from_slice(&pt).expect("valid request JSON");
        let resp_json = handler(&req_json, c2s_counter - 1);
        let resp_bytes = serde_json::to_vec(&resp_json).unwrap();
        let resp_wire =
            seal_frame(&k_s2c, s2c_counter, &resp_bytes, MAX_S2C_FRAME_LEN).expect("seal resp");
        s2c_counter += 1;

        if sock.write_all(&resp_wire).await.is_err() {
            break;
        }
        let _ = sock.flush().await;
    }
}

#[tokio::test]
async fn loopback_rpc_and_separate_event_log_sockets() {
    let key = parse_key_str("bljyVf7GZBkFc4ehd35siy7LduS9QD-st76wDYoRFsE").unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let instance = "9f2c01d4a7be3355".to_string();

    let server_task = tokio::spawn({
        let instance = instance.clone();
        async move {
            let mut accepts = 0usize;
            while accepts < 3 {
                let (sock, _) = listener.accept().await.unwrap();
                accepts += 1;
                let inst = instance.clone();
                tokio::spawn(async move {
                    run_mock_server_connection(sock, key, inst.clone(), |req, idx| {
                        let path = req.get("path").and_then(Value::as_str).unwrap_or("");
                        match path {
                            "/v1/status" => json!({
                                "status": 200,
                                "body": {
                                    "state": "running",
                                    "profile": {
                                        "id": 12,
                                        "group": 3,
                                        "name": "DE Frankfurt",
                                        "type": "vless",
                                        "address": "de1.example.com:443",
                                        "latency_ms": 85,
                                        "running": true
                                    },
                                    "last_profile_id": 12,
                                    "tun": false,
                                    "tun_conflict": null,
                                    "system_proxy": false,
                                    "route": { "id": 1, "name": "Default", "active": true },
                                    "kill_switch": "off",
                                    "core": true,
                                    "inbound": { "enabled": true, "address": "127.0.0.1", "port": 2080 },
                                    "version": "1.4.0",
                                    "capabilities": { "tun": true, "kill_switch": true, "headless": true },
                                    "restart_needed": false,
                                    "degraded": null
                                }
                            }),
                            "/v1/events" => {
                                if idx == 0 {
                                    json!({
                                        "status": 200,
                                        "body": {
                                            "instance": inst,
                                            "cursor": 5,
                                            "changes": ["status", "profiles"]
                                        }
                                    })
                                } else {
                                    let q = req.get("query").and_then(Value::as_object).unwrap();
                                    assert_eq!(q.get("instance").and_then(Value::as_str), Some(inst.as_str()));
                                    assert_eq!(q.get("after").and_then(Value::as_str), Some("5"));
                                    json!({
                                        "status": 200,
                                        "body": {
                                            "instance": inst,
                                            "cursor": 6,
                                            "changes": ["groups"]
                                        }
                                    })
                                }
                            }
                            "/v1/logs" => json!({
                                "status": 200,
                                "body": {
                                    "instance": inst,
                                    "cursor": 42,
                                    "more": false,
                                    "dropped": 0,
                                    "lines": [
                                        { "seq": 42, "time": 1760000001, "text": "hello throne" }
                                    ]
                                }
                            }),
                            _ => json!({
                                "status": 404,
                                "error": { "code": "not_found", "message": "not found" }
                            }),
                        }
                    })
                    .await;
                });
            }
        }
    });

    let cfg = ClientConfig::localhost(addr.port(), key);
    let rpc = ThroneClient::new(cfg.clone());
    let mut events = EventStreamClient::new(cfg.clone());
    let mut logs = LogStreamClient::new(cfg);

    // Concurrent calls confirm RPC, EventStream, and LogStream use distinct sockets.
    let status = rpc.get_status().await.expect("get_status");
    assert_eq!(status.state, "running");
    assert_eq!(status.profile.as_ref().unwrap().id, 12);
    assert!(status.capabilities.headless);
    assert_eq!(status.inbound.as_ref().unwrap().port, 2080);

    let ev1 = events.next_events(1).await.expect("next_events #1");
    assert_eq!(ev1.instance, instance);
    assert_eq!(ev1.cursor, 5);
    assert_eq!(ev1.changes, vec!["status", "profiles"]);

    let ev2 = events.next_events(1).await.expect("next_events #2");
    assert_eq!(ev2.cursor, 6);
    assert_eq!(ev2.changes, vec!["groups"]);

    let log_resp = logs.next_logs(100, 1).await.expect("next_logs");
    assert_eq!(log_resp.cursor, 42);
    assert_eq!(log_resp.lines.len(), 1);
    assert_eq!(log_resp.lines[0].text, "hello throne");

    let api_err = rpc
        .request_json("GET", "/v1/does-not-exist", None, None, Duration::from_secs(2))
        .await
        .unwrap_err();
    assert!(matches!(
        api_err,
        ThroneError::Api {
            status: 404,
            code,
            ..
        } if code == "not_found"
    ));

    server_task.await.unwrap();
}

#[tokio::test]
async fn rpc_client_reconnects_once_on_broken_transport() {
    let key = parse_key_str("AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8").unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();

    let server_task = tokio::spawn(async move {
        // First connection completes handshake, answers once, then drops.
        let (sock1, _) = listener.accept().await.unwrap();
        let server_hello = [0x01u8; HELLO_NONCE_LEN];
        let mut s1 = sock1;
        s1.write_all(&server_hello).await.unwrap();
        let mut ch = [0u8; 1 + HELLO_NONCE_LEN];
        s1.read_exact(&mut ch).await.unwrap();
        // Wait until client sends the first frame, then close without responding.
        let mut header = [0u8; 4];
        s1.read_exact(&mut header).await.unwrap();
        drop(s1);

        // Second connection succeeds cleanly.
        let (sock2, _) = listener.accept().await.unwrap();
        run_mock_server_connection(sock2, key, "inst2".to_string(), |_req, _idx| {
            json!({
                "status": 200,
                "body": { "state": "idle", "core": true }
            })
        })
        .await;
    });

    let rpc = ThroneClient::new(ClientConfig::localhost(addr.port(), key));
    let status = rpc.get_status().await.expect("reconnect succeeds on retry");
    assert_eq!(status.state, "idle");
    assert!(status.core);
    drop(rpc);

    server_task.await.unwrap();
}
