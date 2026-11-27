//! Browser (wasm32-unknown-emscripten) glue. The JS side is web/gm8web.lib.js, linked with --js-library.
//! Calls marked async there suspend the whole wasm stack (JSPI) and resume when their promise settles,
//! so blocking code (the frame limiter, lazily fetched game files) works without restructuring.

use std::time::{Duration, Instant};

unsafe extern "C" {
    fn emscripten_sleep(ms: u32);
    fn gm8_resolve_path(path: *const u8, len: usize, out: *mut u8, out_cap: usize) -> i32;
    fn gm8_display_mouse(xy: *mut i32);
    fn gm8_display_mouse_set(x: i32, y: i32);
    fn gm8_window_mouse_set(x: i32, y: i32);
    fn gm8_message(kind: i32, text: *const u8, len: usize) -> i32;
    fn gm8_message_answer(out: *mut u8, out_cap: usize) -> i32;
}

/// Sleeps by giving control back to the browser (it draws the canvas and runs events meanwhile).
pub fn sleep(dur: Duration) {
    let begin = Instant::now();
    let ms = dur.as_millis() as u32;
    unsafe { emscripten_sleep(ms.saturating_sub(1)) };
    while Instant::now() < begin + dur {}
}

/// Lets the browser run for a moment (draw, events, audio) without waiting.
pub fn yield_now() {
    unsafe { emscripten_sleep(0) };
}

/// Turns a game path (backslashes, any letter case) into the path of the file in the in-memory file system,
/// fetching it from the game's file server first if it's one of the game's files and not here yet.
pub fn resolve_path(path: &str) -> String {
    let mut out = vec![0u8; path.len() * 2 + 256];
    loop {
        let n = unsafe { gm8_resolve_path(path.as_ptr(), path.len(), out.as_mut_ptr(), out.len()) };
        if n < 0 {
            return path.replace('\\', "/")
        }
        let n = n as usize;
        if n <= out.len() {
            out.truncate(n);
            return String::from_utf8(out).unwrap_or_else(|_| path.replace('\\', "/"))
        }
        out.resize(n, 0);
    }
}

/// Mouse position on the "display" (GM8's display_mouse_*): with the pointer locked it's the centre
/// plus the movement since the last display_mouse_set, so mouse-look games work.
pub fn display_mouse() -> (i32, i32) {
    let mut xy = [0i32; 2];
    unsafe { gm8_display_mouse(xy.as_mut_ptr()) };
    (xy[0], xy[1])
}

pub fn display_mouse_set(x: i32, y: i32) {
    unsafe { gm8_display_mouse_set(x, y) }
}

pub fn window_mouse_set(x: i32, y: i32) {
    unsafe { gm8_window_mouse_set(x, y) }
}

/// show_message and friends: logged, and passed to the page (gm8.onmessage); returns the page's answer
/// (for questions: 1 yes / 0 no, default 1).
pub fn message(kind: i32, text: &str) -> i32 {
    unsafe { gm8_message(kind, text.as_ptr(), text.len()) }
}

/// get_string/get_integer: the page is given the prompt and the default (joined by a NUL) and answers
/// with a string; None if it cancelled (GM8 then returns the default).
pub fn ask_string(prompt: &str, default: &str) -> Option<String> {
    let text = format!("{}\0{}", prompt, default);
    if unsafe { gm8_message(2, text.as_ptr(), text.len()) } == 0 {
        return None
    }
    let mut out = vec![0u8; 1024];
    loop {
        let n = unsafe { gm8_message_answer(out.as_mut_ptr(), out.len()) };
        if n < 0 {
            return None
        }
        let n = n as usize;
        if n <= out.len() {
            out.truncate(n);
            return Some(String::from_utf8_lossy(&out).into_owned())
        }
        out.resize(n, 0);
    }
}
