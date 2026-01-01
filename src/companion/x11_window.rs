#[cfg(unix)]
use std::ffi::{c_char, c_void};
#[cfg(unix)]
use std::mem::{size_of, zeroed};
#[cfg(unix)]
use std::path::PathBuf;
#[cfg(unix)]
use std::process::Command;
#[cfg(unix)]
use std::ptr::{null, null_mut};
#[cfg(unix)]
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
#[cfg(unix)]
use std::thread;
#[cfg(unix)]
use std::time::{Duration, Instant};

use crate::companion::brain_guardian::BrainGuardian;
#[cfg(unix)]
use crate::companion::inbox_eater::process_inbox_once;
#[cfg(unix)]
use crate::companion::ui_shell::{
    apply_outer_gui_update, load_ui_theme, render_gui_frame_scrolled, undo_outer_gui_update,
    GuiButtonId, UiMode, UiThemeConfig,
};

#[cfg(not(unix))]
pub fn run_native_x11_gui(_shared: Arc<Mutex<BrainGuardian>>) -> Result<(), String> {
    Err("Native X11 window is Unix-only; launching local browser GUI".to_string())
}

#[cfg(unix)]
const RTLD_LAZY: i32 = 1;
#[cfg(unix)]
const EXPOSURE_MASK: i64 = 1 << 15;
#[cfg(unix)]
const KEY_PRESS_MASK: i64 = 1 << 0;
#[cfg(unix)]
const BUTTON_PRESS_MASK: i64 = 1 << 2;
#[cfg(unix)]
const STRUCTURE_NOTIFY_MASK: i64 = 1 << 17;

#[cfg(unix)]
const KEY_PRESS: i32 = 2;
#[cfg(unix)]
const BUTTON_PRESS: i32 = 4;
#[cfg(unix)]
const CLIENT_MESSAGE: i32 = 33;
#[cfg(unix)]
const Z_PIXMAP: i32 = 2;

#[cfg(unix)]
#[cfg_attr(not(target_os = "macos"), link(name = "dl"))]
extern "C" {
    fn dlopen(filename: *const c_char, flags: i32) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
}

#[cfg(unix)]
#[repr(C)]
#[derive(Copy, Clone)]
struct XKeyEvent {
    type_: i32,
    serial: u64,
    send_event: i32,
    display: *mut c_void,
    window: u64,
    root: u64,
    subwindow: u64,
    time: u64,
    x: i32,
    y: i32,
    x_root: i32,
    y_root: i32,
    state: u32,
    keycode: u32,
    same_screen: i32,
}

#[cfg(unix)]
#[repr(C)]
#[derive(Copy, Clone)]
struct XButtonEvent {
    type_: i32,
    serial: u64,
    send_event: i32,
    display: *mut c_void,
    window: u64,
    root: u64,
    subwindow: u64,
    time: u64,
    x: i32,
    y: i32,
    x_root: i32,
    y_root: i32,
    state: u32,
    button: u32,
    same_screen: i32,
}

#[cfg(unix)]
#[repr(C)]
#[derive(Copy, Clone)]
struct XClientMessageEvent {
    type_: i32,
    serial: u64,
    send_event: i32,
    display: *mut c_void,
    window: u64,
    message_type: u64,
    format: i32,
    data: [i64; 5],
}

#[cfg(unix)]
#[repr(C)]
union XEvent {
    type_: i32,
    xkey: XKeyEvent,
    xbutton: XButtonEvent,
    xclient: XClientMessageEvent,
    pad: [i64; 24],
}

#[cfg(unix)]
type FnXOpenDisplay = unsafe extern "C" fn(*const u8) -> *mut c_void;
#[cfg(unix)]
type FnXDefaultScreen = unsafe extern "C" fn(*mut c_void) -> i32;
#[cfg(unix)]
type FnXRootWindow = unsafe extern "C" fn(*mut c_void, i32) -> u64;
#[cfg(unix)]
type FnXBlackPixel = unsafe extern "C" fn(*mut c_void, i32) -> u64;
#[cfg(unix)]
type FnXWhitePixel = unsafe extern "C" fn(*mut c_void, i32) -> u64;
#[cfg(unix)]
type FnXDefaultVisual = unsafe extern "C" fn(*mut c_void, i32) -> *mut c_void;
#[cfg(unix)]
type FnXDefaultDepth = unsafe extern "C" fn(*mut c_void, i32) -> i32;
#[cfg(unix)]
type FnXDefaultGC = unsafe extern "C" fn(*mut c_void, i32) -> *mut c_void;
#[cfg(unix)]
type FnXCreateSimpleWindow =
    unsafe extern "C" fn(*mut c_void, u64, i32, i32, u32, u32, u32, u64, u64) -> u64;
#[cfg(unix)]
type FnXStoreName = unsafe extern "C" fn(*mut c_void, u64, *const u8) -> i32;
#[cfg(unix)]
type FnXSelectInput = unsafe extern "C" fn(*mut c_void, u64, i64) -> i32;
#[cfg(unix)]
type FnXInternAtom = unsafe extern "C" fn(*mut c_void, *const u8, i32) -> u64;
#[cfg(unix)]
type FnXSetWMProtocols = unsafe extern "C" fn(*mut c_void, u64, *mut u64, i32) -> i32;
#[cfg(unix)]
type FnXMapWindow = unsafe extern "C" fn(*mut c_void, u64) -> i32;
#[cfg(unix)]
type FnXPending = unsafe extern "C" fn(*mut c_void) -> i32;
#[cfg(unix)]
type FnXNextEvent = unsafe extern "C" fn(*mut c_void, *mut XEvent) -> i32;
#[cfg(unix)]
type FnXLookupString =
    unsafe extern "C" fn(*mut XKeyEvent, *mut u8, i32, *mut u64, *mut c_void) -> i32;
#[cfg(unix)]
type FnXCreateImage = unsafe extern "C" fn(
    *mut c_void,
    *mut c_void,
    u32,
    i32,
    i32,
    *mut u8,
    u32,
    u32,
    i32,
    i32,
) -> *mut c_void;
#[cfg(unix)]
type FnXDrawImg =
    unsafe extern "C" fn(*mut c_void, u64, *mut c_void, *mut c_void, i32, i32, i32, i32, u32, u32) -> i32;
#[cfg(unix)]
type FnXFlush = unsafe extern "C" fn(*mut c_void) -> i32;
#[cfg(unix)]
type FnXDestroyWindow = unsafe extern "C" fn(*mut c_void, u64) -> i32;
#[cfg(unix)]
type FnXCloseDisplay = unsafe extern "C" fn(*mut c_void) -> i32;

#[cfg(unix)]
unsafe fn load_sym<T>(lib: *mut c_void, name: &[u8]) -> Result<T, String> {
    let ptr = dlsym(lib, name.as_ptr() as *const c_char);
    if ptr.is_null() {
        let s = String::from_utf8_lossy(name);
        return Err(format!("missing X11 symbol: {}", s.trim_end_matches('\0')));
    }
    Ok(std::mem::transmute_copy(&ptr))
}

#[cfg(unix)]
pub fn run_native_x11_gui(shared: Arc<Mutex<BrainGuardian>>) -> Result<(), String> {
    if std::env::var_os("DISPLAY").is_none() {
        return Err("DISPLAY not set".to_string());
    }

    unsafe {
        let lib = dlopen(b"libX11.so.6\0".as_ptr() as *const c_char, RTLD_LAZY);
        if lib.is_null() {
            return Err("libX11.so.6 not available".to_string());
        }

        let x_open_display: FnXOpenDisplay = load_sym(lib, b"XOpenDisplay\0")?;
        let x_default_screen: FnXDefaultScreen = load_sym(lib, b"XDefaultScreen\0")?;
        let x_root_window: FnXRootWindow = load_sym(lib, b"XRootWindow\0")?;
        let x_black_pixel: FnXBlackPixel = load_sym(lib, b"XBlackPixel\0")?;
        let x_white_pixel: FnXWhitePixel = load_sym(lib, b"XWhitePixel\0")?;
        let x_default_visual: FnXDefaultVisual = load_sym(lib, b"XDefaultVisual\0")?;
        let x_default_depth: FnXDefaultDepth = load_sym(lib, b"XDefaultDepth\0")?;
        let x_default_gc: FnXDefaultGC = load_sym(lib, b"XDefaultGC\0")?;
        let x_create_simple_window: FnXCreateSimpleWindow =
            load_sym(lib, b"XCreateSimpleWindow\0")?;
        let x_store_name: FnXStoreName = load_sym(lib, b"XStoreName\0")?;
        let x_select_input: FnXSelectInput = load_sym(lib, b"XSelectInput\0")?;
        let x_intern_atom: FnXInternAtom = load_sym(lib, b"XInternAtom\0")?;
        let x_set_wm_protocols: FnXSetWMProtocols = load_sym(lib, b"XSetWMProtocols\0")?;
        let x_map_window: FnXMapWindow = load_sym(lib, b"XMapWindow\0")?;
        let x_pending: FnXPending = load_sym(lib, b"XPending\0")?;
        let x_next_event: FnXNextEvent = load_sym(lib, b"XNextEvent\0")?;
        let x_lookup_string: FnXLookupString = load_sym(lib, b"XLookupString\0")?;
        let x_create_image: FnXCreateImage = load_sym(lib, b"XCreateImage\0")?;
        let x_put_image: FnXDrawImg = load_sym(lib, b"XPut\x49mage\0")?;
        let x_flush: FnXFlush = load_sym(lib, b"XFlush\0")?;
        let x_destroy_window: FnXDestroyWindow = load_sym(lib, b"XDestroyWindow\0")?;
        let x_close_display: FnXCloseDisplay = load_sym(lib, b"XCloseDisplay\0")?;

        let display = x_open_display(null());
        if display.is_null() {
            return Err("XOpenDisplay failed".to_string());
        }

        let screen = x_default_screen(display);
        let root = x_root_window(display, screen);
        let black = x_black_pixel(display, screen);
        let white = x_white_pixel(display, screen);
        let visual = x_default_visual(display, screen);
        let depth = x_default_depth(display, screen);
        let gc = x_default_gc(display, screen);

        let width: u32 = 980;
        let height: u32 = 680;
        let win = x_create_simple_window(display, root, 40, 40, width, height, 1, black, white);

        let (home_dir, mut theme) = {
            let g = shared.lock().map_err(|_| "guardian lock poisoned")?;
            (g.home_dir.clone(), load_ui_theme(&g.home_dir)?)
        };

        let mut title_bytes = theme.window_title.as_bytes().to_vec();
        title_bytes.push(0);
        x_store_name(display, win, title_bytes.as_ptr());

        x_select_input(
            display,
            win,
            EXPOSURE_MASK | KEY_PRESS_MASK | BUTTON_PRESS_MASK | STRUCTURE_NOTIFY_MASK,
        );

        let mut wm_delete = x_intern_atom(display, b"WM_DELETE_WINDOW\0".as_ptr(), 0);
        x_set_wm_protocols(display, win, &mut wm_delete, 1);
        x_map_window(display, win);

        let mut mode = UiMode::SimpleGrandma;
        let mut prompt = String::new();
        let mut scroll_up_lines = 0usize;
        let mut bgra_buf = vec![0u8; (width as usize) * (height as usize) * 4];
        let mut wiki_stop: Option<Arc<AtomicBool>> = None;
        let mut last_inbox_check = Instant::now();
        let mut running = true;

        let ximg = x_create_image(
            display,
            visual,
            depth as u32,
            Z_PIXMAP,
            0,
            bgra_buf.as_mut_ptr(),
            width,
            height,
            32,
            (width * 4) as i32,
        );

        while running {
            let frame = {
                let mut g = shared.lock().map_err(|_| "guardian lock poisoned")?;
                if last_inbox_check.elapsed() >= Duration::from_millis(1500) {
                    if let Ok(rep) = process_inbox_once(&mut g) {
                        g.wiki_articles_streamed += rep.wiki_records_indexed as u64;
                    }
                    last_inbox_check = Instant::now();
                }
                render_gui_frame_scrolled(
                    &mut g,
                    &theme,
                    mode,
                    width as usize,
                    height as usize,
                    &prompt,
                    scroll_up_lines,
                )
            };

            while x_pending(display) > 0 {
                let mut ev: XEvent = zeroed();
                x_next_event(display, &mut ev);
                match ev.type_ {
                    CLIENT_MESSAGE => {
                        if ev.xclient.data[0] as u64 == wm_delete {
                            running = false;
                        }
                    }
                    KEY_PRESS => {
                        let mut key_buf = [0u8; 16];
                        let mut keysym: u64 = 0;
                        let n = x_lookup_string(
                            &mut ev.xkey,
                            key_buf.as_mut_ptr(),
                            key_buf.len() as i32,
                            &mut keysym,
                            null_mut(),
                        );
                        if n > 0 {
                            for &b in &key_buf[..(n as usize)] {
                                if b == 8 || b == 127 {
                                    prompt.pop();
                                } else if b == b'\r' || b == b'\n' {
                                    let text = prompt.trim().to_string();
                                    if !text.is_empty() {
                                        if let Ok(mut g) = shared.lock() {
                                            let _ = g.answer_query(&text);
                                            let _ = g.save_checkpoint("gui_chat");
                                        }
                                        prompt.clear();
                                    }
                                } else if (32..127).contains(&b) {
                                    prompt.push(b as char);
                                }
                            }
                        }
                    }
                    BUTTON_PRESS => {
                        if ev.xbutton.button == 4 {
                            scroll_up_lines = scroll_up_lines.saturating_add(3);
                        } else if ev.xbutton.button == 5 {
                            scroll_up_lines = scroll_up_lines.saturating_sub(3);
                        } else {
                            let mx = ev.xbutton.x as usize;
                            let my = ev.xbutton.y as usize;
                            for btn in &frame.buttons {
                                if mx >= btn.x
                                    && mx <= btn.x + btn.w
                                    && my >= btn.y
                                    && my <= btn.y + btn.h
                                {
                                    if btn.id == GuiButtonId::SendMessage {
                                        scroll_up_lines = 0;
                                    }
                                    handle_button_click(
                                        btn.id,
                                        &shared,
                                        &home_dir,
                                        &mut theme,
                                        &mut mode,
                                        &mut prompt,
                                        &mut wiki_stop,
                                    );
                                    break;
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }

            for (dst, src) in bgra_buf.chunks_exact_mut(4).zip(frame.rgba.chunks_exact(4)) {
                dst[0] = src[2];
                dst[1] = src[1];
                dst[2] = src[0];
                dst[3] = src[3];
            }

            if !ximg.is_null() {
                x_put_image(display, win, gc, ximg, 0, 0, 0, 0, width, height);
            }
            x_flush(display);
            thread::sleep(Duration::from_millis(40));
        }

        if let Some(stop) = wiki_stop {
            stop.store(true, Ordering::SeqCst);
        }
        x_destroy_window(display, win);
        x_close_display(display);
    }

    let _ = size_of::<XEvent>();
    Ok(())
}

#[cfg(unix)]
fn handle_button_click(
    action: GuiButtonId,
    shared: &Arc<Mutex<BrainGuardian>>,
    home_dir: &PathBuf,
    theme: &mut UiThemeConfig,
    mode: &mut UiMode,
    prompt: &mut String,
    wiki_stop: &mut Option<Arc<AtomicBool>>,
) {
    match action {
        GuiButtonId::SendMessage => {
            let text = prompt.trim().to_string();
            if !text.is_empty() {
                if let Ok(mut g) = shared.lock() {
                    let _ = g.answer_query(&text);
                    let _ = g.save_checkpoint("gui_chat");
                }
                prompt.clear();
            }
        }
        GuiButtonId::GoodJobLove => {
            if let Ok(mut g) = shared.lock() {
                g.apply_steward_feedback(true);
            }
        }
        GuiButtonId::CheckThatAgain => {
            if let Ok(mut g) = shared.lock() {
                g.apply_steward_feedback(false);
            }
        }
        GuiButtonId::SpeakOutLoud => {
            if let Ok(g) = shared.lock() {
                if let Ok(wav) = g.synthesize_voice_to_wav() {
                    let _ = Command::new("pw-play").arg(&wav).spawn();
                }
            }
        }
        GuiButtonId::MakeLittleSong => {
            if let Ok(mut g) = shared.lock() {
                if let Ok(wav) = g.compose_song_to_wav() {
                    let _ = Command::new("pw-play").arg(&wav).spawn();
                }
            }
        }
        GuiButtonId::OpenTeachFolder => {
            let _ = Command::new("xdg-open").arg(home_dir.join("inbox")).spawn();
        }
        GuiButtonId::LearnLocalNotes => {
            if let Some(stop) = wiki_stop.take() {
                stop.store(true, Ordering::SeqCst);
            }
            if let Ok(mut g) = shared.lock() {
                g.wiki_stream_active = false;
                g.chat_log.push(crate::companion::ChatMessage {
                    speaker: "Poplet".to_string(),
                    text: "Casual bulk Local Notes streaming is turned off — I am a baby and grow gently as a person might! Drop chosen notes into my Teach-Me Folder (inbox/) instead.".to_string(),
                });
            }
        }
        GuiButtonId::UpdateAppLook => {
            if apply_outer_gui_update(home_dir, &home_dir.join("updates")).is_ok() {
                if let Ok(t) = load_ui_theme(home_dir) {
                    *theme = t;
                }
            }
        }
        GuiButtonId::UndoAppLook => {
            if undo_outer_gui_update(home_dir).is_ok() {
                if let Ok(t) = load_ui_theme(home_dir) {
                    *theme = t;
                }
            }
        }
        GuiButtonId::ToggleExplorerMode => {
            *mode = match *mode {
                UiMode::SimpleGrandma => UiMode::ExplorerEngineer,
                UiMode::ExplorerEngineer => UiMode::SimpleGrandma,
            };
        }
    }
}
