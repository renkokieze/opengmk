//! Browser (emscripten) backend: the page's JS (gm8web library) owns the canvas and
//! queues input events, which are pulled here once per frame.
#![allow(dead_code)]

use crate::{
    error::Error,
    event::Event,
    input::{Key, MouseButton},
    window::{self, Cursor},
};

unsafe extern "C" {
    fn gm8_win_init(width: i32, height: i32);
    fn gm8_win_set_size(width: i32, height: i32);
    fn gm8_win_set_title(ptr: *const u8, len: usize);
    fn gm8_win_set_cursor(cursor: i32);
    fn gm8_win_set_visible(visible: i32);
    fn gm8_poll_events(buf: *mut i32, cap: i32) -> i32;
}

pub(crate) struct Connection;

impl Connection {
    pub(crate) fn new() -> Result<Self, Error> {
        Ok(Self)
    }
}

pub(crate) struct Window {
    events: Vec<Event>,
    buf: Vec<i32>,
}

// Event records from JS: [kind, a, b]
const EV_KEY_DOWN: i32 = 1;
const EV_KEY_UP: i32 = 2;
const EV_MOUSE_MOVE: i32 = 3;
const EV_MOUSE_DOWN: i32 = 4;
const EV_MOUSE_UP: i32 = 5;
const EV_SCROLL: i32 = 6;
const EV_FOCUS: i32 = 7;
const EV_CLOSE: i32 = 8;
const EV_RESIZE: i32 = 9;

impl Window {
    pub(crate) fn new(builder: window::Builder) -> Result<Self, Error> {
        unsafe {
            gm8_win_init(builder.size.0.into(), builder.size.1.into());
            gm8_win_set_title(builder.title.as_ptr(), builder.title.len());
        }
        Ok(Self { events: Vec::new(), buf: vec![0; 3 * 256] })
    }

    pub(crate) fn events(&self) -> &[Event] {
        &self.events
    }

    pub(crate) fn poll_events(&mut self) {
        self.events.clear();
        loop {
            let n = unsafe { gm8_poll_events(self.buf.as_mut_ptr(), (self.buf.len() / 3) as i32) } as usize;
            for rec in self.buf[..n * 3].chunks_exact(3) {
                let (a, b) = (rec[1], rec[2]);
                let event = match rec[0] {
                    EV_KEY_DOWN => translate_vk(a as usize).map(Event::KeyboardDown),
                    EV_KEY_UP => translate_vk(a as usize).map(Event::KeyboardUp),
                    EV_MOUSE_MOVE => Some(Event::MouseMove((a.clamp(0, 65535) as u16, b.clamp(0, 65535) as u16))),
                    EV_MOUSE_DOWN | EV_MOUSE_UP => {
                        let button = match a {
                            0 => Some(MouseButton::Left),
                            1 => Some(MouseButton::Middle),
                            2 => Some(MouseButton::Right),
                            _ => None,
                        };
                        button.map(|b| if rec[0] == EV_MOUSE_DOWN { Event::MouseDown(b) } else { Event::MouseUp(b) })
                    },
                    EV_SCROLL => Some(if a < 0 { Event::ScrollUp } else { Event::ScrollDown }),
                    EV_FOCUS => Some(Event::Focus(a != 0)),
                    EV_CLOSE => Some(Event::CloseRequest),
                    EV_RESIZE => Some(Event::Resize((a.clamp(0, 65535) as u16, b.clamp(0, 65535) as u16))),
                    _ => None,
                };
                if let Some(event) = event {
                    self.events.push(event);
                }
            }
            if n * 3 < self.buf.len() {
                break
            }
        }
    }

    pub(crate) fn set_cursor(&self, cursor: Cursor) {
        unsafe { gm8_win_set_cursor(cursor as u32 as i32) }
    }

    pub(crate) fn set_maximised(&self, _maximised: bool) {}

    pub(crate) fn set_position(&self, _position: (i16, i16)) {}

    pub(crate) fn set_borderless(&self, _borderless: bool) {}

    pub(crate) fn set_resizable(&self, _resizable: bool) {}

    pub(crate) fn set_size(&self, (width, height): (u16, u16)) {
        unsafe { gm8_win_set_size(width.into(), height.into()) }
    }

    pub(crate) fn set_title(&self, title: &str) {
        unsafe { gm8_win_set_title(title.as_ptr(), title.len()) }
    }

    pub(crate) fn set_visible(&self, visible: bool) {
        unsafe { gm8_win_set_visible(visible.into()) }
    }
}

// Windows virtual key codes (the page sends these, from KeyboardEvent.code)
const VK_LBUTTON: u8 = 0x01;
const VK_RBUTTON: u8 = 0x02;
const VK_CANCEL: u8 = 0x03;
const VK_MBUTTON: u8 = 0x04;
const VK_XBUTTON1: u8 = 0x05;
const VK_XBUTTON2: u8 = 0x06;
const VK_BACK: u8 = 0x08;
const VK_TAB: u8 = 0x09;
const VK_CLEAR: u8 = 0x0C;
const VK_RETURN: u8 = 0x0D;
const VK_SHIFT: u8 = 0x10;
const VK_CONTROL: u8 = 0x11;
const VK_MENU: u8 = 0x12;
const VK_PAUSE: u8 = 0x13;
const VK_CAPITAL: u8 = 0x14;
const VK_KANA: u8 = 0x15;
const VK_IME_ON: u8 = 0x16;
const VK_JUNJA: u8 = 0x17;
const VK_FINAL: u8 = 0x18;
const VK_HANJA: u8 = 0x19;
const VK_KANJI: u8 = 0x19;
const VK_IME_OFF: u8 = 0x1A;
const VK_ESCAPE: u8 = 0x1B;
const VK_CONVERT: u8 = 0x1C;
const VK_NONCONVERT: u8 = 0x1D;
const VK_ACCEPT: u8 = 0x1E;
const VK_MODECHANGE: u8 = 0x1F;
const VK_SPACE: u8 = 0x20;
const VK_PRIOR: u8 = 0x21;
const VK_NEXT: u8 = 0x22;
const VK_END: u8 = 0x23;
const VK_HOME: u8 = 0x24;
const VK_LEFT: u8 = 0x25;
const VK_UP: u8 = 0x26;
const VK_RIGHT: u8 = 0x27;
const VK_DOWN: u8 = 0x28;
const VK_SELECT: u8 = 0x29;
const VK_PRINT: u8 = 0x2A;
const VK_EXECUTE: u8 = 0x2B;
const VK_SNAPSHOT: u8 = 0x2C;
const VK_INSERT: u8 = 0x2D;
const VK_DELETE: u8 = 0x2E;
const VK_HELP: u8 = 0x2F;
const VK_LWIN: u8 = 0x5B;
const VK_RWIN: u8 = 0x5C;
const VK_APPS: u8 = 0x5D;
const VK_SLEEP: u8 = 0x5F;
const VK_NUMPAD0: u8 = 0x60;
const VK_NUMPAD1: u8 = 0x61;
const VK_NUMPAD2: u8 = 0x62;
const VK_NUMPAD3: u8 = 0x63;
const VK_NUMPAD4: u8 = 0x64;
const VK_NUMPAD5: u8 = 0x65;
const VK_NUMPAD6: u8 = 0x66;
const VK_NUMPAD7: u8 = 0x67;
const VK_NUMPAD8: u8 = 0x68;
const VK_NUMPAD9: u8 = 0x69;
const VK_MULTIPLY: u8 = 0x6A;
const VK_ADD: u8 = 0x6B;
const VK_SEPARATOR: u8 = 0x6C;
const VK_SUBTRACT: u8 = 0x6D;
const VK_DECIMAL: u8 = 0x6E;
const VK_DIVIDE: u8 = 0x6F;
const VK_F1: u8 = 0x70;
const VK_F2: u8 = 0x71;
const VK_F3: u8 = 0x72;
const VK_F4: u8 = 0x73;
const VK_F5: u8 = 0x74;
const VK_F6: u8 = 0x75;
const VK_F7: u8 = 0x76;
const VK_F8: u8 = 0x77;
const VK_F9: u8 = 0x78;
const VK_F10: u8 = 0x79;
const VK_F11: u8 = 0x7A;
const VK_F12: u8 = 0x7B;
const VK_F13: u8 = 0x7C;
const VK_F14: u8 = 0x7D;
const VK_F15: u8 = 0x7E;
const VK_F16: u8 = 0x7F;
const VK_F17: u8 = 0x80;
const VK_F18: u8 = 0x81;
const VK_F19: u8 = 0x82;
const VK_F20: u8 = 0x83;
const VK_F21: u8 = 0x84;
const VK_F22: u8 = 0x85;
const VK_F23: u8 = 0x86;
const VK_F24: u8 = 0x87;
const VK_NAVIGATION_VIEW: u8 = 0x88;
const VK_NAVIGATION_MENU: u8 = 0x89;
const VK_NAVIGATION_UP: u8 = 0x8A;
const VK_NAVIGATION_DOWN: u8 = 0x8B;
const VK_NAVIGATION_LEFT: u8 = 0x8C;
const VK_NAVIGATION_RIGHT: u8 = 0x8D;
const VK_NAVIGATION_ACCEPT: u8 = 0x8E;
const VK_NAVIGATION_CANCEL: u8 = 0x8F;
const VK_NUMLOCK: u8 = 0x90;
const VK_SCROLL: u8 = 0x91;
const VK_OEM_NEC_EQUAL: u8 = 0x92;
const VK_OEM_FJ_JISHO: u8 = 0x92;
const VK_OEM_FJ_MASSHOU: u8 = 0x93;
const VK_OEM_FJ_TOUROKU: u8 = 0x94;
const VK_OEM_FJ_LOYA: u8 = 0x95;
const VK_OEM_FJ_ROYA: u8 = 0x96;
const VK_LSHIFT: u8 = 0xA0;
const VK_RSHIFT: u8 = 0xA1;
const VK_LCONTROL: u8 = 0xA2;
const VK_RCONTROL: u8 = 0xA3;
const VK_LMENU: u8 = 0xA4;
const VK_RMENU: u8 = 0xA5;
const VK_BROWSER_BACK: u8 = 0xA6;
const VK_BROWSER_FORWARD: u8 = 0xA7;
const VK_BROWSER_REFRESH: u8 = 0xA8;
const VK_BROWSER_STOP: u8 = 0xA9;
const VK_BROWSER_SEARCH: u8 = 0xAA;
const VK_BROWSER_FAVORITES: u8 = 0xAB;
const VK_BROWSER_HOME: u8 = 0xAC;
const VK_VOLUME_MUTE: u8 = 0xAD;
const VK_VOLUME_DOWN: u8 = 0xAE;
const VK_VOLUME_UP: u8 = 0xAF;
const VK_MEDIA_NEXT_TRACK: u8 = 0xB0;
const VK_MEDIA_PREV_TRACK: u8 = 0xB1;
const VK_MEDIA_STOP: u8 = 0xB2;
const VK_MEDIA_PLAY_PAUSE: u8 = 0xB3;
const VK_LAUNCH_MAIL: u8 = 0xB4;
const VK_LAUNCH_MEDIA_SELECT: u8 = 0xB5;
const VK_LAUNCH_APP1: u8 = 0xB6;
const VK_LAUNCH_APP2: u8 = 0xB7;
const VK_OEM_1: u8 = 0xBA;
const VK_OEM_PLUS: u8 = 0xBB;
const VK_OEM_COMMA: u8 = 0xBC;
const VK_OEM_MINUS: u8 = 0xBD;
const VK_OEM_PERIOD: u8 = 0xBE;
const VK_OEM_2: u8 = 0xBF;
const VK_OEM_3: u8 = 0xC0;
const VK_OEM_4: u8 = 0xDB;
const VK_OEM_5: u8 = 0xDC;
const VK_OEM_6: u8 = 0xDD;
const VK_OEM_7: u8 = 0xDE;
const VK_OEM_8: u8 = 0xDF;
const VK_OEM_AX: u8 = 0xE1;
const VK_OEM_102: u8 = 0xE2;
const VK_ICO_HELP: u8 = 0xE3;
const VK_ICO_00: u8 = 0xE4;
const VK_PROCESSKEY: u8 = 0xE5;
const VK_ICO_CLEAR: u8 = 0xE6;
const VK_PACKET: u8 = 0xE7;
const VK_OEM_RESET: u8 = 0xE9;
const VK_OEM_JUMP: u8 = 0xEA;
const VK_OEM_PA1: u8 = 0xEB;
const VK_OEM_PA2: u8 = 0xEC;
const VK_OEM_PA3: u8 = 0xED;
const VK_OEM_WSCTRL: u8 = 0xEE;
const VK_OEM_CUSEL: u8 = 0xEF;
const VK_OEM_ATTN: u8 = 0xF0;
const VK_OEM_FINISH: u8 = 0xF1;
const VK_OEM_COPY: u8 = 0xF2;
const VK_OEM_AUTO: u8 = 0xF3;
const VK_OEM_ENLW: u8 = 0xF4;
const VK_OEM_BACKTAB: u8 = 0xF5;
const VK_ATTN: u8 = 0xF6;
const VK_CRSEL: u8 = 0xF7;
const VK_EXSEL: u8 = 0xF8;
const VK_EREOF: u8 = 0xF9;
const VK_PLAY: u8 = 0xFA;
const VK_ZOOM: u8 = 0xFB;
const VK_NONAME: u8 = 0xFC;
const VK_PA1: u8 = 0xFD;
const VK_OEM_CLEAR: u8 = 0xFE;

pub(crate) fn translate_vk(wparam: usize) -> Option<Key> {
    match (wparam & 0xFF) as u8 {
        // Undocumented.
        0x00 => None,

        // These are not keys.
        VK_LBUTTON | VK_RBUTTON | VK_CANCEL | VK_MBUTTON | VK_XBUTTON1 | VK_XBUTTON2 => None,

        // Undefined.
        0x07 => None,

        VK_BACK => Some(Key::Backspace),
        VK_TAB => Some(Key::Tab),

        // Reserved.
        0x0A..=0x0B => None,

        VK_CLEAR => Some(Key::Clear),
        VK_RETURN => Some(Key::Return),

        // Undefined.
        0x0E..=0x0F => None,

        VK_SHIFT => Some(Key::LeftShift),
        VK_CONTROL => Some(Key::LeftControl),
        VK_MENU => Some(Key::LeftAlt),
        VK_PAUSE => Some(Key::Pause),
        VK_CAPITAL => Some(Key::CapsLock),
        VK_KANA => Some(Key::ImeKanaOrHangul),
        VK_IME_ON => Some(Key::ImeOn),
        VK_JUNJA => Some(Key::ImeJunja),
        VK_FINAL => Some(Key::ImeFinal),
        VK_KANJI => Some(Key::ImeHanjaOrKanji),
        VK_IME_OFF => Some(Key::ImeOff),
        VK_ESCAPE => Some(Key::Escape),
        VK_CONVERT => Some(Key::ImeConvert),
        VK_NONCONVERT => Some(Key::ImeNonConvert),
        VK_ACCEPT => Some(Key::ImeAccept),
        VK_MODECHANGE => Some(Key::ImeModeChangeRequest),
        VK_SPACE => Some(Key::Space),
        VK_PRIOR => Some(Key::PageUp),
        VK_NEXT => Some(Key::PageDown),
        VK_END => Some(Key::End),
        VK_HOME => Some(Key::Home),
        VK_LEFT => Some(Key::LeftArrow),
        VK_UP => Some(Key::UpArrow),
        VK_RIGHT => Some(Key::RightArrow),
        VK_DOWN => Some(Key::DownArrow),
        VK_SELECT => Some(Key::Select),
        VK_PRINT => Some(Key::Print),
        VK_EXECUTE => Some(Key::Execute),
        VK_SNAPSHOT => Some(Key::PrintScreen), // this one's going in my cringe compilation
        VK_INSERT => Some(Key::Insert),
        VK_DELETE => Some(Key::Delete),
        VK_HELP => Some(Key::Help),

        0x30 => Some(Key::Alpha0),
        0x31 => Some(Key::Alpha1),
        0x32 => Some(Key::Alpha2),
        0x33 => Some(Key::Alpha3),
        0x34 => Some(Key::Alpha4),
        0x35 => Some(Key::Alpha5),
        0x36 => Some(Key::Alpha6),
        0x37 => Some(Key::Alpha7),
        0x38 => Some(Key::Alpha8),
        0x39 => Some(Key::Alpha9),

        // Undefined.
        0x3A..=0x40 => None,

        0x41 => Some(Key::A),
        0x42 => Some(Key::B),
        0x43 => Some(Key::C),
        0x44 => Some(Key::D),
        0x45 => Some(Key::E),
        0x46 => Some(Key::F),
        0x47 => Some(Key::G),
        0x48 => Some(Key::H),
        0x49 => Some(Key::I),
        0x4A => Some(Key::J),
        0x4B => Some(Key::K),
        0x4C => Some(Key::L),
        0x4D => Some(Key::M),
        0x4E => Some(Key::N),
        0x4F => Some(Key::O),
        0x50 => Some(Key::P),
        0x51 => Some(Key::Q),
        0x52 => Some(Key::R),
        0x53 => Some(Key::S),
        0x54 => Some(Key::T),
        0x55 => Some(Key::U),
        0x56 => Some(Key::V),
        0x57 => Some(Key::W),
        0x58 => Some(Key::X),
        0x59 => Some(Key::Y),
        0x5A => Some(Key::Z),

        VK_LWIN => Some(Key::LeftSuper),
        VK_RWIN => Some(Key::RightSuper),
        VK_APPS => Some(Key::Applications),

        // Reserved.
        0x5E => None,

        VK_SLEEP => Some(Key::Sleep),

        VK_NUMPAD0 => Some(Key::Keypad0),
        VK_NUMPAD1 => Some(Key::Keypad1),
        VK_NUMPAD2 => Some(Key::Keypad2),
        VK_NUMPAD3 => Some(Key::Keypad3),
        VK_NUMPAD4 => Some(Key::Keypad4),
        VK_NUMPAD5 => Some(Key::Keypad5),
        VK_NUMPAD6 => Some(Key::Keypad6),
        VK_NUMPAD7 => Some(Key::Keypad7),
        VK_NUMPAD8 => Some(Key::Keypad8),
        VK_NUMPAD9 => Some(Key::Keypad9),

        VK_MULTIPLY => Some(Key::KeypadMultiply),
        VK_ADD => Some(Key::KeypadAdd),
        VK_SEPARATOR => Some(Key::KeypadSeparator), // TODO: document this nightmare
        VK_SUBTRACT => Some(Key::KeypadSubtract),
        VK_DECIMAL => Some(Key::KeypadDecimal),
        VK_DIVIDE => Some(Key::KeypadDivide),

        VK_F1 => Some(Key::F1),
        VK_F2 => Some(Key::F2),
        VK_F3 => Some(Key::F3),
        VK_F4 => Some(Key::F4),
        VK_F5 => Some(Key::F5),
        VK_F6 => Some(Key::F6),
        VK_F7 => Some(Key::F7),
        VK_F8 => Some(Key::F8),
        VK_F9 => Some(Key::F9),
        VK_F10 => Some(Key::F10),
        VK_F11 => Some(Key::F11),
        VK_F12 => Some(Key::F12),
        VK_F13 => Some(Key::F13),
        VK_F14 => Some(Key::F14),
        VK_F15 => Some(Key::F15),
        VK_F16 => Some(Key::F16),
        VK_F17 => Some(Key::F17),
        VK_F18 => Some(Key::F18),
        VK_F19 => Some(Key::F19),
        VK_F20 => Some(Key::F20),
        VK_F21 => Some(Key::F21),
        VK_F22 => Some(Key::F22),
        VK_F23 => Some(Key::F23),
        VK_F24 => Some(Key::F24),

        // Unassigned.
        0x88..=0x8F => None,

        VK_NUMLOCK => Some(Key::NumLock),
        VK_SCROLL => Some(Key::ScrollLock),

        // OEM Specific. TODO, perhaps.
        0x92..=0x96 => None,

        // Unassigned.
        0x97..=0x9F => None,

        // These values are only recognized by GetAsyncKeyState and related,
        // but I'll add them for completion regardless.
        VK_LSHIFT => Some(Key::LeftShift),
        VK_RSHIFT => Some(Key::RightShift),
        VK_LCONTROL => Some(Key::LeftControl),
        VK_RCONTROL => Some(Key::RightControl),
        VK_LMENU => Some(Key::LeftAlt),
        VK_RMENU => Some(Key::RightAlt),

        VK_BROWSER_BACK => Some(Key::BrowserBack),
        VK_BROWSER_FORWARD => Some(Key::BrowserForward),
        VK_BROWSER_REFRESH => Some(Key::BrowserRefresh),
        VK_BROWSER_STOP => Some(Key::BrowserStop),
        VK_BROWSER_SEARCH => Some(Key::BrowserSearch),
        VK_BROWSER_FAVORITES => Some(Key::BrowserFavourites),
        VK_BROWSER_HOME => Some(Key::BrowserHome),
        VK_VOLUME_MUTE => Some(Key::MediaVolumeMute),
        VK_VOLUME_DOWN => Some(Key::MediaVolumeDown),
        VK_VOLUME_UP => Some(Key::MediaVolumeUp),
        VK_MEDIA_NEXT_TRACK => Some(Key::MediaNextTrack),
        VK_MEDIA_PREV_TRACK => Some(Key::MediaPreviousTrack),
        VK_MEDIA_STOP => Some(Key::MediaStop),
        VK_MEDIA_PLAY_PAUSE => Some(Key::MediaPlayPause),
        VK_LAUNCH_MAIL => Some(Key::LaunchMail),
        VK_LAUNCH_MEDIA_SELECT => Some(Key::LaunchMediaSelect),
        VK_LAUNCH_APP1 => Some(Key::LaunchApplication1),
        VK_LAUNCH_APP2 => Some(Key::LaunchApplication2),

        // Reserved.
        0xB8..=0xB9 => None,

        // Reserved (VK_GAMEPAD_xxx).
        0xC1..=0xDA => None,

        // Reserved.
        0xE0 => None,

        // TODO: "OEM Specific"
        0xE1 => None,

        VK_OEM_102 => Some(Key::Oem102),

        // TODO: "OEM Specific"
        0xE3..=0xE4 => None,

        VK_PROCESSKEY => Some(Key::ImeProcess),

        // TODO: "OEM Specific"
        0xE6 => None,

        VK_PACKET => None, // TODO

        // Unassigned.
        0xE8 => None,

        // TODO: "OEM Specific"
        0xE9..=0xF5 => None,

        VK_ATTN => Some(Key::Attn),
        VK_CRSEL => Some(Key::CrSel),
        VK_EXSEL => Some(Key::ExSel),
        VK_EREOF => Some(Key::EraseEof),
        VK_PLAY => Some(Key::Play),
        VK_ZOOM => Some(Key::Zoom),

        // Reserved.
        VK_NONAME => None,

        VK_PA1 => Some(Key::Pa1),
        VK_OEM_CLEAR => Some(Key::OemClear),

        // Undocumented.
        0xFF => None,

        // The keys not listed above are OEM. We handle these by mapping to an ASCII char, then mapping that to `Key`.
        k => {
            // US layout (what MapVirtualKeyW(k, MAPVK_VK_TO_CHAR) gives there)
            match match k { 0xBA => 59, 0xBB => 61, 0xBC => 44, 0xBD => 45, 0xBE => 46, 0xBF => 47, 0xC0 => 96, 0xDB => 91, 0xDC => 92, 0xDD => 93, 0xDE => 39, _ => 0 } {
                34 => Some(Key::Quote),
                35 => Some(Key::Hash),
                39 => Some(Key::Apostrophe),
                43 => Some(Key::Plus),
                44 => Some(Key::Comma),
                45 => Some(Key::Minus),
                46 => Some(Key::Period),
                47 => Some(Key::Slash),
                58 => Some(Key::Colon),
                59 => Some(Key::Semicolon),
                60 => Some(Key::LessThan),
                61 => Some(Key::Equals),
                62 => Some(Key::GreaterThan),
                63 => Some(Key::QuestionMark),
                91 => Some(Key::BracketLeft),
                92 => Some(Key::Backslash),
                93 => Some(Key::BracketRight),
                95 => Some(Key::Underscore),
                96 => Some(Key::Grave),
                123 => Some(Key::BraceLeft),
                124 => Some(Key::Pipe),
                125 => Some(Key::BraceRight),
                _ => None,
            }
        },
    }
}
