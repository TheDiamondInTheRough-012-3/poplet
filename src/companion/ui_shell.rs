use std::fs;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

fn set_ui_file_writable(path: &Path) {
    #[cfg(unix)]
    {
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o644));
    }
    #[cfg(not(unix))]
    {
        if let Ok(meta) = fs::metadata(path) {
            let mut perms = meta.permissions();
            perms.set_readonly(false);
            let _ = fs::set_permissions(path, perms);
        }
    }
}

use crate::companion::brain_guardian::BrainGuardian;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiMode {
    SimpleGrandma,
    ExplorerEngineer,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuiButtonId {
    SendMessage,
    GoodJobLove,
    CheckThatAgain,
    SpeakOutLoud,
    MakeLittleSong,
    OpenTeachFolder,
    LearnLocalNotes,
    UpdateAppLook,
    UndoAppLook,
    ToggleExplorerMode,
}

#[derive(Clone, Debug)]
pub struct GuiButtonRect {
    pub id: GuiButtonId,
    pub label: String,
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
}

#[derive(Clone, Debug)]
pub struct UiThemeConfig {
    pub window_title: String,
    pub subtitle: String,
    pub base_font_px: usize,
    pub bg_rgb: [u8; 3],
    pub panel_rgb: [u8; 3],
    pub text_rgb: [u8; 3],
    pub accent_rgb: [u8; 3],
    pub love_rgb: [u8; 3],
}

impl Default for UiThemeConfig {
    fn default() -> Self {
        Self {
            window_title: "Poplet - Your Friendly Helper".to_string(),
            subtitle: "Warm, Safe & Always Backed Up".to_string(),
            base_font_px: 20,
            bg_rgb: [0xFD, 0xF8, 0xEE],
            panel_rgb: [0xFF, 0xFF, 0xFF],
            text_rgb: [0x1E, 0x29, 0x3B],
            accent_rgb: [0x25, 0x63, 0xEB],
            love_rgb: [0xD9, 0x77, 0x06],
        }
    }
}

#[derive(Clone, Debug)]
pub struct RenderedGuiFrame {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
    pub buttons: Vec<GuiButtonRect>,
}

const DEFAULT_THEME_INI: &str = "\
window_title = Poplet - Your Friendly Helper
subtitle = Warm, Safe & Always Backed Up
base_font_px = 20
bg_rgb = #FDF8EE
panel_rgb = #FFFFFF
text_rgb = #1E293B
accent_rgb = #2563EB
love_rgb = #D97706
";

const DEFAULT_GRANDMA_HTML: &str = r#"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>Poplet - Your Friendly Helper</title>
  <style>
    :root {
      --bg: #FDF8EE;
      --panel: #FFFFFF;
      --text: #1E293B;
      --accent: #2563EB;
      --love: #D97706;
      --safe: #15803D;
    }
    body {
      margin: 0;
      padding: 20px;
      background: var(--bg);
      color: var(--text);
      font-family: Georgia, "Times New Roman", serif;
      font-size: 20px;
      line-height: 1.5;
    }
    .wrap {
      max-width: 920px;
      margin: 0 auto;
    }
    .header {
      display: flex;
      flex-wrap: wrap;
      justify-content: space-between;
      align-items: center;
      gap: 12px;
      margin-bottom: 16px;
    }
    .badge {
      background: #DCFCE7;
      color: var(--safe);
      border: 2px solid #86EFAC;
      border-radius: 999px;
      padding: 8px 16px;
      font-weight: bold;
      font-size: 16px;
    }
    .card {
      background: var(--panel);
      border: 2px solid #E2E8F0;
      border-radius: 16px;
      padding: 18px;
      margin-bottom: 16px;
      box-shadow: 0 4px 12px rgba(30, 41, 59, 0.06);
    }
    #chat {
      min-height: 220px;
      max-height: 360px;
      overflow-y: auto;
      display: flex;
      flex-direction: column;
      gap: 10px;
    }
    .msg {
      padding: 12px 14px;
      border-radius: 12px;
      background: #F8FAFC;
      border: 1px solid #E2E8F0;
    }
    .msg.poplet {
      background: #EFF6FF;
      border-color: #BFDBFE;
    }
    .row {
      display: flex;
      flex-wrap: wrap;
      gap: 10px;
      margin-top: 12px;
    }
    input[type="text"] {
      flex: 1 1 320px;
      font-size: 20px;
      padding: 12px 14px;
      border-radius: 12px;
      border: 2px solid #CBD5E1;
    }
    button {
      font-size: 18px;
      font-weight: bold;
      padding: 12px 18px;
      border: none;
      border-radius: 12px;
      cursor: pointer;
      color: #FFFFFF;
      background: var(--accent);
    }
    button.love { background: var(--love); }
    button.soft { background: #475569; }
    button.safe { background: var(--safe); }
    #engineerDrawer {
      display: none;
      font-family: monospace;
      font-size: 15px;
      background: #0F172A;
      color: #E2E8F0;
      padding: 14px;
      border-radius: 12px;
      white-space: pre-wrap;
    }
  </style>
</head>
<body>
  <div class="wrap">
    <div class="header">
      <div>
        <h1 style="margin:0;">Poplet</h1>
        <div>Your Friendly Helper</div>
      </div>
      <div class="badge" id="safetyBadge">Memory Safe &amp; Locked Read-Only</div>
    </div>

    <div class="card">
      <div id="chat"></div>
      <div class="row">
        <input id="prompt" type="text" placeholder="Ask Poplet anything..." />
        <button onclick="sendChat()">Send Message</button>
      </div>
      <div class="row">
        <button class="love" onclick="sendFeedback(true)">Good Job! (+Love)</button>
        <button class="soft" onclick="sendFeedback(false)">Check That Again</button>
        <button class="safe" onclick="postAction('/api/speak')">Speak Out Loud</button>
        <button class="safe" onclick="postAction('/api/song')">Make a Little Song</button>
        <button class="soft" onclick="postAction('/api/inbox')">Check Teach-Me Folder</button>
        <button class="soft" onclick="postAction('/api/update_ui')">Update App Look</button>
        <button class="soft" onclick="postAction('/api/undo_ui')">Undo Look Change</button>
        <button class="soft" onclick="toggleDetails()">Show Engineer Details</button>
      </div>
    </div>

    <div id="engineerDrawer"></div>
  </div>

  <script>
    async function refreshStatus() {
      try {
        const res = await fetch('/api/status');
        const data = await res.json();
        const chat = document.getElementById('chat');
        chat.innerHTML = '';
        for (const m of (data.chat_log || [])) {
          const div = document.createElement('div');
          div.className = 'msg' + (m.speaker === 'Poplet' ? ' poplet' : '');
          div.textContent = m.speaker + ': ' + m.text;
          chat.appendChild(div);
        }
        chat.scrollTop = chat.scrollHeight;
        document.getElementById('safetyBadge').textContent =
          'Memory Safe & Locked Read-Only (' + (data.locked_backups || 0) + ' backups, ' + (data.backup_mode_octal || '0444') + ')';
        document.getElementById('engineerDrawer').textContent = JSON.stringify(data, null, 2);
      } catch (e) {}
    }

    async function sendChat() {
      const input = document.getElementById('prompt');
      const text = input.value.trim();
      if (!text) return;
      input.value = '';
      await fetch('/api/chat', {
        method: 'POST',
        headers: {'Content-Type': 'application/json'},
        body: JSON.stringify({text})
      });
      await refreshStatus();
    }

    async function sendFeedback(love) {
      await fetch('/api/feedback', {
        method: 'POST',
        headers: {'Content-Type': 'application/json'},
        body: JSON.stringify({love})
      });
      await refreshStatus();
    }

    async function postAction(url) {
      await fetch(url, {method: 'POST'});
      await refreshStatus();
    }

    function toggleDetails() {
      const d = document.getElementById('engineerDrawer');
      d.style.display = d.style.display === 'block' ? 'none' : 'block';
    }

    document.getElementById('prompt').addEventListener('keydown', (e) => {
      if (e.key === 'Enter') sendChat();
    });

    refreshStatus();
    setInterval(refreshStatus, 2500);
  </script>
</body>
</html>
"#;

pub fn ensure_default_ui_files(home_dir: &Path) -> Result<(), String> {
    let ui_dir = home_dir.join("ui");
    fs::create_dir_all(&ui_dir).map_err(|e| format!("create ui dir: {e}"))?;
    let ini_path = ui_dir.join("theme_grandma.ini");
    if !ini_path.exists() {
        fs::write(&ini_path, DEFAULT_THEME_INI)
            .map_err(|e| format!("write default theme_grandma.ini: {e}"))?;
    }
    let html_path = ui_dir.join("grandma_shell.html");
    if !html_path.exists() {
        fs::write(&html_path, DEFAULT_GRANDMA_HTML)
            .map_err(|e| format!("write default grandma_shell.html: {e}"))?;
    }
    Ok(())
}

fn parse_hex_rgb(val: &str) -> Option<[u8; 3]> {
    let s = val.trim().strip_prefix('#')?;
    if s.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&s[0..2], 16).ok()?;
    let g = u8::from_str_radix(&s[2..4], 16).ok()?;
    let b = u8::from_str_radix(&s[4..6], 16).ok()?;
    Some([r, g, b])
}

pub fn load_ui_theme(home_dir: &Path) -> Result<UiThemeConfig, String> {
    let ini_path = home_dir.join("ui").join("theme_grandma.ini");
    if !ini_path.exists() {
        return Ok(UiThemeConfig::default());
    }
    let raw = fs::read_to_string(&ini_path).map_err(|e| format!("read theme_grandma.ini: {e}"))?;
    let mut cfg = UiThemeConfig::default();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
            continue;
        }
        if let Some((k, v)) = trimmed.split_once('=') {
            let key = k.trim();
            let val = v.trim();
            match key {
                "window_title" => cfg.window_title = val.to_string(),
                "subtitle" => cfg.subtitle = val.to_string(),
                "base_font_px" => {
                    if let Ok(px) = val.parse::<usize>() {
                        cfg.base_font_px = px.clamp(12, 48);
                    }
                }
                "bg_rgb" => {
                    if let Some(rgb) = parse_hex_rgb(val) {
                        cfg.bg_rgb = rgb;
                    }
                }
                "panel_rgb" => {
                    if let Some(rgb) = parse_hex_rgb(val) {
                        cfg.panel_rgb = rgb;
                    }
                }
                "text_rgb" => {
                    if let Some(rgb) = parse_hex_rgb(val) {
                        cfg.text_rgb = rgb;
                    }
                }
                "accent_rgb" => {
                    if let Some(rgb) = parse_hex_rgb(val) {
                        cfg.accent_rgb = rgb;
                    }
                }
                "love_rgb" => {
                    if let Some(rgb) = parse_hex_rgb(val) {
                        cfg.love_rgb = rgb;
                    }
                }
                _ => {}
            }
        }
    }
    Ok(cfg)
}

fn is_whitelisted_ui_ext(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "ini" | "html" | "css" | "svg" | "png" | "txt"
    )
}

fn has_forbidden_magic(bytes: &[u8]) -> bool {
    bytes.starts_with(b"\x7fELF")
        || bytes.starts_with(b"#!")
        || bytes.starts_with(b"MZ")
        || bytes.starts_with(b"\x00asm")
}

pub fn apply_outer_gui_update(
    home_dir: &Path,
    update_source_dir: &Path,
) -> Result<Vec<String>, String> {
    if !update_source_dir.is_dir() {
        return Err(format!(
            "update source directory missing: {}",
            update_source_dir.display()
        ));
    }

    let mut staged: Vec<(String, Vec<u8>)> = Vec::new();
    let entries = fs::read_dir(update_source_dir)
        .map_err(|e| format!("read update dir {}: {e}", update_source_dir.display()))?;

    for entry_res in entries {
        let entry = entry_res.map_err(|e| format!("read update entry: {e}"))?;
        let path = entry.path();
        let fname = entry.file_name().to_string_lossy().into_owned();
        if fname.contains("..") {
            return Err(format!("rejected path traversal entry: {fname}"));
        }
        let meta = fs::symlink_metadata(&path)
            .map_err(|e| format!("stat {}: {e}", path.display()))?;
        if meta.file_type().is_symlink() || meta.is_dir() {
            return Err(format!("rejected symlink or subdirectory in UI pack: {fname}"));
        }
        if !is_whitelisted_ui_ext(&path) {
            return Err(format!(
                "rejected non-UI file extension in update pack: {fname}"
            ));
        }
        #[cfg(unix)]
        {
            let mode = meta.permissions().mode();
            if (mode & 0o111) != 0 {
                return Err(format!(
                    "rejected executable permission bits on UI file: {fname}"
                ));
            }
        }
        let bytes = fs::read(&path).map_err(|e| format!("read {}: {e}", path.display()))?;
        if has_forbidden_magic(&bytes) {
            return Err(format!("rejected executable binary/script magic: {fname}"));
        }
        staged.push((fname, bytes));
    }

    if staged.is_empty() {
        return Err("update source directory is empty".to_string());
    }

    let ui_dir = home_dir.join("ui");
    fs::create_dir_all(&ui_dir).map_err(|e| format!("create ui dir: {e}"))?;
    let prev_dir = ui_dir.join("previous_look");
    fs::create_dir_all(&prev_dir).map_err(|e| format!("create previous_look dir: {e}"))?;

    if let Ok(existing) = fs::read_dir(&ui_dir) {
        for entry in existing.flatten() {
            let p = entry.path();
            if p.is_file() && is_whitelisted_ui_ext(&p) {
                if let Some(name) = p.file_name() {
                    let _ = fs::copy(&p, prev_dir.join(name));
                }
            }
        }
    }

    let mut updated = Vec::with_capacity(staged.len());
    for (fname, bytes) in staged {
        let dest = ui_dir.join(&fname);
        fs::write(&dest, &bytes).map_err(|e| format!("write {}: {e}", dest.display()))?;
        set_ui_file_writable(&dest);
        updated.push(fname);
    }
    updated.sort();
    Ok(updated)
}

pub fn undo_outer_gui_update(home_dir: &Path) -> Result<(), String> {
    let ui_dir = home_dir.join("ui");
    let prev_dir = ui_dir.join("previous_look");
    if !prev_dir.is_dir() {
        return Err("no previous_look backup found".to_string());
    }
    let mut restored = 0usize;
    let entries = fs::read_dir(&prev_dir).map_err(|e| format!("read previous_look: {e}"))?;
    for entry_res in entries {
        let entry = entry_res.map_err(|e| format!("read previous_look entry: {e}"))?;
        let p = entry.path();
        if p.is_file() && is_whitelisted_ui_ext(&p) {
            if let Some(name) = p.file_name() {
                let dest = ui_dir.join(name);
                fs::copy(&p, &dest).map_err(|e| format!("restore {}: {e}", dest.display()))?;
                set_ui_file_writable(&dest);
                restored += 1;
            }
        }
    }
    if restored == 0 {
        return Err("previous_look contained no UI files".to_string());
    }
    Ok(())
}

fn put_pixel(buf: &mut [u8], width: usize, height: usize, x: usize, y: usize, rgb: [u8; 3]) {
    if x < width && y < height {
        let idx = (y * width + x) * 4;
        buf[idx] = rgb[0];
        buf[idx + 1] = rgb[1];
        buf[idx + 2] = rgb[2];
        buf[idx + 3] = 255;
    }
}

fn fill_rect(
    buf: &mut [u8],
    width: usize,
    height: usize,
    x: usize,
    y: usize,
    w: usize,
    h: usize,
    rgb: [u8; 3],
) {
    let x_end = (x + w).min(width);
    let y_end = (y + h).min(height);
    for py in y..y_end {
        for px in x..x_end {
            put_pixel(buf, width, height, px, py, rgb);
        }
    }
}

fn glyph_5x7(ch: char) -> [u8; 7] {
    match ch.to_ascii_uppercase() {
        'A' => [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'B' => [0x1E, 0x11, 0x11, 0x1E, 0x11, 0x11, 0x1E],
        'C' => [0x0E, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0E],
        'D' => [0x1C, 0x12, 0x11, 0x11, 0x11, 0x12, 0x1C],
        'E' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x1F],
        'F' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x10],
        'G' => [0x0E, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0F],
        'H' => [0x11, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'I' => [0x0E, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0E],
        'J' => [0x07, 0x02, 0x02, 0x02, 0x12, 0x12, 0x0C],
        'K' => [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11],
        'L' => [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1F],
        'M' => [0x11, 0x1B, 0x15, 0x15, 0x11, 0x11, 0x11],
        'N' => [0x11, 0x19, 0x15, 0x13, 0x11, 0x11, 0x11],
        'O' => [0x0E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'P' => [0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10, 0x10],
        'Q' => [0x0E, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0D],
        'R' => [0x1E, 0x11, 0x11, 0x1E, 0x14, 0x12, 0x11],
        'S' => [0x0F, 0x10, 0x10, 0x0E, 0x01, 0x01, 0x1E],
        'T' => [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        'U' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'V' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x0A, 0x04],
        'W' => [0x11, 0x11, 0x11, 0x15, 0x15, 0x1B, 0x11],
        'X' => [0x11, 0x11, 0x0A, 0x04, 0x0A, 0x11, 0x11],
        'Y' => [0x11, 0x11, 0x0A, 0x04, 0x04, 0x04, 0x04],
        'Z' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1F],
        '0' => [0x0E, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0E],
        '1' => [0x04, 0x0C, 0x04, 0x04, 0x04, 0x04, 0x0E],
        '2' => [0x0E, 0x11, 0x01, 0x06, 0x08, 0x10, 0x1F],
        '3' => [0x1E, 0x01, 0x01, 0x0E, 0x01, 0x01, 0x1E],
        '4' => [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02],
        '5' => [0x1F, 0x10, 0x1E, 0x01, 0x01, 0x11, 0x0E],
        '6' => [0x06, 0x08, 0x10, 0x1E, 0x11, 0x11, 0x0E],
        '7' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08],
        '8' => [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E],
        '9' => [0x0E, 0x11, 0x11, 0x0F, 0x01, 0x02, 0x0C],
        '+' => [0x00, 0x04, 0x04, 0x1F, 0x04, 0x04, 0x00],
        '-' => [0x00, 0x00, 0x00, 0x1F, 0x00, 0x00, 0x00],
        '!' => [0x04, 0x04, 0x04, 0x04, 0x04, 0x00, 0x04],
        '?' => [0x0E, 0x11, 0x01, 0x02, 0x04, 0x00, 0x04],
        '.' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x04],
        ',' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x04, 0x08],
        ':' => [0x00, 0x04, 0x04, 0x00, 0x04, 0x04, 0x00],
        '(' => [0x02, 0x04, 0x08, 0x08, 0x08, 0x04, 0x02],
        ')' => [0x08, 0x04, 0x02, 0x02, 0x02, 0x04, 0x08],
        '/' => [0x01, 0x02, 0x02, 0x04, 0x08, 0x08, 0x10],
        '\\' => [0x10, 0x08, 0x08, 0x04, 0x02, 0x02, 0x01],
        '&' => [0x0C, 0x12, 0x14, 0x08, 0x15, 0x12, 0x0D],
        '=' => [0x00, 0x00, 0x1F, 0x00, 0x1F, 0x00, 0x00],
        '*' => [0x00, 0x04, 0x15, 0x0E, 0x15, 0x04, 0x00],
        '^' => [0x04, 0x0A, 0x11, 0x00, 0x00, 0x00, 0x00],
        '_' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x1F],
        '\'' => [0x04, 0x04, 0x08, 0x00, 0x00, 0x00, 0x00],
        '"' => [0x0A, 0x0A, 0x00, 0x00, 0x00, 0x00, 0x00],
        '[' => [0x0E, 0x08, 0x08, 0x08, 0x08, 0x08, 0x0E],
        ']' => [0x0E, 0x02, 0x02, 0x02, 0x02, 0x02, 0x0E],
        ';' => [0x00, 0x04, 0x04, 0x00, 0x04, 0x04, 0x08],
        '|' => [0x04, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        '<' => [0x02, 0x04, 0x08, 0x10, 0x08, 0x04, 0x02],
        '>' => [0x08, 0x04, 0x02, 0x01, 0x02, 0x04, 0x08],
        '%' => [0x18, 0x19, 0x02, 0x04, 0x08, 0x13, 0x03],
        '#' => [0x0A, 0x1F, 0x0A, 0x0A, 0x1F, 0x0A, 0x00],
        _ => [0x00; 7],
    }
}

fn wrap_text_lines(text: &str, max_cols: usize) -> Vec<String> {
    let cols = max_cols.max(12);
    let mut lines = Vec::new();
    for para in text.split('\n') {
        if para.trim().is_empty() {
            lines.push(String::new());
            continue;
        }
        let mut cur = String::new();
        for word in para.split_whitespace() {
            if cur.is_empty() {
                let mut rest = word;
                while rest.chars().count() > cols {
                    let chunk: String = rest.chars().take(cols).collect();
                    lines.push(chunk.clone());
                    rest = &rest[chunk.len()..];
                }
                cur.push_str(rest);
            } else if cur.chars().count() + 1 + word.chars().count() <= cols {
                cur.push(' ');
                cur.push_str(word);
            } else {
                lines.push(cur);
                cur = word.chars().take(cols).collect();
            }
        }
        if !cur.is_empty() {
            lines.push(cur);
        }
    }
    lines
}

fn draw_text(
    buf: &mut [u8],
    width: usize,
    height: usize,
    x: usize,
    y: usize,
    text: &str,
    scale: usize,
    rgb: [u8; 3],
) {
    let s = scale.max(1);
    let mut cx = x;
    for ch in text.chars() {
        if cx + 6 * s >= width {
            break;
        }
        let rows = glyph_5x7(ch);
        for (ry, row) in rows.iter().enumerate() {
            for rx in 0..5 {
                if (row >> (4 - rx)) & 1 == 1 {
                    fill_rect(buf, width, height, cx + rx * s, y + ry * s, s, s, rgb);
                }
            }
        }
        cx += 6 * s;
    }
}

pub fn render_gui_frame_scrolled(
    guardian: &mut BrainGuardian,
    theme: &UiThemeConfig,
    mode: UiMode,
    width: usize,
    height: usize,
    prompt_input: &str,
    scroll_up_lines: usize,
) -> RenderedGuiFrame {
    let mut rgba = vec![0u8; width * height * 4];
    fill_rect(&mut rgba, width, height, 0, 0, width, height, theme.bg_rgb);

    let scale = (theme.base_font_px / 9).max(2);
    // Header bar
    fill_rect(&mut rgba, width, height, 0, 0, width, 64, theme.panel_rgb);
    draw_text(&mut rgba, width, height, 18, 14, &theme.window_title, scale, theme.text_rgb);
    // Safety shield badge
    let badge_x = width.saturating_sub(360);
    fill_rect(&mut rgba, width, height, badge_x, 14, 344, 36, [0xDC, 0xFC, 0xE7]);
    draw_text(
        &mut rgba,
        width,
        height,
        badge_x + 10,
        24,
        "MEMORY SAFE & BACKED UP (LOCKED)",
        (scale - 1).max(1),
        [0x15, 0x80, 0x3D],
    );

    // Living visual jewel (top-right card)
    let jewel_w = 160usize;
    let jewel_h = 120usize;
    let jewel_rgb = guardian.core.render_visual_frame_rgb(jewel_w, jewel_h);
    let jx = width.saturating_sub(jewel_w + 18);
    let jy = 78usize;
    for py in 0..jewel_h {
        for px in 0..jewel_w {
            let i = (py * jewel_w + px) * 3;
            if i + 2 < jewel_rgb.len() {
                put_pixel(
                    &mut rgba,
                    width,
                    height,
                    jx + px,
                    jy + py,
                    [jewel_rgb[i], jewel_rgb[i + 1], jewel_rgb[i + 2]],
                );
            }
        }
    }

    // Chat conversation card with clean multi-line word wrapping
    let chat_w = width.saturating_sub(jewel_w + 54);
    let chat_h = height.saturating_sub(260);
    fill_rect(&mut rgba, width, height, 18, 78, chat_w, chat_h, theme.panel_rgb);
    let chat_scale = scale.max(2);
    let line_step = 7 * chat_scale + 6;
    let max_cols = (chat_w.saturating_sub(28)) / (6 * chat_scale);
    let max_visible_lines = (chat_h.saturating_sub(20)) / line_step.max(1);

    let mut rendered_lines: Vec<(String, [u8; 3])> = Vec::new();
    if guardian.chat_log.is_empty() {
        let welcome = format!(
            "POPLET: Hello! I am ready to help ({} concepts learned so far).\nType any question below and press Enter, drop files into my Teach-Me Folder, or click Learn Local Notes!",
            guardian.wiki_records.len()
        );
        for l in wrap_text_lines(&welcome, max_cols) {
            rendered_lines.push((l, theme.text_rgb));
        }
    } else {
        let start_idx = guardian.chat_log.len().saturating_sub(8);
        for msg in &guardian.chat_log[start_idx..] {
            let color = if msg.speaker == "You" {
                theme.accent_rgb
            } else {
                theme.text_rgb
            };
            let full = format!("{}: {}", msg.speaker, msg.text);
            for l in wrap_text_lines(&full, max_cols) {
                rendered_lines.push((l, color));
            }
            rendered_lines.push((String::new(), color));
        }
    }

    let max_scroll = rendered_lines.len().saturating_sub(max_visible_lines);
    let clamped_scroll = scroll_up_lines.min(max_scroll);
    let tail_start = max_scroll.saturating_sub(clamped_scroll);
    let mut cy = 90usize;
    for (line, color) in &rendered_lines[tail_start..] {
        if cy + 7 * chat_scale >= 78 + chat_h {
            break;
        }
        if !line.is_empty() {
            draw_text(&mut rgba, width, height, 30, cy, line, chat_scale, *color);
        }
        cy += line_step;
    }

    // Explorer mode telemetry overlay
    if mode == UiMode::ExplorerEngineer {
        let tele = guardian.telemetry_snapshot();
        let ex_y = jy + jewel_h + 12;
        fill_rect(&mut rgba, width, height, jx, ex_y, jewel_w, 120, [0x0F, 0x17, 0x2A]);
        draw_text(&mut rgba, width, height, jx + 8, ex_y + 8, "T-W-L EXPLORER", 1, [0x93, 0xC5, 0xFD]);
        draw_text(
            &mut rgba,
            width,
            height,
            jx + 8,
            ex_y + 24,
            &format!("STEP: {}", tele.step_t),
            1,
            [0xE2, 0xE8, 0xF0],
        );
        draw_text(
            &mut rgba,
            width,
            height,
            jx + 8,
            ex_y + 40,
            &format!("WIKI: {}", tele.wiki_concepts_known),
            1,
            [0xE2, 0xE8, 0xF0],
        );
        draw_text(
            &mut rgba,
            width,
            height,
            jx + 8,
            ex_y + 56,
            &format!("VAULT: {}", tele.latest_vault_code),
            1,
            [0x86, 0xEF, 0xAC],
        );
    }

    // Prompt input box
    let input_y = height.saturating_sub(168);
    fill_rect(&mut rgba, width, height, 18, input_y, width.saturating_sub(36), 44, theme.panel_rgb);
    let shown_prompt = if prompt_input.is_empty() {
        "Ask Poplet anything..."
    } else {
        prompt_input
    };
    draw_text(&mut rgba, width, height, 28, input_y + 12, shown_prompt, scale, theme.text_rgb);

    // Friendly buttons (2 rows of 5 — every label <= 15 chars so all 10 render in big 2x Grandma font!)
    let toggle_label = match mode {
        UiMode::SimpleGrandma => "Engineer View",
        UiMode::ExplorerEngineer => "Simple View",
    };
    let (wiki_label, wiki_color) = if guardian.wiki_stream_active {
        ("Stop Local Notes", [0xB4, 0x53, 0x09])
    } else {
        ("Learn Local Notes", theme.accent_rgb)
    };
    let specs: [(GuiButtonId, &str, [u8; 3]); 10] = [
        (GuiButtonId::SendMessage, "Send Message", theme.accent_rgb),
        (GuiButtonId::GoodJobLove, "Good Job +Love", theme.love_rgb),
        (GuiButtonId::CheckThatAgain, "Check Again", [0x47, 0x55, 0x69]),
        (GuiButtonId::SpeakOutLoud, "Speak Out Loud", [0x15, 0x80, 0x3D]),
        (GuiButtonId::MakeLittleSong, "Make a Song", [0x15, 0x80, 0x3D]),
        (GuiButtonId::OpenTeachFolder, "Teach-Me Folder", [0x47, 0x55, 0x69]),
        (GuiButtonId::LearnLocalNotes, wiki_label, wiki_color),
        (GuiButtonId::UpdateAppLook, "Update App Look", [0x47, 0x55, 0x69]),
        (GuiButtonId::UndoAppLook, "Undo Look", [0x47, 0x55, 0x69]),
        (GuiButtonId::ToggleExplorerMode, toggle_label, [0x33, 0x41, 0x55]),
    ];

    let mut buttons = Vec::with_capacity(specs.len());
    let cols = 5usize;
    let gap = 10usize;
    let btn_w = (width.saturating_sub(36 + gap * (cols - 1))) / cols;
    let btn_h = 44usize;
    let base_y = height.saturating_sub(112);

    for (idx, (id, label, color)) in specs.into_iter().enumerate() {
        let row = idx / cols;
        let col = idx % cols;
        let bx = 18 + col * (btn_w + gap);
        let by = base_y + row * (btn_h + 10);
        fill_rect(&mut rgba, width, height, bx, by, btn_w, btn_h, color);
        let btn_scale = if label.len() * 12 <= btn_w + 2 { 2 } else { 1 };
        let text_px_w = label.len() * 6 * btn_scale;
        let tx = bx + btn_w.saturating_sub(text_px_w) / 2;
        let ty = by + btn_h.saturating_sub(7 * btn_scale) / 2;
        draw_text(&mut rgba, width, height, tx, ty, label, btn_scale, [0xFF, 0xFF, 0xFF]);
        buttons.push(GuiButtonRect {
            id,
            label: label.to_string(),
            x: bx,
            y: by,
            w: btn_w,
            h: btn_h,
        });
    }

    RenderedGuiFrame {
        width,
        height,
        rgba,
        buttons,
    }
}

pub fn render_gui_frame(
    guardian: &mut BrainGuardian,
    theme: &UiThemeConfig,
    mode: UiMode,
    width: usize,
    height: usize,
    prompt_input: &str,
) -> RenderedGuiFrame {
    render_gui_frame_scrolled(guardian, theme, mode, width, height, prompt_input, 0)
}
