use std::collections::HashMap;
use std::io::Cursor;
use std::process::Stdio;
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, Command};
use tokio::sync::{broadcast, Mutex};
use qrcode::QrCode;
use image::Luma;
use crate::formatting::to_ascii_escaped_json;

pub struct DeviceSession {
    pub device_id: String,
    pub device_key: Arc<Mutex<Option<String>>>,
    pub stdin: Arc<Mutex<Option<ChildStdin>>>,
    pub child: Arc<Mutex<Option<Child>>>,
    pub latest_qr_png: Arc<Mutex<Option<Vec<u8>>>>,
    pub latest_qr_raw: Arc<Mutex<Option<String>>>,
    pub status: Arc<Mutex<String>>,
    pub event_tx: broadcast::Sender<String>,
    pub last_activity: Arc<Mutex<std::time::Instant>>,
}

pub type DeviceRegistry = Arc<Mutex<HashMap<String, Arc<DeviceSession>>>>;

pub async fn close_session(registry: DeviceRegistry, device_id: &str) {
    let session = {
        let mut reg = registry.lock().await;
        reg.remove(device_id)
    };
    if let Some(session) = session {
        let _ = session.stdin.lock().await.take();
        if let Some(mut child) = session.child.lock().await.take() {
            let _ = child.kill().await;
        }
        eprintln!("[session] Closed session: {}", device_id);
    }
}

pub async fn cleanup_idle_sessions(registry: DeviceRegistry) {
    let idle_timeout = std::time::Duration::from_secs(30 * 60);
    loop {
        tokio::time::sleep(tokio::time::Duration::from_secs(5 * 60)).await;
        let idle_ids: Vec<String> = {
            let reg = registry.lock().await;
            let now = std::time::Instant::now();
            reg.iter()
                .filter_map(|(id, session)| {
                    session.last_activity.try_lock().ok().and_then(|last| {
                        if now.duration_since(*last) > idle_timeout {
                            Some(id.clone())
                        } else {
                            None
                        }
                    })
                })
                .collect()
        };
        for id in idle_ids {
            eprintln!("[session] Closing idle session: {}", id);
            close_session(registry.clone(), &id).await;
        }
    }
}

pub fn generate_qr_png(content: &str) -> Result<Vec<u8>, Box<dyn std::error::Error + Send + Sync>> {
    let code = QrCode::new(content.as_bytes())?;
    let image = code.render::<Luma<u8>>().min_dimensions(200, 200).build();
    let mut bytes: Vec<u8> = Vec::new();
    image::DynamicImage::ImageLuma8(image).write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Png)?;
    Ok(bytes)
}

pub async fn update_device_key(session: &Arc<DeviceSession>, key: &str) {
    if key.is_empty() {
        return;
    }
    let should_notify = {
        let mut guard = session.device_key.lock().await;
        if guard.as_deref() != Some(key) {
            *guard = Some(key.to_string());
            true
        } else {
            false
        }
    };

    if should_notify {
        let mut stdin_guard = session.stdin.lock().await;
        if let Some(stdin) = stdin_guard.as_mut() {
            let cmd = serde_json::json!({
                "action": "set_key",
                "key": key
            });
            let mut line = cmd.to_string();
            line.push('\n');
            let _ = stdin.write_all(line.as_bytes()).await;
            let _ = stdin.flush().await;
        }
    }
}

pub async fn get_or_create_device(
    registry: DeviceRegistry,
    device_id: String,
    device_key_opt: Option<String>,
) -> Arc<DeviceSession> {
    let mut reg = registry.lock().await;
    if let Some(session) = reg.get(&device_id) {
        *session.last_activity.lock().await = std::time::Instant::now();
        if let Some(key) = &device_key_opt {
            let s = session.clone();
            let k = key.clone();
            tokio::spawn(async move {
                update_device_key(&s, &k).await;
            });
        }
        return session.clone();
    }

    let (tx, _) = broadcast::channel(64);
    let session = Arc::new(DeviceSession {
        device_id: device_id.clone(),
        device_key: Arc::new(Mutex::new(device_key_opt.clone())),
        stdin: Arc::new(Mutex::new(None)),
        child: Arc::new(Mutex::new(None)),
        latest_qr_png: Arc::new(Mutex::new(None)),
        latest_qr_raw: Arc::new(Mutex::new(None)),
        status: Arc::new(Mutex::new("initializing".to_string())),
        event_tx: tx,
        last_activity: Arc::new(Mutex::new(std::time::Instant::now())),
    });

    reg.insert(device_id.clone(), session.clone());

    let node_path = std::env::var("NODE_PATH").unwrap_or_else(|_| {
        if std::path::Path::new("/Users/lacorte/.nvm/versions/node/v24.16.0/bin/node").exists() {
            "/Users/lacorte/.nvm/versions/node/v24.16.0/bin/node".to_string()
        } else {
            "node".to_string()
        }
    });
    let current_dir = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
    let script_path = current_dir.join("node-bridge").join("bridge.js");

    let mut cmd = Command::new(&node_path);
    cmd.arg("--max-old-space-size=256")
        .arg(&script_path)
        .arg(&device_id);
    if let Some(k) = &device_key_opt {
        cmd.arg(k);
    }
    cmd.stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit());

    let mut child: Child = cmd
        .spawn()
        .expect("Failed to spawn node baileys bridge process");

    let child_stdin = child.stdin.take().expect("Failed to open child stdin");
    let child_stdout = child.stdout.take().expect("Failed to open child stdout");
    *session.stdin.lock().await = Some(child_stdin);
    *session.child.lock().await = Some(child);
    let session_clone = session.clone();

    tokio::spawn(async move {
        let mut reader = BufReader::new(child_stdout).lines();
        while let Ok(Some(line)) = reader.next_line().await {
            eprintln!("[bridge] {}", line);
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&line) {
                let msg_type = v.get("type").and_then(|t| t.as_str()).unwrap_or("");
                match msg_type {
                    "qr" => {
                        if let Some(qr_str) = v.get("qr").and_then(|q| q.as_str()) {
                            *session_clone.latest_qr_raw.lock().await = Some(qr_str.to_string());
                            if let Ok(png_bytes) = generate_qr_png(qr_str) {
                                *session_clone.latest_qr_png.lock().await = Some(png_bytes);
                            }
                            *session_clone.status.lock().await = "qr_ready".to_string();
                            let _ = session_clone.event_tx.send(to_ascii_escaped_json(&v));
                        }
                    }
                    "connection" => {
                        let status = v.get("status").and_then(|s| s.as_str()).unwrap_or("");
                        if status == "open" {
                            *session_clone.status.lock().await = "connected".to_string();
                            *session_clone.latest_qr_png.lock().await = None;
                            *session_clone.latest_qr_raw.lock().await = None;
                        } else if status == "close" {
                            *session_clone.status.lock().await = "disconnected".to_string();
                        }
                        let _ = session_clone.event_tx.send(to_ascii_escaped_json(&v));
                    }
                    _ => {
                        let _ = session_clone.event_tx.send(to_ascii_escaped_json(&v));
                    }
                }
            }
        }
    });

    session
}
