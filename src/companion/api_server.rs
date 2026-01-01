use std::fs;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crate::companion::brain_guardian::BrainGuardian;
use crate::companion::inbox_eater::process_inbox_once;
use crate::companion::ui_shell::{apply_outer_gui_update, undo_outer_gui_update};
use crate::companion::{json_escape, json_extract_string};

pub struct ApiServerHandle {
    pub local_addr: SocketAddr,
    stop: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
}

impl ApiServerHandle {
    pub fn addr(&self) -> String {
        self.local_addr.to_string()
    }

    pub fn shutdown(mut self) {
        self.stop.store(true, Ordering::SeqCst);
        let _ = TcpStream::connect_timeout(&self.local_addr, Duration::from_millis(50));
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}

impl Drop for ApiServerHandle {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        let _ = TcpStream::connect_timeout(&self.local_addr, Duration::from_millis(50));
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}

pub fn start_local_api_server(
    shared: Arc<Mutex<BrainGuardian>>,
    bind_addr: &str,
) -> Result<ApiServerHandle, String> {
    let listener = TcpListener::bind(bind_addr)
        .map_err(|e| format!("bind local api server {bind_addr}: {e}"))?;
    let addr = listener
        .local_addr()
        .map_err(|e| format!("local_addr: {e}"))?;
    let _ = listener.set_nonblocking(true);

    let stop = Arc::new(AtomicBool::new(false));
    let stop_bg = Arc::clone(&stop);

    let join = thread::spawn(move || {
        while !stop_bg.load(Ordering::SeqCst) {
            match listener.accept() {
                Ok((mut stream, _)) => {
                    let _ = stream.set_nonblocking(false);
                    let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
                    handle_client(&mut stream, &shared);
                }
                Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(10));
                }
                Err(_) => break,
            }
        }
    });

    Ok(ApiServerHandle {
        local_addr: addr,
        stop,
        join: Some(join),
    })
}

fn read_http_request(stream: &mut TcpStream) -> Option<(String, String, String)> {
    let mut buf = Vec::with_capacity(4096);
    let mut chunk = [0u8; 2048];
    let mut header_end = None;

    for _ in 0..32 {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                buf.extend_from_slice(&chunk[..n]);
                if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                    header_end = Some(pos + 4);
                    break;
                }
                if buf.len() > 256 * 1024 {
                    break;
                }
            }
            Err(_) => break,
        }
    }

    let hdr_end = header_end?;
    let hdr_str = String::from_utf8_lossy(&buf[..hdr_end]).into_owned();
    let mut lines = hdr_str.lines();
    let first = lines.next()?.trim().to_string();
    let mut parts = first.split_whitespace();
    let method = parts.next()?.to_string();
    let path = parts.next()?.split('?').next()?.to_string();

    let mut content_len = 0usize;
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            if k.trim().eq_ignore_ascii_case("content-length") {
                content_len = v.trim().parse::<usize>().unwrap_or(0).min(1024 * 1024);
            }
        }
    }

    while buf.len() < hdr_end + content_len {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => buf.extend_from_slice(&chunk[..n]),
            Err(_) => break,
        }
    }

    let body_end = (hdr_end + content_len).min(buf.len());
    let body = String::from_utf8_lossy(&buf[hdr_end..body_end]).into_owned();
    Some((method, path, body))
}

fn write_http_response(
    stream: &mut TcpStream,
    status: &str,
    content_type: &str,
    body: &[u8],
) {
    let header = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(header.as_bytes());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}

fn handle_client(stream: &mut TcpStream, shared: &Arc<Mutex<BrainGuardian>>) {
    let Some((method, path, body)) = read_http_request(stream) else {
        return;
    };

    if path == "/api/admin/wipe" || (method == "DELETE" && path == "/api/backups") {
        let msg = br#"{"ok":false,"error":"Locked 0444 brain backups can NEVER be wiped over API."}"#;
        write_http_response(stream, "403 Forbidden", "application/json", msg);
        return;
    }

    match (method.as_str(), path.as_str()) {
        ("GET", "/") => {
            let html = {
                let guard = shared.lock().unwrap_or_else(|e| e.into_inner());
                let p = guard.home_dir.join("ui").join("grandma_shell.html");
                fs::read_to_string(p).unwrap_or_else(|_| {
                    "<html><body><h1>Poplet</h1><p>Friendly Helper</p></body></html>"
                        .to_string()
                })
            };
            write_http_response(
                stream,
                "200 OK",
                "text/html; charset=utf-8",
                html.as_bytes(),
            );
        }
        ("GET", "/api/status") => {
            let json = {
                let mut guard = shared.lock().unwrap_or_else(|e| e.into_inner());
                let tele = guard.telemetry_snapshot();
                let chat_items: Vec<String> = guard
                    .chat_log
                    .iter()
                    .rev()
                    .take(20)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .map(|m| {
                        format!(
                            "{{\"speaker\":\"{}\",\"text\":\"{}\"}}",
                            json_escape(&m.speaker),
                            json_escape(&m.text)
                        )
                    })
                    .collect();
                format!(
                    "{{\"ok\":true,\"backup_mode_octal\":\"0444\",\"locked_backups\":{},\"vault_code\":\"{}\",\"wiki_concepts_known\":{},\"step_t\":{},\"chat_log\":[{}]}}",
                    tele.locked_backups_count,
                    json_escape(&tele.latest_vault_code),
                    tele.wiki_concepts_known,
                    tele.step_t,
                    chat_items.join(",")
                )
            };
            write_http_response(stream, "200 OK", "application/json", json.as_bytes());
        }
        ("POST", "/api/chat") => {
            let text = json_extract_string(&body, "text").unwrap_or_default();
            let reply = {
                let mut guard = shared.lock().unwrap_or_else(|e| e.into_inner());
                guard.answer_query(&text)
            };
            let json = format!("{{\"ok\":true,\"reply\":\"{}\"}}", json_escape(&reply));
            write_http_response(stream, "200 OK", "application/json", json.as_bytes());
        }
        ("POST", "/api/feedback") => {
            let love = body.contains("true");
            let msg = {
                let mut guard = shared.lock().unwrap_or_else(|e| e.into_inner());
                guard.apply_steward_feedback(love)
            };
            let json = format!("{{\"ok\":true,\"message\":\"{}\"}}", json_escape(&msg));
            write_http_response(stream, "200 OK", "application/json", json.as_bytes());
        }
        ("POST", "/api/inbox") => {
            let res = {
                let mut guard = shared.lock().unwrap_or_else(|e| e.into_inner());
                process_inbox_once(&mut guard)
            };
            match res {
                Ok(rep) => {
                    let json = format!(
                        "{{\"ok\":true,\"user_files_archived\":{},\"ephemeral_shards_deleted\":{},\"wiki_records_indexed\":{},\"bytes_digested\":{}}}",
                        rep.user_files_archived,
                        rep.ephemeral_shards_deleted,
                        rep.wiki_records_indexed,
                        rep.bytes_digested
                    );
                    write_http_response(stream, "200 OK", "application/json", json.as_bytes());
                }
                Err(e) => {
                    let json = format!("{{\"ok\":false,\"error\":\"{}\"}}", json_escape(&e));
                    write_http_response(
                        stream,
                        "500 Internal Server Error",
                        "application/json",
                        json.as_bytes(),
                    );
                }
            }
        }
        ("POST", "/api/speak") => {
            let res = {
                let guard = shared.lock().unwrap_or_else(|e| e.into_inner());
                guard.synthesize_voice_to_wav()
            };
            match res {
                Ok(p) => {
                    let json = format!(
                        "{{\"ok\":true,\"wav_path\":\"{}\"}}",
                        json_escape(&p.display().to_string())
                    );
                    write_http_response(stream, "200 OK", "application/json", json.as_bytes());
                }
                Err(e) => {
                    let json = format!("{{\"ok\":false,\"error\":\"{}\"}}", json_escape(&e));
                    write_http_response(
                        stream,
                        "500 Internal Server Error",
                        "application/json",
                        json.as_bytes(),
                    );
                }
            }
        }
        ("POST", "/api/song") => {
            let res = {
                let mut guard = shared.lock().unwrap_or_else(|e| e.into_inner());
                guard.compose_song_to_wav()
            };
            match res {
                Ok(p) => {
                    let json = format!(
                        "{{\"ok\":true,\"wav_path\":\"{}\"}}",
                        json_escape(&p.display().to_string())
                    );
                    write_http_response(stream, "200 OK", "application/json", json.as_bytes());
                }
                Err(e) => {
                    let json = format!("{{\"ok\":false,\"error\":\"{}\"}}", json_escape(&e));
                    write_http_response(
                        stream,
                        "500 Internal Server Error",
                        "application/json",
                        json.as_bytes(),
                    );
                }
            }
        }
        ("POST", "/api/update_ui") => {
            let home_dir = {
                let guard = shared.lock().unwrap_or_else(|e| e.into_inner());
                guard.home_dir.clone()
            };
            match apply_outer_gui_update(&home_dir, &home_dir.join("updates")) {
                Ok(files) => {
                    let json = format!("{{\"ok\":true,\"updated_count\":{}}}", files.len());
                    write_http_response(stream, "200 OK", "application/json", json.as_bytes());
                }
                Err(e) => {
                    let json = format!("{{\"ok\":false,\"error\":\"{}\"}}", json_escape(&e));
                    write_http_response(stream, "400 Bad Request", "application/json", json.as_bytes());
                }
            }
        }
        ("POST", "/api/undo_ui") => {
            let home_dir = {
                let guard = shared.lock().unwrap_or_else(|e| e.into_inner());
                guard.home_dir.clone()
            };
            match undo_outer_gui_update(&home_dir) {
                Ok(()) => {
                    write_http_response(stream, "200 OK", "application/json", br#"{"ok":true}"#);
                }
                Err(e) => {
                    let json = format!("{{\"ok\":false,\"error\":\"{}\"}}", json_escape(&e));
                    write_http_response(stream, "400 Bad Request", "application/json", json.as_bytes());
                }
            }
        }
        _ => {
            write_http_response(
                stream,
                "404 Not Found",
                "application/json",
                br#"{"ok":false,"error":"Not Found"}"#,
            );
        }
    }
}
