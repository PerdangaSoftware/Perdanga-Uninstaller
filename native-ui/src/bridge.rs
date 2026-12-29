use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct AppItem {
    pub id: String,
    pub name: String,
    pub publisher: String,
    pub version: String,
    pub size_kb: i64,
    pub install_date: String,
    pub install_location: String,
    pub uninstall_possible: bool,
    pub quiet_uninstall_possible: bool,
    #[serde(default = "default_category")]
    pub category: String,
    #[serde(default = "default_cert_status")]
    pub cert_status: String,
    #[serde(default)]
    pub cert_info: String,
    #[serde(default)]
    pub is_store_app: bool,
    #[serde(default = "default_true")]
    pub is_registered: bool,
    #[serde(default)]
    pub registry_path: String,
    #[serde(default)]
    pub uninstall_string: String,
    #[serde(default)]
    pub quiet_uninstall_string: String,
    #[serde(default)]
    pub arch: String,
    pub icon_base64: String,
}

fn default_category() -> String {
    "apps".to_string()
}

fn default_cert_status() -> String {
    "none".to_string()
}

fn default_true() -> bool {
    true
}

#[allow(dead_code)]
#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct UninstallResult {
    pub app_id: String,
    #[serde(default)]
    pub app_name: String,
    pub status: String,
    pub success: bool,
    pub error: Option<String>,
    #[serde(default)]
    pub items: Option<Vec<UninstallResult>>,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct RegistryPreviewNode {
    pub kind: String,
    pub name: String,
    #[serde(default)]
    pub data: String,
    #[serde(default)]
    pub children: Option<Vec<RegistryPreviewNode>>,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct LeftoverItem {
    pub id: String,
    pub category: String,
    pub kind: String,
    pub path: String,
    #[serde(default)]
    pub value_name: String,
    #[serde(default)]
    pub value_data: String,
    pub confidence: String,
    #[serde(default)]
    pub size_bytes: i64,
    #[serde(default)]
    pub modified_date: String,
    #[serde(default)]
    pub children: Option<Vec<RegistryPreviewNode>>,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ScanLeftoversResponse {
    pub items: Vec<LeftoverItem>,
    #[serde(default)]
    pub total_folders: usize,
    #[serde(default)]
    pub total_files: usize,
    #[serde(default)]
    pub total_file_bytes: i64,
}

#[allow(dead_code)]
#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DeleteFailure {
    pub id: String,
    pub path: String,
    pub error: String,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DeleteLeftoversResult {
    pub deleted_count: usize,
    #[serde(default)]
    pub already_gone_count: usize,
    #[serde(default)]
    pub backup_dir: String,
    pub failed: Vec<DeleteFailure>,
}

#[derive(Serialize)]
struct BridgeRequest {
    id: String,
    cmd: String,
    payload: Option<Value>,
}

#[derive(Deserialize)]
struct BridgeMessage {
    id: String,
    #[serde(rename = "type")]
    msg_type: String,
    data: Value,
}

struct BridgeProcess {
    child: Child,
    stdin: ChildStdin,
}

pub struct BridgeClient {
    process: Mutex<Option<BridgeProcess>>,
    pending: Arc<Mutex<HashMap<String, mpsc::Sender<BridgeMessage>>>>,
    last_stderr: Arc<Mutex<String>>,
    next_id: AtomicU64,
}

impl BridgeClient {
    pub fn new() -> Self {
        Self {
            process: Mutex::new(None),
            pending: Arc::new(Mutex::new(HashMap::new())),
            last_stderr: Arc::new(Mutex::new(String::new())),
            next_id: AtomicU64::new(1),
        }
    }

    pub fn list_apps<F: FnMut(&str)>(&self, mut on_progress: F) -> Result<Vec<AppItem>, String> {
        let data = self.call("list_apps", None, |stage| on_progress(stage))?;
        let apps_val = data
            .get("apps")
            .cloned()
            .ok_or_else(|| "Missing apps array".to_string())?;
        serde_json::from_value(apps_val).map_err(|e| e.to_string())
    }

    pub fn uninstall_and_wait<F: FnMut(&str)>(
        &self,
        app_ids: &[String],
        quiet: bool,
        create_restore_point: bool,
        mut on_progress: F,
    ) -> Result<UninstallResult, String> {
        let data = self.call(
            "uninstall_and_wait",
            Some(json!({
                "appIds": app_ids,
                "quiet": quiet,
                "createRestorePoint": create_restore_point
            })),
            |stage| on_progress(stage),
        )?;
        serde_json::from_value(data).map_err(|e| e.to_string())
    }

    pub fn scan_leftovers<F: FnMut(&str)>(
        &self,
        app_ids: &[String],
        mut on_progress: F,
    ) -> Result<ScanLeftoversResponse, String> {
        let data = self.call(
            "scan_leftovers",
            Some(json!({ "appIds": app_ids, "minConfidence": "Questionable" })),
            |stage| on_progress(stage),
        )?;
        serde_json::from_value(data).map_err(|e| e.to_string())
    }

    pub fn delete_leftovers(&self, junk_ids: &[String]) -> Result<DeleteLeftoversResult, String> {
        let data = self.call(
            "delete_leftovers",
            Some(json!({ "junkIds": junk_ids })),
            |_| {},
        )?;
        serde_json::from_value(data).map_err(|e| e.to_string())
    }

    pub fn cancel(&self) {
        let _ = self.send_fire_and_forget("cancel");
    }

    pub fn shutdown(&self) {
        let mut guard = match self.process.lock() {
            Ok(g) => g,
            Err(_) => return,
        };
        if let Some(mut proc_handle) = guard.take() {
            let req = BridgeRequest {
                id: "shutdown".to_string(),
                cmd: "shutdown".to_string(),
                payload: None,
            };
            if let Ok(line) = serde_json::to_string(&req) {
                let _ = writeln!(proc_handle.stdin, "{line}");
                let _ = proc_handle.stdin.flush();
            }
            for _ in 0..20 {
                if let Ok(Some(_)) = proc_handle.child.try_wait() {
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            let _ = proc_handle.child.kill();
            let _ = proc_handle.child.wait();
        }
    }

    fn send_fire_and_forget(&self, cmd: &str) -> Result<(), String> {
        let mut guard = self.process.lock().map_err(|e| e.to_string())?;
        let Some(proc_handle) = guard.as_mut() else {
            return Ok(());
        };
        let req = BridgeRequest {
            id: self.next_id.fetch_add(1, Ordering::Relaxed).to_string(),
            cmd: cmd.to_string(),
            payload: None,
        };
        let line = serde_json::to_string(&req).map_err(|e| e.to_string())?;
        writeln!(proc_handle.stdin, "{line}").map_err(|e| e.to_string())?;
        proc_handle.stdin.flush().map_err(|e| e.to_string())?;
        Ok(())
    }

    fn call<F: FnMut(&str)>(
        &self,
        cmd: &str,
        payload: Option<Value>,
        mut on_progress: F,
    ) -> Result<Value, String> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed).to_string();
        let (tx, rx) = mpsc::channel();
        {
            let mut pending = self.pending.lock().map_err(|e| e.to_string())?;
            pending.insert(id.clone(), tx);
        }

        if let Err(err) = self.send_request(&id, cmd, payload) {
            if let Ok(mut pending) = self.pending.lock() {
                pending.remove(&id);
            }
            return Err(err);
        }

        loop {
            match rx.recv() {
                Ok(msg) => match msg.msg_type.as_str() {
                    "progress" => {
                        if let Some(stage) = msg
                            .data
                            .get("stage")
                            .and_then(|v| v.as_str())
                            .or_else(|| msg.data.get("status").and_then(|v| v.as_str()))
                        {
                            on_progress(stage);
                        }
                    }
                    "result" => return Ok(msg.data),
                    "error" => {
                        let message = msg
                            .data
                            .get("message")
                            .and_then(|v| v.as_str())
                            .unwrap_or("Unknown bridge error");
                        return Err(message.to_string());
                    }
                    _ => {}
                },
                Err(_) => {
                    let detail = self
                        .last_stderr
                        .lock()
                        .ok()
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty());
                    return Err(match detail {
                        Some(text) => format!("Bridge process terminated: {text}"),
                        None => "Bridge process terminated unexpectedly".to_string(),
                    });
                }
            }
        }
    }

    fn send_request(&self, id: &str, cmd: &str, payload: Option<Value>) -> Result<(), String> {
        let mut guard = self.process.lock().map_err(|e| e.to_string())?;
        let needs_spawn = match guard.as_mut() {
            Some(proc_handle) => matches!(proc_handle.child.try_wait(), Ok(Some(_)) | Err(_)),
            None => true,
        };
        if needs_spawn {
            *guard = Some(self.spawn_bridge()?);
        }

        let proc_handle = guard.as_mut().ok_or("Bridge process unavailable")?;
        let req = BridgeRequest {
            id: id.to_string(),
            cmd: cmd.to_string(),
            payload,
        };
        let line = serde_json::to_string(&req).map_err(|e| e.to_string())?;
        writeln!(proc_handle.stdin, "{line}").map_err(|e| e.to_string())?;
        proc_handle.stdin.flush().map_err(|e| e.to_string())?;
        Ok(())
    }

    fn spawn_bridge(&self) -> Result<BridgeProcess, String> {
        let exe_path = resolve_bridge_executable()?;
        if let Ok(mut err_buf) = self.last_stderr.lock() {
            err_buf.clear();
        }
        let mut command = Command::new(exe_path);
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .creation_flags(CREATE_NO_WINDOW);

        let mut child = command
            .spawn()
            .map_err(|e| format!("Failed to start PerdangaBridge: {e}"))?;
        let stdin = child.stdin.take().ok_or("Failed to open bridge stdin")?;
        let stdout = child.stdout.take().ok_or("Failed to open bridge stdout")?;
        let stderr = child.stderr.take();
        let pending = Arc::clone(&self.pending);

        if let Some(stderr) = stderr {
            let last_stderr = Arc::clone(&self.last_stderr);
            std::thread::spawn(move || {
                let reader = BufReader::new(stderr);
                for line in reader.lines().map_while(Result::ok) {
                    if let Ok(mut buf) = last_stderr.lock() {
                        if buf.len() < 1024 {
                            if !buf.is_empty() {
                                buf.push('\n');
                            }
                            buf.push_str(&line);
                        }
                    }
                }
            });
        }

        std::thread::spawn(move || {
            let reader = BufReader::new(stdout);
            for line_result in reader.lines() {
                let line = match line_result {
                    Ok(l) => l,
                    Err(_) => break,
                };
                if line.trim().is_empty() {
                    continue;
                }
                let msg: BridgeMessage = match serde_json::from_str(&line) {
                    Ok(m) => m,
                    Err(_) => continue,
                };
                let is_terminal = msg.msg_type == "result" || msg.msg_type == "error";
                let sender = {
                    let mut map = match pending.lock() {
                        Ok(m) => m,
                        Err(_) => break,
                    };
                    if is_terminal {
                        map.remove(&msg.id)
                    } else {
                        map.get(&msg.id).cloned()
                    }
                };
                if let Some(tx) = sender {
                    let _ = tx.send(msg);
                }
            }
            if let Ok(mut map) = pending.lock() {
                map.clear();
            }
        });

        Ok(BridgeProcess { child, stdin })
    }
}

fn resolve_bridge_executable() -> Result<PathBuf, String> {
    let current_exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let exe_dir = current_exe.parent().ok_or("Missing executable directory")?;
    let candidates = [
        exe_dir.join("PerdangaBridge.exe"),
        exe_dir.join("../../../release/PerdangaBridge.exe"),
        PathBuf::from("release/PerdangaBridge.exe"),
        PathBuf::from("../release/PerdangaBridge.exe"),
    ];
    candidates
        .into_iter()
        .find(|p| p.exists())
        .ok_or_else(|| "PerdangaBridge.exe not found".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_delete_leftovers_result_with_backup() {
        let json = r#"{"deletedCount":3,"alreadyGoneCount":2,"backupDir":"C:\\Backups\\2026","failed":[]}"#;
        let parsed: DeleteLeftoversResult = serde_json::from_str(json).unwrap();
        assert_eq!(parsed.deleted_count, 3);
        assert_eq!(parsed.already_gone_count, 2);
        assert_eq!(parsed.backup_dir, r"C:\Backups\2026");
        assert!(parsed.failed.is_empty());
    }

    #[test]
    fn parses_uninstall_batch_result() {
        let json = r#"{
            "appId":"a1",
            "appName":"App1",
            "status":"Completed",
            "success":true,
            "error":null,
            "items":[{"appId":"a1","appName":"App1","status":"Completed","success":true,"error":null}]
        }"#;
        let parsed: UninstallResult = serde_json::from_str(json).unwrap();
        assert!(parsed.success);
        assert_eq!(parsed.items.unwrap().len(), 1);
    }
}
