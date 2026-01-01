use std::fs::{self, File, OpenOptions};
use std::io::Write;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

fn set_file_mode(path: &Path, mode: u32) -> Result<(), String> {
    #[cfg(unix)]
    {
        fs::set_permissions(path, fs::Permissions::from_mode(mode))
            .map_err(|e| format!("chmod {:04o} {}: {}", mode, path.display(), e))
    }
    #[cfg(not(unix))]
    {
        let mut perms = fs::metadata(path)
            .map_err(|e| format!("metadata {}: {}", path.display(), e))?
            .permissions();
        perms.set_readonly(mode == 0o444);
        fs::set_permissions(path, perms)
            .map_err(|e| format!("set_readonly {}: {}", path.display(), e))
    }
}

fn is_locked_readonly_meta(meta: &fs::Metadata) -> bool {
    #[cfg(unix)]
    {
        (meta.permissions().mode() & 0o777) == 0o444
    }
    #[cfg(not(unix))]
    {
        meta.permissions().readonly()
    }
}

fn is_non_executable_meta(meta: &fs::Metadata) -> bool {
    #[cfg(unix)]
    {
        (meta.permissions().mode() & 0o111) == 0
    }
    #[cfg(not(unix))]
    {
        let _ = meta;
        true
    }
}

use crate::core::let_core::{LetConfig, LetCore};
use crate::core::nvme_vault;
use crate::core::sensory_shell;

pub use crate::companion::{BackupReceipt, ChatMessage, HealReport, PopletTelemetry, ConceptNoteRecord};

/// Pure-`std` FIPS 180-4 SHA-256 returning 64 lowercase hex characters.
pub fn sha256_hex(bytes: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];

    let bit_len = (bytes.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity(bytes.len() + 72);
    padded.extend_from_slice(bytes);
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in padded.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            let j = i * 4;
            w[i] = u32::from_be_bytes([chunk[j], chunk[j + 1], chunk[j + 2], chunk[j + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut out = String::with_capacity(64);
    for word in h {
        out.push_str(&format!("{:08x}", word));
    }
    out
}

/// Executable payload firewall: rejects ELF, shebang, PE/MZ, WASM, Mach-O,
/// or anything that is not a valid `LETV` nvme_vault frame.
pub fn is_forbidden_executable_payload(bytes: &[u8]) -> bool {
    if bytes.len() < 16 {
        return true;
    }
    if bytes.starts_with(b"\x7fELF")
        || bytes.starts_with(b"#!")
        || bytes.starts_with(b"MZ")
        || bytes.starts_with(b"\x00asm")
        || bytes.starts_with(&[0xFE, 0xED, 0xFA, 0xCE])
        || bytes.starts_with(&[0xFE, 0xED, 0xFA, 0xCF])
        || bytes.starts_with(&[0xCF, 0xFA, 0xED, 0xFE])
        || bytes.starts_with(&[0xCE, 0xFA, 0xED, 0xFE])
    {
        return true;
    }
    if !bytes.starts_with(b"LETV") {
        return true;
    }
    nvme_vault::decode_frame(bytes).is_err()
}

pub struct BrainGuardian {
    pub home_dir: PathBuf,
    pub core: LetCore,
    pub generation: u64,
    pub latest_sha256: String,
    pub wiki_records: Vec<ConceptNoteRecord>,
    pub user_notes: Vec<(String, String)>,
    pub chat_log: Vec<ChatMessage>,
    pub wiki_stream_active: bool,
    pub wiki_articles_streamed: u64,
}

fn write_atomic_with_mode(path: &Path, bytes: &[u8], mode: u32) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or_else(|| format!("no parent dir for {}", path.display()))?;
    fs::create_dir_all(parent).map_err(|e| format!("create_dir_all: {}", e))?;

    let tmp = parent.join(format!(
        ".{}.tmp.{}",
        path.file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("file"),
        std::process::id()
    ));
    if tmp.exists() {
        let _ = set_file_mode(&tmp, 0o644);
        let _ = fs::remove_file(&tmp);
    }

    {
        let mut f = File::create(&tmp).map_err(|e| format!("create {}: {}", tmp.display(), e))?;
        f.write_all(bytes)
            .map_err(|e| format!("write {}: {}", tmp.display(), e))?;
        f.sync_all()
            .map_err(|e| format!("sync {}: {}", tmp.display(), e))?;
    }
    set_file_mode(&tmp, mode)?;
    if path.exists() {
        let _ = set_file_mode(path, 0o644);
    }
    fs::rename(&tmp, path).map_err(|e| format!("rename {}: {}", path.display(), e))?;
    set_file_mode(path, mode)?;
    Ok(())
}

fn parse_backup_gen(filename: &str) -> Option<u64> {
    let rest = filename.strip_prefix("poplet_brain_gen")?;
    let gen_str = rest.split('_').next()?;
    gen_str.parse::<u64>().ok()
}

fn load_wiki_records_from_path(path: &Path) -> Vec<ConceptNoteRecord> {
    let mut out = Vec::new();
    if let Ok(text) = fs::read_to_string(path) {
        for line in text.lines() {
            if let Some(rec) = ConceptNoteRecord::from_jsonl_line(line) {
                out.push(rec);
            }
        }
    }
    out
}

fn load_user_notes_from_path(path: &Path) -> Vec<(String, String)> {
    let mut out = Vec::new();
    if let Ok(text) = fs::read_to_string(path) {
        for line in text.lines() {
            if let (Some(name), Some(content)) = (
                crate::companion::json_extract_string(line, "name"),
                crate::companion::json_extract_string(line, "content"),
            ) {
                out.push((name, content));
            }
        }
    }
    out
}

fn serialize_wiki_records_jsonl(records: &[ConceptNoteRecord]) -> String {
    let mut out = String::new();
    for rec in records {
        out.push_str(&rec.to_jsonl_line());
        out.push('\n');
    }
    out
}

fn write_wav_16bit_mono(path: &Path, samples: &[f32], sample_rate: u32) -> Result<(), String> {
    let num_samples = samples.len() as u32;
    let data_bytes = num_samples.saturating_mul(2);
    let riff_size = 36u32.saturating_add(data_bytes);

    let mut buf = Vec::with_capacity(44 + data_bytes as usize);
    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&riff_size.to_le_bytes());
    buf.extend_from_slice(b"WAVE");
    buf.extend_from_slice(b"fmt ");
    buf.extend_from_slice(&16u32.to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes()); // PCM
    buf.extend_from_slice(&1u16.to_le_bytes()); // mono
    buf.extend_from_slice(&sample_rate.to_le_bytes());
    buf.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    buf.extend_from_slice(&2u16.to_le_bytes());
    buf.extend_from_slice(&16u16.to_le_bytes());
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_bytes.to_le_bytes());

    for &s in samples {
        let clamped = s.clamp(-1.0, 1.0);
        let pcm = (clamped * 32767.0) as i16;
        buf.extend_from_slice(&pcm.to_le_bytes());
    }
    write_atomic_with_mode(path, &buf, 0o644)
}

impl BrainGuardian {
    pub fn open_or_self_heal(home_dir: &Path) -> Result<(Self, HealReport), String> {
        let brain_dir = home_dir.join("brain");
        let vault_dir = home_dir.join("brain_vault_locked");
        for sub in [
            "brain",
            "brain_vault_locked",
            "inbox/learned",
            "creations",
            "ui",
            "updates",
        ] {
            fs::create_dir_all(home_dir.join(sub))
                .map_err(|e| format!("create dir {}: {}", sub, e))?;
        }

        // Collect all .letv.bak candidates in brain_vault_locked/ sorted by generation DESC
        let mut raw_bak_entries: Vec<(u64, PathBuf, String)> = Vec::new();
        if let Ok(entries) = fs::read_dir(&vault_dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if let Some(fname) = p.file_name().and_then(|s| s.to_str()).map(|s| s.to_string()) {
                    if fname.ends_with(".letv.bak") {
                        if let Some(gen) = parse_backup_gen(&fname) {
                            raw_bak_entries.push((gen, p, fname));
                        }
                    }
                }
            }
        }
        raw_bak_entries.sort_by(|a, b| b.0.cmp(&a.0));

        // Validate backups
        struct ValidBackup {
            gen: u64,
            bak_path: PathBuf,
            bib_path: PathBuf,
            sha: String,
            bytes: Vec<u8>,
            core: LetCore,
        }
        let mut valid_backups: Vec<ValidBackup> = Vec::new();
        for (gen, bak_path, fname) in &raw_bak_entries {
            let Ok(meta) = fs::metadata(bak_path) else {
                continue;
            };
            if !is_locked_readonly_meta(&meta) {
                continue;
            }
            let Ok(bytes) = fs::read(bak_path) else {
                continue;
            };
            if is_forbidden_executable_payload(&bytes) {
                continue;
            }
            let stem = fname.trim_end_matches(".letv.bak");
            let sha_path = vault_dir.join(format!("{}.sha256", stem));
            let Ok(sha_meta) = fs::metadata(&sha_path) else {
                continue;
            };
            if !is_locked_readonly_meta(&sha_meta) {
                continue;
            }
            let Ok(expected_sha) = fs::read_to_string(&sha_path) else {
                continue;
            };
            let actual_sha = sha256_hex(&bytes);
            if expected_sha.trim() != actual_sha {
                continue;
            }
            let Ok(payload) = nvme_vault::decode_frame(&bytes) else {
                continue;
            };
            let Ok(core) = LetCore::deserialize_state(&payload) else {
                continue;
            };
            let bib_path = vault_dir.join(format!("{}.bib.bak", stem));
            valid_backups.push(ValidBackup {
                gen: *gen,
                bak_path: bak_path.clone(),
                bib_path,
                sha: actual_sha,
                bytes,
                core,
            });
            // O(1) instant startup: raw_bak_entries is sorted newest-first, so stop at the newest valid 0444 backup!
            break;
        }

        let live_path = brain_dir.join("poplet_live.letv");
        let bib_path = brain_dir.join("notes_kjv.jsonl");
        let notes_path = brain_dir.join("user_notes.jsonl");

        // Check if live brain is valid
        let mut live_core_opt: Option<(LetCore, String)> = None;
        if let Ok(meta) = fs::metadata(&live_path) {
            if is_non_executable_meta(&meta) {
                if let Ok(bytes) = fs::read(&live_path) {
                    if !is_forbidden_executable_payload(&bytes) {
                        if let Ok(payload) = nvme_vault::decode_frame(&bytes) {
                            if let Ok(core) = LetCore::deserialize_state(&payload) {
                                live_core_opt = Some((core, sha256_hex(&bytes)));
                            }
                        }
                    }
                }
            }
        }

        // Check if bibliography was deleted while a valid backup has non-empty bib
        let bib_missing_needs_heal = !bib_path.exists()
            && valid_backups
                .first()
                .map(|b| b.bib_path.exists() && fs::metadata(&b.bib_path).map(|m| m.len() > 0).unwrap_or(false))
                .unwrap_or(false);

        if let Some((live_core, live_sha)) = live_core_opt {
            if !bib_missing_needs_heal {
                let wiki_records = load_wiki_records_from_path(&bib_path);
                let user_notes = load_user_notes_from_path(&notes_path);
                let max_gen = valid_backups.first().map(|b| b.gen).unwrap_or(0);
                let latest_sha = valid_backups
                    .first()
                    .map(|b| b.sha.clone())
                    .unwrap_or(live_sha);
                let mut guardian = Self {
                    home_dir: home_dir.to_path_buf(),
                    core: live_core,
                    generation: max_gen,
                    latest_sha256: latest_sha,
                    wiki_records,
                    user_notes,
                    chat_log: Vec::new(),
                    wiki_stream_active: false,
                    wiki_articles_streamed: 0,
                };
                if valid_backups.is_empty() {
                    guardian.save_checkpoint("genesis_init")?;
                }
                return Ok((
                    guardian,
                    HealReport {
                        healed_from_backup: false,
                        restored_generation: max_gen,
                        source_backup: None,
                        message: "Live brain verified healthy.".to_string(),
                    },
                ));
            }
        }

        // Live brain missing/corrupt/tainted OR bib missing -> self-heal from latest valid backup
        if let Some(best) = valid_backups.into_iter().next() {
            write_atomic_with_mode(&live_path, &best.bytes, 0o644)?;
            if best.bib_path.exists() {
                if let Ok(bib_bytes) = fs::read(&best.bib_path) {
                    write_atomic_with_mode(&bib_path, &bib_bytes, 0o644)?;
                }
            }
            let wiki_records = load_wiki_records_from_path(&bib_path);
            let user_notes = load_user_notes_from_path(&notes_path);
            let guardian = Self {
                home_dir: home_dir.to_path_buf(),
                core: best.core,
                generation: best.gen,
                latest_sha256: best.sha,
                wiki_records,
                user_notes,
                chat_log: Vec::new(),
                wiki_stream_active: false,
                wiki_articles_streamed: 0,
            };
            return Ok((
                guardian,
                HealReport {
                    healed_from_backup: true,
                    restored_generation: best.gen,
                    source_backup: Some(best.bak_path),
                    message: format!("Self-healed from locked backup gen {}", best.gen),
                },
            ));
        }

        // If backups existed in vault_dir but NONE were valid -> refuse silent wipe!
        if !raw_bak_entries.is_empty() {
            return Err(
                "All backups in brain_vault_locked/ failed 0444/SHA-256/LETV verification; refusing silent wipe."
                    .to_string(),
            );
        }

        // Brand-new install: initialize fresh LetCore + genesis checkpoint
        let core = LetCore::new(LetConfig::default());
        let mut guardian = Self {
            home_dir: home_dir.to_path_buf(),
            core,
            generation: 0,
            latest_sha256: String::new(),
            wiki_records: Vec::new(),
            user_notes: Vec::new(),
            chat_log: Vec::new(),
            wiki_stream_active: false,
            wiki_articles_streamed: 0,
        };
        guardian.save_checkpoint("genesis_init")?;
        let restored_gen = guardian.generation;
        Ok((
            guardian,
            HealReport {
                healed_from_backup: false,
                restored_generation: restored_gen,
                source_backup: None,
                message: "Initialized brand-new Poplet brain.".to_string(),
            },
        ))
    }

    pub fn save_checkpoint(&mut self, reason: &str) -> Result<BackupReceipt, String> {
        let payload = self.core.serialize_state();
        let frame = nvme_vault::encode_frame(&payload);
        if is_forbidden_executable_payload(&frame) {
            return Err("Encoded brain frame failed executable-payload firewall!".to_string());
        }

        let sha = sha256_hex(&frame);
        let sha8 = &sha[..8];

        let live_path = self.home_dir.join("brain/poplet_live.letv");
        write_atomic_with_mode(&live_path, &frame, 0o644)?;

        self.generation += 1;
        let stem = format!("poplet_brain_gen{:06}_{}", self.generation, sha8);
        let vault_dir = self.home_dir.join("brain_vault_locked");
        let bak_path = vault_dir.join(format!("{}.letv.bak", stem));
        let sha_path = vault_dir.join(format!("{}.sha256", stem));
        let bib_path = vault_dir.join(format!("{}.bib.bak", stem));

        write_atomic_with_mode(&bak_path, &frame, 0o444)?;
        write_atomic_with_mode(&sha_path, sha.as_bytes(), 0o444)?;
        let bib_jsonl = serialize_wiki_records_jsonl(&self.wiki_records);
        write_atomic_with_mode(&bib_path, bib_jsonl.as_bytes(), 0o444)?;

        self.latest_sha256 = sha.clone();

        let ts = std::time::UNIX_EPOCH.elapsed()
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let journal_path = self.home_dir.join("brain/journal.log");
        if let Ok(mut jf) = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&journal_path)
        {
            let _ = writeln!(
                jf,
                "{} gen={} sha8={} reason={}",
                ts, self.generation, sha8, reason
            );
        }

        Ok(BackupReceipt {
            generation: self.generation,
            sha256: sha,
            backup_path: bak_path,
            sha_path,
        })
    }

    pub fn verify_all_locked_backups(&self) -> Result<usize, String> {
        let vault_dir = self.home_dir.join("brain_vault_locked");
        let mut bak_count = 0usize;
        let entries = fs::read_dir(&vault_dir)
            .map_err(|e| format!("read_dir {}: {}", vault_dir.display(), e))?;

        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_file() {
                continue;
            }
            let meta = fs::metadata(&p).map_err(|e| format!("metadata {}: {}", p.display(), e))?;
            if !is_locked_readonly_meta(&meta) {
                return Err(format!(
                    "Locked backup {} is not strictly read-only 0444",
                    p.display()
                ));
            }
            let fname = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
            if fname.ends_with(".letv.bak") {
                let bytes = fs::read(&p).map_err(|e| format!("read {}: {}", p.display(), e))?;
                if is_forbidden_executable_payload(&bytes) {
                    return Err(format!("Backup {} failed executable firewall", p.display()));
                }
                let stem = fname.trim_end_matches(".letv.bak");
                let sha_path = vault_dir.join(format!("{}.sha256", stem));
                let expected_sha = fs::read_to_string(&sha_path)
                    .map_err(|e| format!("missing sha256 {}: {}", sha_path.display(), e))?;
                if expected_sha.trim() != sha256_hex(&bytes) {
                    return Err(format!("SHA-256 mismatch on {}", p.display()));
                }
                nvme_vault::decode_frame(&bytes)
                    .map_err(|e| format!("decode_frame {}: {}", p.display(), e))?;
                bak_count += 1;
            }
        }
        Ok(bak_count)
    }

    pub fn latest_vault_shortcode(&self) -> String {
        self.latest_sha256.chars().take(8).collect()
    }

    pub fn ceremonial_purge_all_backups(
        &mut self,
        phrase: &str,
        expected_code: &str,
        provided_code: &str,
        interactive_tty: bool,
    ) -> Result<(), String> {
        if !interactive_tty {
            return Err("Purge blocked: requires interactive human TTY.".to_string());
        }
        if phrase != "FORGET POPLET FOREVER" {
            return Err("Purge blocked: exact ceremonial phrase mismatch.".to_string());
        }
        if expected_code.is_empty()
            || expected_code != provided_code
            || expected_code != self.latest_vault_shortcode()
        {
            return Err("Purge blocked: vault short-code mismatch.".to_string());
        }

        let vault_dir = self.home_dir.join("brain_vault_locked");
        if let Ok(entries) = fs::read_dir(&vault_dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_file() {
                    let _ = set_file_mode(&p, 0o644);
                    let _ = fs::remove_file(&p);
                }
            }
        }
        Ok(())
    }

    pub fn learn_text_chunk(&mut self, text: &str, surprisal_gated: bool) {
        let bytes = text.as_bytes();
        if bytes.len() < 2 {
            return;
        }
        if !surprisal_gated {
            for w in bytes.windows(2).take(4096) {
                self.core.step_byte(w[0], w[1]);
            }
        } else {
            let mut updates = 0usize;
            for w in bytes.windows(2).take(4096) {
                let (bpb, _) = self.core.predict_byte_frozen(w[0], w[1]);
                if bpb > 1.15 {
                    self.core.step_byte(w[0], w[1]);
                    updates += 1;
                    if updates >= 512 {
                        break;
                    }
                }
            }
        }
        self.core.run_dmn_rem_sleep(2);
    }

    pub fn record_wiki_seed(&mut self, rec: &ConceptNoteRecord) -> Result<(), String> {
        if let Some(existing) = self
            .wiki_records
            .iter_mut()
            .find(|r| r.title.eq_ignore_ascii_case(&rec.title))
        {
            *existing = rec.clone();
        } else {
            self.wiki_records.push(rec.clone());
        }
        let bib_path = self.home_dir.join("brain/notes_kjv.jsonl");
        let serialized = serialize_wiki_records_jsonl(&self.wiki_records);
        write_atomic_with_mode(&bib_path, serialized.as_bytes(), 0o644)?;

        let chunk = format!(
            "{}: {} {}",
            rec.title,
            rec.definition,
            rec.equations.first().cloned().unwrap_or_default()
        );
        self.learn_text_chunk(&chunk, true);
        Ok(())
    }

    pub fn record_user_note(&mut self, filename: &str, content: &str) -> Result<(), String> {
        self.user_notes
            .push((filename.to_string(), content.to_string()));
        let notes_path = self.home_dir.join("brain/user_notes.jsonl");
        let mut out = String::new();
        for (n, c) in &self.user_notes {
            out.push_str(&format!(
                "{{\"name\":\"{}\",\"content\":\"{}\"}}\n",
                crate::companion::json_escape(n),
                crate::companion::json_escape(c)
            ));
        }
        write_atomic_with_mode(&notes_path, out.as_bytes(), 0o644)?;
        self.learn_text_chunk(content, true);
        Ok(())
    }

    pub fn answer_query(&mut self, query: &str) -> String {
        self.chat_log.push(ChatMessage {
            speaker: "You".to_string(),
            text: query.to_string(),
        });

        let norm = |s: &str| -> String {
            s.to_lowercase()
                .replace("'s", "")
                .chars()
                .map(|c| if c.is_alphanumeric() || c.is_whitespace() { c } else { ' ' })
                .collect()
        };
        let q_norm = norm(query);
        let q_tokens: Vec<&str> = q_norm
            .split_whitespace()
            .filter(|w| {
                w.len() >= 3
                    && !matches!(
                        *w,
                        "what" | "tell" | "and" | "its" | "the" | "for" | "with" | "about" | "how"
                    )
            })
            .collect();

        let mut best_wiki: Option<(&ConceptNoteRecord, usize)> = None;
        for rec in &self.wiki_records {
            let title_norm = norm(&rec.title);
            let mut score = 0usize;
            if q_norm.contains(&title_norm) && !title_norm.is_empty() {
                score += 100;
            }
            for tok in &q_tokens {
                if title_norm.contains(tok) {
                    score += 10;
                } else if rec.definition.to_lowercase().contains(tok) {
                    score += 2;
                }
            }
            if score > 0 && best_wiki.map(|(_, s)| score > s).unwrap_or(true) {
                best_wiki = Some((rec, score));
            }
        }

        let reply = if let Some((rec, _)) = best_wiki {
            let mut parts = Vec::new();
            parts.push(format!("Here is what I know about {}:", rec.title));
            if !rec.definition.is_empty() {
                parts.push(format!("Definition: {}", rec.definition));
            }
            if !rec.equations.is_empty() {
                parts.push(format!("Equations: {}", rec.equations.join(" ; ")));
            }
            if !rec.bibliography.is_empty() {
                parts.push(format!("Bibliography: {}", rec.bibliography.join(" | ")));
            }
            parts.join("\n")
        } else {
            // Check user notes
            let mut best_note: Option<&(String, String)> = None;
            for note in &self.user_notes {
                let hay = format!("{} {}", note.0, note.1).to_lowercase();
                if q_tokens.iter().any(|t| hay.contains(t)) {
                    best_note = Some(note);
                    break;
                }
            }
            if let Some((name, content)) = best_note {
                format!("From your note '{}': {}", name, content)
            } else {
                let spark_bytes = self.core.generate_bytes_frozen(b"H", 24, 0.7, 1);
                let spark: String = spark_bytes
                    .into_iter()
                    .filter(|b| b.is_ascii_graphic() || *b == b' ')
                    .map(|b| b as char)
                    .collect();
                format!(
                    "Hello! I am Poplet, your warm learning companion. (Neural spark: {})",
                    spark.trim()
                )
            }
        };

        self.chat_log.push(ChatMessage {
            speaker: "Poplet".to_string(),
            text: reply.clone(),
        });
        reply
    }

    pub fn apply_steward_feedback(&mut self, positive_love: bool) -> String {
        let reward = if positive_love { 1.0 } else { -0.5 };
        self.core
            .ingest_apex_tool_jsonl_and_reflex("{\"steward_feedback\":true}", reward);
        if positive_love {
            "Thank you! Poplet felt your encouragement and warmed her memory resonance."
                .to_string()
        } else {
            "Poplet noted your gentle correction and will be more careful.".to_string()
        }
    }

    pub fn synthesize_voice_to_wav(&self) -> Result<PathBuf, String> {
        let pcm = self.core.synthesize_spoken_reply_pcm();
        let path = self.home_dir.join("creations/poplet_voice.wav");
        write_wav_16bit_mono(&path, &pcm, 44100)?;
        Ok(path)
    }

    pub fn compose_song_to_wav(&mut self) -> Result<PathBuf, String> {
        let pcm = sensory_shell::compose_polyphonic_motif(
            b"Poplet Love",
            220.0,
            3.0,
            44100,
        );
        let path = self.home_dir.join("creations/poplet_song.wav");
        write_wav_16bit_mono(&path, &pcm, 44100)?;
        Ok(path)
    }

    pub fn telemetry_snapshot(&mut self) -> PopletTelemetry {
        let locked_backups_count = self.verify_all_locked_backups().unwrap_or(0);
        let gpu_temp_c = self
            .core
            .poll_gpu_temp_and_update_phase()
            .or(self.core.gpu_temp_c)
            .unwrap_or(0.0);
        let is_rem_sleep = matches!(
            self.core.phase,
            crate::core::let_core::CircadianPhase::DmnRemSleep
        );
        PopletTelemetry {
            step_t: self.core.step_t,
            witness_dim: self.core.witness_dim(),
            lola_spine_len: self.core.lola_spine_len(),
            crystallized_bricks: self.core.crystallized_bricks.len(),
            open_knots: self.core.open_knots.len(),
            wiki_concepts_known: self.wiki_records.len(),
            locked_backups_count,
            latest_vault_code: self.latest_vault_shortcode(),
            is_rem_sleep,
            gpu_temp_c,
            wiki_stream_active: self.wiki_stream_active,
            wiki_articles_streamed: self.wiki_articles_streamed,
        }
    }
}

unsafe impl Send for BrainGuardian {}
unsafe impl Sync for BrainGuardian {}
