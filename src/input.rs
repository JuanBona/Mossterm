//! Traduce teclas de winit a los bytes que entiende una shell.
//!
//! Las terminales no reciben "teclas", reciben bytes: Enter es `\r`, la flecha
//! arriba es `ESC [ A`, Ctrl+C es el byte 0x03, etc.

use winit::event::KeyEvent;
use winit::keyboard::{Key, ModifiersState, NamedKey};

pub fn key_to_bytes(event: &KeyEvent, mods: ModifiersState, app_cursor: bool) -> Option<Vec<u8>> {
    let alt = mods.alt_key();
    let ctrl = mods.control_key();

    let mut bytes = match &event.logical_key {
        Key::Named(named) => named_key(*named, app_cursor)?,
        Key::Character(s) if ctrl => ctrl_char(s)?,
        _ => event.text.as_ref()?.as_bytes().to_vec(),
    };

    // Alt+tecla se manda como ESC seguido de la tecla (estilo xterm "meta").
    if alt && !bytes.starts_with(b"\x1b") {
        bytes.insert(0, 0x1b);
    }
    Some(bytes)
}

fn ctrl_char(s: &str) -> Option<Vec<u8>> {
    let c = s.chars().next()?;
    let byte = match c.to_ascii_lowercase() {
        c @ 'a'..='z' => c as u8 & 0x1f,
        '@' | ' ' | '2' => 0x00,
        '[' | '3' => 0x1b,
        '\\' | '4' => 0x1c,
        ']' | '5' => 0x1d,
        '^' | '6' => 0x1e,
        '_' | '-' | '7' => 0x1f,
        '8' | '?' => 0x7f,
        _ => return Some(s.as_bytes().to_vec()),
    };
    Some(vec![byte])
}

fn named_key(key: NamedKey, app_cursor: bool) -> Option<Vec<u8>> {
    // En "modo cursor de aplicación" (vim, less...) las flechas usan ESC O en vez de ESC [.
    let arrow = |c: char| -> Vec<u8> {
        if app_cursor {
            format!("\x1bO{c}").into_bytes()
        } else {
            format!("\x1b[{c}").into_bytes()
        }
    };

    let seq: &[u8] = match key {
        NamedKey::Enter => b"\r",
        NamedKey::Backspace => b"\x7f",
        NamedKey::Tab => b"\t",
        NamedKey::Escape => b"\x1b",
        NamedKey::Space => b" ",
        NamedKey::ArrowUp => return Some(arrow('A')),
        NamedKey::ArrowDown => return Some(arrow('B')),
        NamedKey::ArrowRight => return Some(arrow('C')),
        NamedKey::ArrowLeft => return Some(arrow('D')),
        NamedKey::Home => return Some(arrow('H')),
        NamedKey::End => return Some(arrow('F')),
        NamedKey::Insert => b"\x1b[2~",
        NamedKey::Delete => b"\x1b[3~",
        NamedKey::PageUp => b"\x1b[5~",
        NamedKey::PageDown => b"\x1b[6~",
        NamedKey::F1 => b"\x1bOP",
        NamedKey::F2 => b"\x1bOQ",
        NamedKey::F3 => b"\x1bOR",
        NamedKey::F4 => b"\x1bOS",
        NamedKey::F5 => b"\x1b[15~",
        NamedKey::F6 => b"\x1b[17~",
        NamedKey::F7 => b"\x1b[18~",
        NamedKey::F8 => b"\x1b[19~",
        NamedKey::F9 => b"\x1b[20~",
        NamedKey::F10 => b"\x1b[21~",
        NamedKey::F11 => b"\x1b[23~",
        NamedKey::F12 => b"\x1b[24~",
        _ => return None,
    };
    Some(seq.to_vec())
}
