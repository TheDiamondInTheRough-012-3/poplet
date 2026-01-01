use std::fs;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

use canon_let::companion::brain_guardian::{
    is_forbidden_executable_payload, sha256_hex, BrainGuardian,
};
use canon_let::companion::ui_shell::{
    apply_outer_gui_update, ensure_default_ui_files, load_ui_theme, undo_outer_gui_update,
};
use canon_let::core::let_core::{LetConfig, LetCore};

#[test]
fn test_let_core_byte_prediction_and_learning() {
    let mut core = LetCore::new(LetConfig::default());
    let sample = b"In the beginning God created the heaven and the earth.";
    for w in sample.windows(2) {
        let _ = core.step_byte(w[0], w[1]);
    }
    let (bpb, pred) = core.predict_byte_frozen(b'I', b'n');
    assert!(bpb.is_finite() && bpb > 0.0);
    let _ = pred;
}

#[test]
fn test_brain_guardian_0444_backup_self_heal_and_anti_elf() {
    assert!(is_forbidden_executable_payload(b"\x7fELF\x02\x01\x01\x00"));
    assert!(is_forbidden_executable_payload(b"#!/bin/sh\necho bad\n"));

    let tmp = std::env::temp_dir().join(format!("poplet_smoke_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();

    let (mut guardian, heal) = BrainGuardian::open_or_self_heal(&tmp).unwrap();
    assert!(!heal.healed_from_backup);
    guardian.learn_text_chunk("Definition: A prime number has exactly two divisors.", false);
    let rec = guardian.save_checkpoint("prime_seed").unwrap();
    assert!(rec.backup_path.exists());

    #[cfg(unix)]
    {
        let mode = fs::metadata(&rec.backup_path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o444, "backup must be strictly 0444 read-only non-executable");
    }
    #[cfg(not(unix))]
    {
        assert!(
            fs::metadata(&rec.backup_path).unwrap().permissions().readonly(),
            "backup must be strictly read-only"
        );
    }

    let (bpb_before, pred_before) = guardian.core.predict_byte_frozen(b'p', b'r');
    drop(guardian);

    // Corrupt live vault and verify exact self-healing
    let live_path = tmp.join("brain/poplet_live.letv");
    if live_path.exists() {
        fs::write(&live_path, b"corrupted_bytes").unwrap();
    }
    let (mut healed, rep) = BrainGuardian::open_or_self_heal(&tmp).unwrap();
    assert!(rep.healed_from_backup);
    let (bpb_after, pred_after) = healed.core.predict_byte_frozen(b'p', b'r');
    assert!((bpb_before - bpb_after).abs() < 1e-6 && pred_before == pred_after);

    // Verify decoupled outer GUI update never touches brain
    ensure_default_ui_files(&tmp).unwrap();
    let sha_before = sha256_hex(&fs::read(tmp.join("brain/poplet_live.letv")).unwrap());
    let pack = tmp.join("pack");
    fs::create_dir_all(&pack).unwrap();
    fs::write(
        pack.join("theme_grandma.ini"),
        "window_title = Cozy Poplet\nbase_font_px = 20\nbg_hex = #FAF3E0\naccent_hex = #2B6CB0\n",
    )
    .unwrap();
    apply_outer_gui_update(&tmp, &pack).unwrap();
    assert_eq!(load_ui_theme(&tmp).unwrap().window_title, "Cozy Poplet");
    undo_outer_gui_update(&tmp).unwrap();
    let sha_after = sha256_hex(&fs::read(tmp.join("brain/poplet_live.letv")).unwrap());
    assert_eq!(sha_before, sha_after);

    if let Ok(entries) = fs::read_dir(tmp.join("brain_vault_locked")) {
        for e in entries.flatten() {
            #[cfg(unix)]
            {
                let _ = fs::set_permissions(e.path(), fs::Permissions::from_mode(0o644));
            }
            #[cfg(not(unix))]
            {
                if let Ok(meta) = fs::metadata(e.path()) {
                    let mut perms = meta.permissions();
                    perms.set_readonly(false);
                    let _ = fs::set_permissions(e.path(), perms);
                }
            }
        }
    }
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn test_cross_variation_selector_bijection() {
    let mut encoded = String::from("\u{271D}\u{FE0F}");
    for b in 0u8..=255u8 {
        if b < 16 {
            encoded.push(char::from_u32(0xFE00 + b as u32).unwrap());
        } else {
            encoded.push(char::from_u32(0xE0100 + (b as u32 - 16)).unwrap());
        }
    }
    let mut decoded = Vec::new();
    for ch in encoded.chars().skip(2) {
        let cp = ch as u32;
        if (0xFE00..=0xFE0F).contains(&cp) {
            decoded.push((cp - 0xFE00) as u8);
        } else if (0xE0100..=0xE01EF).contains(&cp) {
            decoded.push(((cp - 0xE0100) + 16) as u8);
        }
    }
    let expected: Vec<u8> = (0u8..=255u8).collect();
    assert_eq!(decoded, expected);
}
