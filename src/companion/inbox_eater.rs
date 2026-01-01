use std::fs;
use std::path::PathBuf;

use crate::companion::brain_guardian::BrainGuardian;
pub use crate::companion::DigestReport;
use crate::companion::ConceptNoteRecord;

pub fn process_inbox_once(guardian: &mut BrainGuardian) -> Result<DigestReport, String> {
    let inbox_dir = guardian.home_dir.join("inbox");
    let learned_dir = inbox_dir.join("learned");
    fs::create_dir_all(&inbox_dir).map_err(|e| format!("create inbox: {e}"))?;
    fs::create_dir_all(&learned_dir).map_err(|e| format!("create inbox/learned: {e}"))?;

    let mut report = DigestReport::default();

    let entries = fs::read_dir(&inbox_dir).map_err(|e| format!("read inbox: {e}"))?;
    let mut candidates: Vec<(String, PathBuf)> = Vec::new();

    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            continue;
        }
        let fname = entry.file_name().to_string_lossy().to_string();
        if fname.starts_with('.') || fname.ends_with(".part") || fname.ends_with(".tmp") {
            continue;
        }
        candidates.push((fname, path));
    }

    candidates.sort_by(|a, b| a.0.cmp(&b.0));

    for (fname, path) in candidates {
        if fname.ends_with(".ephemeral.jsonl") {
            let content = fs::read_to_string(&path)
                .map_err(|e| format!("read ephemeral shard {}: {e}", path.display()))?;
            let file_len = content.len();
            for line in content.lines() {
                if let Some(rec) = ConceptNoteRecord::from_jsonl_line(line) {
                    guardian.record_wiki_seed(&rec)?;
                    report.wiki_records_indexed += 1;
                }
            }
            report.bytes_digested += file_len;
            fs::remove_file(&path)
                .map_err(|e| format!("remove ephemeral shard {}: {e}", path.display()))?;
            report.ephemeral_shards_deleted += 1;
        } else {
            let bytes =
                fs::read(&path).map_err(|e| format!("read user file {}: {e}", path.display()))?;
            report.bytes_digested += bytes.len();

            if fname.to_ascii_lowercase().ends_with(".wav") {
                guardian.record_user_note(
                    &fname,
                    &format!("Audio WAV instrument ({} bytes)", bytes.len()),
                )?;
            } else {
                let text = String::from_utf8_lossy(&bytes);
                guardian.record_user_note(&fname, &text)?;
            }

            let dest = learned_dir.join(&fname);
            if fs::rename(&path, &dest).is_err() {
                fs::copy(&path, &dest)
                    .map_err(|e| format!("copy {} -> {}: {e}", path.display(), dest.display()))?;
                fs::remove_file(&path)
                    .map_err(|e| format!("remove {}: {e}", path.display()))?;
            }
            report.user_files_archived += 1;
        }
    }

    if report.user_files_archived > 0 || report.ephemeral_shards_deleted > 0 {
        guardian.save_checkpoint("inbox_digest")?;
    }

    Ok(report)
}
