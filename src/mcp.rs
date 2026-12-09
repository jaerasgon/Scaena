//! Minimal MCP server (JSON-RPC 2.0 over stdio, newline-delimited).
//! Started as `scaena mcp`. Every tool call re-reads the project file, so it
//! always agrees with what is open in the app.

use crate::model::*;
use crate::store;
use serde_json::{json, Value};
use std::io::{BufRead, Write};

pub fn run() {
    let stdin = std::io::stdin();
    let mut out = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let Ok(msg) = serde_json::from_str::<Value>(&line) else { continue };
        if let Some(resp) = handle(&msg) {
            let _ = writeln!(out, "{resp}");
            let _ = out.flush();
        }
    }
}

pub fn handle(msg: &Value) -> Option<Value> {
    let id = msg.get("id").cloned();
    let method = msg.get("method")?.as_str()?;
    // Notifications carry no id and get no reply.
    let id = match id {
        Some(i) => i,
        None => return None,
    };
    let result = match method {
        "initialize" => {
            let ver = msg["params"]["protocolVersion"].as_str().unwrap_or("2025-06-18");
            Ok(json!({
                "protocolVersion": ver,
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "scaena", "version": env!("CARGO_PKG_VERSION") },
                "instructions": "Scaena tracks a film's shot list. Scenes have a title, characters, action description, camera angle, movement, duration, VO, music, SFX, stage, style and a generation prompt. Start with project_summary."
            }))
        }
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tools() })),
        "tools/call" => {
            let name = msg["params"]["name"].as_str().unwrap_or("");
            let args = &msg["params"]["arguments"];
            Ok(match call(name, args) {
                Ok(v) => json!({ "content": [{ "type": "text", "text": pretty(&v) }] }),
                Err(e) => json!({ "isError": true, "content": [{ "type": "text", "text": e }] }),
            })
        }
        _ => Err(json!({ "code": -32601, "message": format!("method not found: {method}") })),
    };
    Some(match result {
        Ok(r) => json!({ "jsonrpc": "2.0", "id": id, "result": r }),
        Err(e) => json!({ "jsonrpc": "2.0", "id": id, "error": e }),
    })
}

fn pretty(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        _ => serde_json::to_string_pretty(v).unwrap_or_default(),
    }
}

fn obj(props: Value, required: &[&str]) -> Value {
    json!({ "type": "object", "properties": props, "required": required })
}

fn scene_props() -> Value {
    json!({
        "title": {"type":"string"},
        "characters": {"type":"string","description":"Comma separated"},
        "description": {"type":"string","description":"What happens in the shot"},
        "camera_angle": {"type":"string","description":format!("One of: {}", ANGLES[1..].join(" | "))},
        "movement": {"type":"string","description":format!("One of: {}", MOVES[1..].join(" | "))},
        "duration": {"type":"number","description":"Seconds"},
        "vo": {"type":"string"},
        "music": {"type":"string"},
        "sfx": {"type":"string"},
        "style": {"type":"string","enum":STYLES},
        "stage": {"type":"string","description":"Stage id or label, see list_stages"},
        "prompt": {"type":"string","description":"Image/video generation prompt for this shot"}
    })
}

fn tools() -> Value {
    let mut add_props = scene_props();
    let add_obj = add_props.as_object_mut().unwrap();
    add_obj.insert("position".into(), json!({"type":"integer","description":"1-based index to insert at; default end"}));
    let mut upd_props = scene_props();
    upd_props.as_object_mut().unwrap().insert("scene".into(), json!({"type":"string","description":"Scene id or number"}));
    json!([
        {"name":"project_summary","description":"Project name, scene count, total runtime vs the 90s target, and scenes per stage. Call this first.","inputSchema":obj(json!({}),&[])},
        {"name":"list_stages","description":"The workflow stages (kanban columns).","inputSchema":obj(json!({}),&[])},
        {"name":"list_scenes","description":"List scenes in shot order. Optional filters.","inputSchema":obj(json!({
            "stage":{"type":"string"},"style":{"type":"string"},"query":{"type":"string","description":"Text search across all text fields"}
        }),&[])},
        {"name":"get_scene","description":"Full detail for one scene, by id or 1-based number.","inputSchema":obj(json!({"scene":{"type":"string","description":"Scene id or its number in the shot list"}}),&["scene"])},
        {"name":"add_scene","description":"Add a scene to the shot list.","inputSchema":obj(add_props,&["title"])},
        {"name":"update_scene","description":"Change fields on a scene. Only the fields you pass are changed.","inputSchema":{
            "type":"object",
            "properties": upd_props,
            "required":["scene"]}},
        {"name":"delete_scene","description":"Delete a scene. Cannot be undone.","inputSchema":obj(json!({"scene":{"type":"string"}}),&["scene"])},
        {"name":"move_scene","description":"Move a scene to a new position in the shot order.","inputSchema":obj(json!({"scene":{"type":"string"},"position":{"type":"integer","description":"1-based"}}),&["scene","position"])},
        {"name":"set_stage","description":"Move a scene to a stage.","inputSchema":obj(json!({"scene":{"type":"string"},"stage":{"type":"string"}}),&["scene","stage"])},
        {"name":"add_stage","description":"Add a stage (kanban column).","inputSchema":obj(json!({"label":{"type":"string"},"color":{"type":"string","description":"#rrggbb"}}),&["label"])},
        {"name":"set_scene_image","description":"Attach a frame image (png/jpg) from a local file path to a scene.","inputSchema":obj(json!({"scene":{"type":"string"},"path":{"type":"string"}}),&["scene","path"])},
        {"name":"open_project","description":"Switch to a different project file (created if missing). The app follows.","inputSchema":obj(json!({"path":{"type":"string"}}),&["path"])}
    ])
}

fn s(a: &Value, k: &str) -> Option<String> {
    a.get(k).and_then(|v| v.as_str()).map(|x| x.to_string())
}

fn resolve(p: &Project, key: &str) -> Result<usize, String> {
    if let Some(i) = p.scenes.iter().position(|s| s.id == key) {
        return Ok(i);
    }
    if let Ok(n) = key.trim().parse::<usize>() {
        if n >= 1 && n <= p.scenes.len() {
            return Ok(n - 1);
        }
    }
    let k = key.to_lowercase();
    let hits: Vec<usize> =
        p.scenes.iter().enumerate().filter(|(_, s)| s.title.to_lowercase() == k).map(|(i, _)| i).collect();
    match hits.len() {
        1 => Ok(hits[0]),
        0 => Err(format!("no scene matches '{key}'. Use list_scenes for ids and numbers.")),
        _ => Err(format!("'{key}' matches several scenes; use the id or number.")),
    }
}

fn stage_id(p: &Project, key: &str) -> Result<String, String> {
    p.find_stage(key).map(|s| s.id.clone()).ok_or_else(|| {
        format!(
            "unknown stage '{key}'. Stages: {}",
            p.statuses.iter().map(|s| s.label.as_str()).collect::<Vec<_>>().join(", ")
        )
    })
}

fn apply(p: &Project, sc: &mut Scene, a: &Value) -> Result<(), String> {
    if let Some(v) = s(a, "title") { sc.title = v; }
    if let Some(v) = s(a, "characters") { sc.character = v; }
    if let Some(v) = s(a, "description") { sc.desc = v; }
    if let Some(v) = s(a, "camera_angle") { sc.angle = v; }
    if let Some(v) = s(a, "movement") { sc.movement = v; }
    if let Some(v) = a.get("duration").and_then(|v| v.as_f64()) { sc.dur = v.max(0.0) as f32; }
    if let Some(v) = s(a, "vo") { sc.vo = v; }
    if let Some(v) = s(a, "music") { sc.music = v; }
    if let Some(v) = s(a, "sfx") { sc.sfx = v; }
    if let Some(v) = s(a, "prompt") { sc.prompt = v; }
    if let Some(v) = s(a, "style") {
        sc.style = STYLES.iter().find(|x| x.eq_ignore_ascii_case(&v)).ok_or("style must be Real or Clay")?.to_string();
    }
    if let Some(v) = s(a, "stage") { sc.status = stage_id(p, &v)?; }
    Ok(())
}

fn brief(i: usize, s: &Scene, p: &Project) -> Value {
    json!({"number": i + 1, "id": s.id, "title": s.title, "characters": s.character,
           "camera_angle": s.angle, "movement": s.movement, "duration": s.dur,
           "stage": p.stage(&s.status).label, "style": s.style, "has_image": s.img.is_some()})
}

fn full(i: usize, s: &Scene, p: &Project) -> Value {
    json!({"number": i + 1, "id": s.id, "title": s.title, "characters": s.character,
           "description": s.desc, "camera_angle": s.angle, "movement": s.movement,
           "duration": s.dur, "vo": s.vo, "music": s.music, "sfx": s.sfx,
           "stage": p.stage(&s.status).label, "style": s.style, "prompt": s.prompt,
           "has_image": s.img.is_some()})
}

fn call(name: &str, a: &Value) -> Result<Value, String> {
    let path = store::active_path();
    match name {
        "project_summary" => {
            let p = store::load_or_create(&path)?;
            let per: Vec<Value> = p.statuses.iter().map(|st| {
                json!({"stage": st.label, "scenes": p.scenes.iter().filter(|s| s.status == st.id).count()})
            }).collect();
            Ok(json!({"project": p.project, "file": path.to_string_lossy(), "scenes": p.scenes.len(),
                      "total_seconds": p.total_seconds(), "target_seconds": TARGET_SECONDS, "by_stage": per}))
        }
        "list_stages" => {
            let p = store::load_or_create(&path)?;
            Ok(json!(p.statuses.iter().map(|s| json!({"id": s.id, "label": s.label, "color": s.color})).collect::<Vec<_>>()))
        }
        "list_scenes" => {
            let p = store::load_or_create(&path)?;
            let mut f = Filter::default();
            if let Some(v) = s(a, "stage") { f.status = stage_id(&p, &v)?; }
            if let Some(v) = s(a, "style") { f.style = v; }
            if let Some(v) = s(a, "query") { f.q = v; }
            Ok(json!(p.scenes.iter().enumerate().filter(|(_, sc)| f.matches(sc)).map(|(i, sc)| brief(i, sc, &p)).collect::<Vec<_>>()))
        }
        "get_scene" => {
            let p = store::load_or_create(&path)?;
            let i = resolve(&p, &s(a, "scene").ok_or("scene is required")?)?;
            Ok(full(i, &p.scenes[i], &p))
        }
        "add_scene" => store::update(&path, |p| {
            let mut sc = p.blank_scene();
            let snap = p.clone();
            apply(&snap, &mut sc, a)?;
            let pos = a.get("position").and_then(|v| v.as_u64()).map(|n| (n as usize).clamp(1, p.scenes.len() + 1) - 1);
            let at = pos.unwrap_or(p.scenes.len());
            p.scenes.insert(at, sc);
            Ok(full(at, &p.scenes[at], p))
        }),
        "update_scene" => store::update(&path, |p| {
            let i = resolve(p, &s(a, "scene").ok_or("scene is required")?)?;
            let snap = p.clone();
            let mut sc = p.scenes[i].clone();
            apply(&snap, &mut sc, a)?;
            p.scenes[i] = sc;
            Ok(full(i, &p.scenes[i], p))
        }),
        "delete_scene" => store::update(&path, |p| {
            let i = resolve(p, &s(a, "scene").ok_or("scene is required")?)?;
            let sc = p.scenes.remove(i);
            Ok(json!(format!("Deleted scene {} '{}'.", i + 1, sc.title)))
        }),
        "move_scene" => store::update(&path, |p| {
            let i = resolve(p, &s(a, "scene").ok_or("scene is required")?)?;
            let to = a.get("position").and_then(|v| v.as_u64()).ok_or("position is required")? as usize;
            let sc = p.scenes.remove(i);
            let at = to.clamp(1, p.scenes.len() + 1) - 1;
            p.scenes.insert(at, sc);
            Ok(json!(format!("Moved '{}' to position {}.", p.scenes[at].title, at + 1)))
        }),
        "set_stage" => store::update(&path, |p| {
            let i = resolve(p, &s(a, "scene").ok_or("scene is required")?)?;
            let st = stage_id(p, &s(a, "stage").ok_or("stage is required")?)?;
            p.scenes[i].status = st;
            Ok(json!(format!("'{}' is now {}.", p.scenes[i].title, p.stage(&p.scenes[i].status).label)))
        }),
        "add_stage" => store::update(&path, |p| {
            let label = s(a, "label").ok_or("label is required")?;
            let color = s(a, "color").unwrap_or_else(|| PALETTE[p.statuses.len() % PALETTE.len()].into());
            let id = format!("col_{}", new_id());
            p.statuses.push(Stage { id, label: label.clone(), color });
            Ok(json!(format!("Added stage '{label}'.")))
        }),
        "set_scene_image" => store::update(&path, |p| {
            let i = resolve(p, &s(a, "scene").ok_or("scene is required")?)?;
            let file = s(a, "path").ok_or("path is required")?;
            p.scenes[i].img = Some(crate::images::file_to_thumb_data_url(std::path::Path::new(&file))?);
            Ok(json!(format!("Frame set on '{}'.", p.scenes[i].title)))
        }),
        "open_project" => {
            let file = std::path::PathBuf::from(s(a, "path").ok_or("path is required")?);
            let p = store::load_or_create(&file)?;
            store::set_active_path(&file);
            Ok(json!(format!("Now using '{}' ({} scenes).", p.project, p.scenes.len())))
        }
        _ => Err(format!("unknown tool: {name}")),
    }
}

/// Streamable-HTTP transport (POST /mcp, JSON in, JSON out) for clients that
/// cannot launch local processes, such as ChatGPT via a tunnel. Binds to
/// localhost only; put a tunnel in front of it to expose it.
pub fn run_http(port: u16) -> std::io::Result<()> {
    use std::io::Read;
    let listener = std::net::TcpListener::bind(("127.0.0.1", port))?;
    eprintln!("Scaena MCP listening on http://127.0.0.1:{port}/mcp");
    for stream in listener.incoming() {
        let Ok(mut s) = stream else { continue };
        let _ = s.set_read_timeout(Some(std::time::Duration::from_secs(5)));
        let mut buf = Vec::new();
        let mut chunk = [0u8; 8192];
        let (head_end, len) = loop {
            let Ok(n) = s.read(&mut chunk) else { break (0, 0) };
            if n == 0 { break (0, 0); }
            buf.extend_from_slice(&chunk[..n]);
            if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                let head = String::from_utf8_lossy(&buf[..i]).to_lowercase();
                let len = head.lines().find_map(|l| l.strip_prefix("content-length:")).and_then(|v| v.trim().parse().ok()).unwrap_or(0usize);
                break (i + 4, len);
            }
        };
        if head_end == 0 { continue; }
        while buf.len() < head_end + len {
            let Ok(n) = s.read(&mut chunk) else { break };
            if n == 0 { break; }
            buf.extend_from_slice(&chunk[..n]);
        }
        let head = String::from_utf8_lossy(&buf[..head_end]).to_string();
        let first = head.lines().next().unwrap_or("");
        let cors = "Access-Control-Allow-Origin: *\r\nAccess-Control-Allow-Headers: *\r\nAccess-Control-Allow-Methods: POST, OPTIONS\r\n";
        let (status, body) = if first.starts_with("OPTIONS") {
            ("204 No Content", String::new())
        } else if first.starts_with("POST") {
            match serde_json::from_slice::<Value>(&buf[head_end..(head_end + len).min(buf.len())]) {
                Ok(m) => match handle(&m) {
                    Some(r) => ("200 OK", r.to_string()),
                    None => ("202 Accepted", String::new()),
                },
                Err(_) => ("400 Bad Request", String::new()),
            }
        } else {
            ("405 Method Not Allowed", String::new())
        };
        let _ = write!(s, "HTTP/1.1 {status}\r\nContent-Type: application/json\r\n{cors}Content-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
    }
    Ok(())
}
