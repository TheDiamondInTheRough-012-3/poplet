//! POPLET (`POPLET`) — Self-Contained Bare-Metal Living SUM Companion.
//! Zero external crates (`std` + local `canon_let` + runtime `dlopen("libX11.so.6")`).

pub mod api_server;
pub mod brain_guardian;
pub mod inbox_eater;
pub mod ui_shell;
pub mod x11_window;

use std::path::PathBuf;

/// Distilled seed record from an encyclopedia article:
/// Elementary definition (Section 0 Lead) + Starting equations + Full bibliography + KJV WikiLinks.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ConceptNoteRecord {
    pub title: String,
    pub definition: String,
    pub equations: Vec<String>,
    pub bibliography: Vec<String>,
    pub links: Vec<String>,
}

impl ConceptNoteRecord {
    pub fn to_jsonl_line(&self) -> String {
        let eqs = self
            .equations
            .iter()
            .map(|s| format!("\"{}\"", json_escape(s)))
            .collect::<Vec<_>>()
            .join(",");
        let bibs = self
            .bibliography
            .iter()
            .map(|s| format!("\"{}\"", json_escape(s)))
            .collect::<Vec<_>>()
            .join(",");
        let links = self
            .links
            .iter()
            .map(|s| format!("\"{}\"", json_escape(s)))
            .collect::<Vec<_>>()
            .join(",");
        format!(
            "{{\"title\":\"{}\",\"definition\":\"{}\",\"equations\":[{}],\"bibliography\":[{}],\"links\":[{}]}}",
            json_escape(&self.title),
            json_escape(&self.definition),
            eqs,
            bibs,
            links
        )
    }

    pub fn from_jsonl_line(line: &str) -> Option<Self> {
        let trimmed = line.trim();
        if !trimmed.starts_with('{') {
            return None;
        }
        let title = json_extract_string(trimmed, "title")?;
        let definition = json_extract_string(trimmed, "definition").unwrap_or_default();
        let equations = json_extract_string_array(trimmed, "equations");
        let bibliography = json_extract_string_array(trimmed, "bibliography");
        let links = json_extract_string_array(trimmed, "links");
        Some(Self {
            title,
            definition,
            equations,
            bibliography,
            links,
        })
    }
}

#[derive(Clone, Debug)]
pub struct BackupReceipt {
    pub generation: u64,
    pub sha256: String,
    pub backup_path: PathBuf,
    pub sha_path: PathBuf,
}

#[derive(Clone, Debug, Default)]
pub struct HealReport {
    pub healed_from_backup: bool,
    pub restored_generation: u64,
    pub source_backup: Option<PathBuf>,
    pub message: String,
}

#[derive(Clone, Debug, Default)]
pub struct DigestReport {
    pub user_files_archived: usize,
    pub ephemeral_shards_deleted: usize,
    pub wiki_records_indexed: usize,
    pub bytes_digested: usize,
}

#[derive(Clone, Debug)]
pub struct ChatMessage {
    pub speaker: String,
    pub text: String,
}

#[derive(Clone, Debug, Default)]
pub struct PopletTelemetry {
    pub step_t: u64,
    pub witness_dim: usize,
    pub lola_spine_len: usize,
    pub crystallized_bricks: usize,
    pub open_knots: usize,
    pub wiki_concepts_known: usize,
    pub locked_backups_count: usize,
    pub latest_vault_code: String,
    pub is_rem_sleep: bool,
    pub gpu_temp_c: f32,
    pub wiki_stream_active: bool,
    pub wiki_articles_streamed: u64,
}

/// Pure-`std` JSON string escaper.
pub fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out
}

fn parse_quoted_json_str(bytes: &[u8], start_quote_idx: usize) -> Option<(String, usize)> {
    if start_quote_idx >= bytes.len() || bytes[start_quote_idx] != b'"' {
        return None;
    }
    let mut i = start_quote_idx + 1;
    let mut raw = Vec::new();
    while i < bytes.len() {
        match bytes[i] {
            b'"' => {
                let s = String::from_utf8_lossy(&raw).into_owned();
                return Some((s, i + 1));
            }
            b'\\' if i + 1 < bytes.len() => {
                i += 1;
                match bytes[i] {
                    b'"' => raw.push(b'"'),
                    b'\\' => raw.push(b'\\'),
                    b'/' => raw.push(b'/'),
                    b'n' => raw.push(b'\n'),
                    b'r' => raw.push(b'\r'),
                    b't' => raw.push(b'\t'),
                    b'u' if i + 4 < bytes.len() => {
                        let hex = std::str::from_utf8(&bytes[i + 1..i + 5]).ok()?;
                        if let Ok(code) = u32::from_str_radix(hex, 16) {
                            if let Some(ch) = char::from_u32(code) {
                                let mut buf = [0u8; 4];
                                raw.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
                            }
                        }
                        i += 4;
                    }
                    other => raw.push(other),
                }
                i += 1;
            }
            b => {
                raw.push(b);
                i += 1;
            }
        }
    }
    None
}

/// Pure-`std` top-level JSON string field extractor (`"key":"..."`).
pub fn json_extract_string(json: &str, key: &str) -> Option<String> {
    let needle = format!("\"{}\"", key);
    let bytes = json.as_bytes();
    let mut search_from = 0usize;
    while let Some(rel) = json[search_from..].find(&needle) {
        let mut idx = search_from + rel + needle.len();
        while idx < bytes.len() && bytes[idx].is_ascii_whitespace() {
            idx += 1;
        }
        if idx < bytes.len() && bytes[idx] == b':' {
            idx += 1;
            while idx < bytes.len() && bytes[idx].is_ascii_whitespace() {
                idx += 1;
            }
            if idx < bytes.len() && bytes[idx] == b'"' {
                return parse_quoted_json_str(bytes, idx).map(|(s, _)| s);
            }
        }
        search_from += rel + needle.len();
    }
    None
}

/// Pure-`std` JSON string-array field extractor (`"key":["a","b"]`).
pub fn json_extract_string_array(json: &str, key: &str) -> Vec<String> {
    let needle = format!("\"{}\"", key);
    let bytes = json.as_bytes();
    let mut search_from = 0usize;
    while let Some(rel) = json[search_from..].find(&needle) {
        let mut idx = search_from + rel + needle.len();
        while idx < bytes.len() && bytes[idx].is_ascii_whitespace() {
            idx += 1;
        }
        if idx < bytes.len() && bytes[idx] == b':' {
            idx += 1;
            while idx < bytes.len() && bytes[idx].is_ascii_whitespace() {
                idx += 1;
            }
            if idx < bytes.len() && bytes[idx] == b'[' {
                idx += 1;
                let mut items = Vec::new();
                while idx < bytes.len() {
                    while idx < bytes.len()
                        && (bytes[idx].is_ascii_whitespace() || bytes[idx] == b',')
                    {
                        idx += 1;
                    }
                    if idx >= bytes.len() || bytes[idx] == b']' {
                        break;
                    }
                    if bytes[idx] == b'"' {
                        if let Some((s, next_i)) = parse_quoted_json_str(bytes, idx) {
                            items.push(s);
                            idx = next_i;
                        } else {
                            break;
                        }
                    } else {
                        idx += 1;
                    }
                }
                return items;
            }
        }
        search_from += rel + needle.len();
    }
    Vec::new()
}
