use std::env;
use std::io::{self, BufRead, IsTerminal, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use canon_let::companion::api_server::start_local_api_server;
use canon_let::companion::brain_guardian::BrainGuardian;
use canon_let::companion::inbox_eater::process_inbox_once;
use canon_let::companion::ui_shell::{apply_outer_gui_update, ensure_default_ui_files, undo_outer_gui_update};
use canon_let::companion::x11_window::run_native_x11_gui;

fn default_home_dir() -> PathBuf {
    if let Ok(exe) = env::current_exe() {
        if let Some(dir) = exe.parent() {
            // If running from POPLET/poplet directly:
            if dir.join("POPLET_SPEC.md").exists() || dir.join("inbox").exists() {
                return dir.to_path_buf();
            }
            // If running from POPLET/target/release/poplet:
            if let Some(root) = dir.parent().and_then(|p| p.parent()) {
                if root.join("POPLET_SPEC.md").exists() {
                    return root.to_path_buf();
                }
            }
        }
    }
    if let Ok(cwd) = env::current_dir() {
        if cwd.join("POPLET_SPEC.md").exists() {
            return cwd;
        }
    }
    PathBuf::from("./poplet_data")
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut home_dir = default_home_dir();
    let mut headless = false;
    let mut cmd_status = false;
    let mut cmd_ask: Option<String> = None;
    let mut cmd_eat_inbox = false;
    let mut cmd_stream_wiki = false;
    let mut cmd_restore_newborn = false;
    let mut cmd_update_gui: Option<PathBuf> = None;
    let mut cmd_undo_gui = false;
    let mut cmd_destroy = false;
    let mut cmd_unpack_cross: Option<(PathBuf, PathBuf)> = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--home" => {
                i += 1;
                if i < args.len() {
                    home_dir = PathBuf::from(&args[i]);
                }
            }
            "--headless" => headless = true,
            "--status" => cmd_status = true,
            "--ask" => {
                i += 1;
                if i < args.len() {
                    cmd_ask = Some(args[i].clone());
                }
            }
            "--eat-inbox" => cmd_eat_inbox = true,
            "--stream-wiki" => cmd_stream_wiki = true,
            "--restore-genesis-newborn" => cmd_restore_newborn = true,
            "--update-gui" => {
                i += 1;
                if i < args.len() {
                    cmd_update_gui = Some(PathBuf::from(&args[i]));
                }
            }
            "--undo-gui" => cmd_undo_gui = true,
            "--destroy-brain-forever" => cmd_destroy = true,
            "--unpack-cross" => {
                if i + 2 < args.len() {
                    cmd_unpack_cross = Some((PathBuf::from(&args[i + 1]), PathBuf::from(&args[i + 2])));
                    i += 2;
                }
            }
            _ => {}
        }
        i += 1;
    }

    if let Some((cross_path, out_dir)) = cmd_unpack_cross {
        let text = std::fs::read_to_string(&cross_path).expect("read cross file");
        let trimmed = text.trim_end_matches(&['\r', '\n'][..]);
        let mut chars = trimmed.chars();
        assert_eq!(chars.next(), Some('\u{271D}'), "missing U+271D cross");
        assert_eq!(chars.next(), Some('\u{FE0F}'), "missing U+FE0F presentation");
        let mut xz_bytes = Vec::new();
        for ch in chars {
            let cp = ch as u32;
            if (0xFE00..=0xFE0F).contains(&cp) {
                xz_bytes.push((cp - 0xFE00) as u8);
            } else if (0xE0100..=0xE01EF).contains(&cp) {
                xz_bytes.push(((cp - 0xE0100) + 16) as u8);
            }
        }
        std::fs::create_dir_all(&out_dir).expect("create out_dir");
        let mut child = std::process::Command::new("xz")
            .arg("-dc")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .expect("spawn xz -dc");
        let mut stdin_pipe = child.stdin.take().unwrap();
        let writer = thread::spawn(move || {
            let _ = stdin_pipe.write_all(&xz_bytes);
        });
        let out = child.wait_with_output().expect("wait xz");
        let _ = writer.join();
        assert!(out.status.success(), "xz -dc failed");
        if out.stdout.starts_with(b"\x7fELF") {
            let bin_out = out_dir.join("poplet");
            std::fs::write(&bin_out, &out.stdout).expect("write poplet");
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&bin_out, std::fs::Permissions::from_mode(0o755)).unwrap();
            }
        } else {
            let mut tar_child = std::process::Command::new("tar")
                .arg("-xf")
                .arg("-")
                .arg("-C")
                .arg(&out_dir)
                .stdin(std::process::Stdio::piped())
                .spawn()
                .expect("spawn tar");
            let mut tar_in = tar_child.stdin.take().unwrap();
            let tar_bytes = out.stdout;
            let tar_writer = thread::spawn(move || {
                let _ = tar_in.write_all(&tar_bytes);
            });
            assert!(tar_child.wait().unwrap().success(), "tar extract failed");
            let _ = tar_writer.join();
        }
        println!("Unpacked Cross Emote -> {}", out_dir.display());
        return;
    }

    if let Err(e) = ensure_default_ui_files(&home_dir) {
        eprintln!("Failed to initialize UI files: {e}");
        std::process::exit(1);
    }

    if let Some(pack_dir) = cmd_update_gui {
        match apply_outer_gui_update(&home_dir, &pack_dir) {
            Ok(files) => {
                println!("Updated outer GUI files ({}): {}", files.len(), files.join(", "));
                return;
            }
            Err(e) => {
                eprintln!("GUI update failed: {e}");
                std::process::exit(1);
            }
        }
    }

    if cmd_undo_gui {
        match undo_outer_gui_update(&home_dir) {
            Ok(()) => {
                println!("Restored previous outer GUI look cleanly (brain untouched).");
                return;
            }
            Err(e) => {
                eprintln!("GUI undo failed: {e}");
                std::process::exit(1);
            }
        }
    }

    let (mut guardian, heal) = match BrainGuardian::open_or_self_heal(&home_dir) {
        Ok(res) => res,
        Err(e) => {
            eprintln!("Failed to open Poplet brain: {e}");
            std::process::exit(1);
        }
    };

    if heal.healed_from_backup {
        println!("Self-healed brain: {}", heal.message);
    }

    if cmd_destroy {
        let is_tty = io::stdin().is_terminal();
        if !is_tty {
            eprintln!("Refusing --destroy-brain-forever without an interactive TTY.");
            std::process::exit(1);
        }
        let code = guardian.latest_vault_shortcode();
        println!("====================================================");
        println!("CEREMONIAL BRAIN WIPE — THIS CANNOT BE UNDONE");
        println!("Vault Shortcode: {code}");
        println!("Type exact phrase: FORGET POPLET FOREVER");
        print!("> ");
        let _ = io::stdout().flush();

        let stdin = io::stdin();
        let mut lines = stdin.lock().lines();
        let phrase = lines.next().and_then(|r| r.ok()).unwrap_or_default();

        print!("Enter Vault Shortcode ({code}): ");
        let _ = io::stdout().flush();
        let entered_code = lines.next().and_then(|r| r.ok()).unwrap_or_default();

        match guardian.ceremonial_purge_all_backups(
            phrase.trim(),
            &code,
            entered_code.trim(),
            is_tty,
        ) {
            Ok(()) => {
                println!("Ceremonial purge completed: all locked backups removed.");
                return;
            }
            Err(e) => {
                eprintln!("Ceremony aborted: {e}");
                std::process::exit(1);
            }
        }
    }

    if cmd_status {
        let t = guardian.telemetry_snapshot();
        println!("Poplet Status:");
        println!("  Home: {}", home_dir.display());
        println!("  Step: {}", t.step_t);
        println!("  Witness Dim: {}D (LOLA Spine: {})", t.witness_dim, t.lola_spine_len);
        println!("  Wiki Concepts: {}", t.wiki_concepts_known);
        println!("  Crystallized Bricks: {}", t.crystallized_bricks);
        println!("  Locked 0444 Backups: {}", t.locked_backups_count);
        println!("  Vault Shortcode: {}", t.latest_vault_code);
        return;
    }

    if let Some(q) = cmd_ask {
        let ans = guardian.answer_query(&q);
        println!("{ans}");
        let _ = guardian.save_checkpoint("cli_ask");
        return;
    }

    if cmd_eat_inbox {
        match process_inbox_once(&mut guardian) {
            Ok(rep) => {
                println!(
                    "Inbox digested: user_files={}, ephemeral_shards_deleted={}, wiki_records={}, bytes={}",
                    rep.user_files_archived,
                    rep.ephemeral_shards_deleted,
                    rep.wiki_records_indexed,
                    rep.bytes_digested
                );
                return;
            }
            Err(e) => {
                eprintln!("Inbox digest failed: {e}");
                std::process::exit(1);
            }
        }
    }

    if cmd_restore_newborn {
        let vault_dir = home_dir.join("brain_vault_locked");
        let mut gen1_bak: Option<PathBuf> = None;
        if let Ok(entries) = std::fs::read_dir(&vault_dir) {
            for e in entries.flatten() {
                let name = e.file_name().to_string_lossy().to_string();
                if name.starts_with("poplet_brain_gen000001_") && name.ends_with(".letv.bak") {
                    gen1_bak = Some(e.path());
                    break;
                }
            }
        }
        let Some(bak_path) = gen1_bak else {
            eprintln!("Could not find newborn genesis backup gen000001 in {}", vault_dir.display());
            std::process::exit(1);
        };
        let raw_bytes = std::fs::read(&bak_path).expect("read gen000001");
        let payload = canon_let::core::nvme_vault::decode_frame(&raw_bytes).expect("decode LETV");
        let pure_core = canon_let::core::let_core::LetCore::deserialize_state(&payload).expect("deserialize newborn LetCore");
        guardian.core = pure_core;
        guardian.wiki_records.clear();
        guardian.wiki_articles_streamed = 0;
        guardian.wiki_stream_active = false;
        let bib_live = home_dir.join("brain/notes_kjv.jsonl");
        let _ = std::fs::write(&bib_live, b"");
        let cursor_path = home_dir.join("brain/wiki_cursor.txt");
        if cursor_path.exists() {
            let _ = std::fs::remove_file(&cursor_path);
        }
        match guardian.save_checkpoint("restore_genesis_newborn_no_local_notes") {
            Ok(rec) => {
                println!(
                    "Restored Poplet to pure newborn genesis state (0 Local Notes concepts, step={}, gen={}, sha8={}).",
                    guardian.core.step_t,
                    rec.generation,
                    &rec.sha256[..8]
                );
                return;
            }
            Err(e) => {
                eprintln!("Failed to seal newborn checkpoint: {e}");
                std::process::exit(1);
            }
        }
    }

    if cmd_stream_wiki {
        eprintln!(
            "Bulk Local Notes firehose is disabled: \"Don't train it casually; it is a baby and will grow as a person might.\""
        );
        std::process::exit(1);
    }

    let shared = Arc::new(Mutex::new(guardian));
    let server = match start_local_api_server(Arc::clone(&shared), "127.0.0.1:7777") {
        Ok(s) => s,
        Err(_) => match start_local_api_server(Arc::clone(&shared), "127.0.0.1:0") {
            Ok(s) => s,
            Err(e) => {
                eprintln!("Failed to start local API server: {e}");
                std::process::exit(1);
            }
        },
    };

    let url = format!("http://{}", server.local_addr);
    println!("Poplet local web companion: {url}");

    if !headless {
        if let Err(e) = run_native_x11_gui(Arc::clone(&shared)) {
            eprintln!("Native X11 GUI unavailable ({e}); opening browser companion at {url}");
            open_local_browser(&url);
            run_headless_loop(&shared);
        }
    } else {
        run_headless_loop(&shared);
    }

    server.shutdown();
}

fn open_local_browser(url: &str) {
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("cmd").args(["/C", "start", "", url]).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(url).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if env::var_os("DISPLAY").is_some() || env::var_os("WAYLAND_DISPLAY").is_some() {
            let _ = std::process::Command::new("xdg-open").arg(url).spawn();
        }
    }
}

fn run_headless_loop(shared: &Arc<Mutex<BrainGuardian>>) {
    loop {
        if let Ok(mut g) = shared.lock() {
            let _ = process_inbox_once(&mut g);
        }
        thread::sleep(Duration::from_millis(1500));
    }
}
