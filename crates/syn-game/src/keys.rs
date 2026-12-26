//! The keyboard's bytes for the window's keys.

use winit::keyboard::KeyCode;

/// The byte for one of the keys that came to the keyboard later, which it
/// sends after an 0xE0 the original takes for a key of its own: the byte of
/// the same key on the number pad, or of its twin on the left.
fn later(code: KeyCode) -> Option<u8> {
    Some(match code {
        KeyCode::NumpadEnter => 0x1C,
        KeyCode::ControlRight => 0x1D,
        KeyCode::NumpadDivide => 0x35,
        KeyCode::AltRight => 0x38,
        KeyCode::Home => 0x47,
        KeyCode::PageUp => 0x49,
        KeyCode::End => 0x4F,
        KeyCode::PageDown => 0x51,
        KeyCode::Insert => 0x52,
        KeyCode::Delete => 0x53,
        KeyCode::ArrowUp => 0x48,
        KeyCode::ArrowLeft => 0x4B,
        KeyCode::ArrowRight => 0x4D,
        KeyCode::ArrowDown => 0x50,
        _ => return None,
    })
}

/// The letter the machine's own keyboard routine has for a key that went
/// down, given what the window says was typed with it: 0 for a key that
/// types nothing, `None` for one that only holds. (Letters outside ASCII
/// have no sprites, and are none here.)
pub fn letter(code: KeyCode, typed: Option<&str>) -> Option<u8> {
    use KeyCode::*;
    if matches!(
        code,
        ShiftLeft | ShiftRight | ControlLeft | ControlRight | AltLeft | AltRight | CapsLock
    ) {
        return None;
    }
    let first = typed.and_then(|t| t.bytes().next());
    Some(first.filter(|c| (0x20..0x7F).contains(c)).unwrap_or(0))
}

/// The keyboard's byte for a key going down (scan code set 1); with 0x80
/// added it is the byte for the key coming up.
pub fn scan(code: KeyCode) -> Option<u8> {
    early(code).or_else(|| later(code))
}

/// The same for the keys the keyboard has always had.
fn early(code: KeyCode) -> Option<u8> {
    use KeyCode::*;
    Some(match code {
        Escape => 0x01,
        Digit1 => 0x02,
        Digit2 => 0x03,
        Digit3 => 0x04,
        Digit4 => 0x05,
        Digit5 => 0x06,
        Digit6 => 0x07,
        Digit7 => 0x08,
        Digit8 => 0x09,
        Digit9 => 0x0A,
        Digit0 => 0x0B,
        Minus => 0x0C,
        Equal => 0x0D,
        Backspace => 0x0E,
        Tab => 0x0F,
        KeyQ => 0x10,
        KeyW => 0x11,
        KeyE => 0x12,
        KeyR => 0x13,
        KeyT => 0x14,
        KeyY => 0x15,
        KeyU => 0x16,
        KeyI => 0x17,
        KeyO => 0x18,
        KeyP => 0x19,
        BracketLeft => 0x1A,
        BracketRight => 0x1B,
        Enter => 0x1C,
        ControlLeft => 0x1D,
        KeyA => 0x1E,
        KeyS => 0x1F,
        KeyD => 0x20,
        KeyF => 0x21,
        KeyG => 0x22,
        KeyH => 0x23,
        KeyJ => 0x24,
        KeyK => 0x25,
        KeyL => 0x26,
        Semicolon => 0x27,
        Quote => 0x28,
        Backquote => 0x29,
        ShiftLeft => 0x2A,
        Backslash => 0x2B,
        KeyZ => 0x2C,
        KeyX => 0x2D,
        KeyC => 0x2E,
        KeyV => 0x2F,
        KeyB => 0x30,
        KeyN => 0x31,
        KeyM => 0x32,
        Comma => 0x33,
        Period => 0x34,
        Slash => 0x35,
        ShiftRight => 0x36,
        NumpadMultiply => 0x37,
        AltLeft => 0x38,
        Space => 0x39,
        CapsLock => 0x3A,
        F1 => 0x3B,
        F2 => 0x3C,
        F3 => 0x3D,
        F4 => 0x3E,
        F5 => 0x3F,
        F6 => 0x40,
        F7 => 0x41,
        F8 => 0x42,
        F9 => 0x43,
        F10 => 0x44,
        Numpad7 => 0x47,
        Numpad8 => 0x48,
        Numpad9 => 0x49,
        NumpadSubtract => 0x4A,
        Numpad4 => 0x4B,
        Numpad5 => 0x4C,
        Numpad6 => 0x4D,
        NumpadAdd => 0x4E,
        Numpad1 => 0x4F,
        Numpad2 => 0x50,
        Numpad3 => 0x51,
        Numpad0 => 0x52,
        NumpadDecimal => 0x53,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_keys_the_main_menu_reads_have_their_bytes() {
        assert_eq!(scan(KeyCode::F1), Some(0x3B));
        assert_eq!(scan(KeyCode::F5), Some(0x3F));
        assert_eq!(scan(KeyCode::F10), Some(0x44));
        assert_eq!(scan(KeyCode::Space), Some(0x39));
        assert_eq!(scan(KeyCode::ArrowUp), Some(0x48));
        assert_eq!(scan(KeyCode::Fn), None);
    }

    #[test]
    fn what_is_typed_is_a_letter_or_none() {
        assert_eq!(letter(KeyCode::KeyA, Some("a")), Some(b'a'));
        assert_eq!(letter(KeyCode::ArrowLeft, None), Some(0));
        assert_eq!(letter(KeyCode::Backspace, Some("\u{8}")), Some(0));
        assert_eq!(letter(KeyCode::Digit2, Some("é")), Some(0));
        assert_eq!(letter(KeyCode::ShiftLeft, None), None);
    }
}
