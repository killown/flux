//! What the terminal sends to the program for the mouse and the navigation keys.

use super::state::TerminalState;
use gtk::gdk::{Key, ModifierType};

/// Which mouse events the program asked for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum MouseMode {
    #[default]
    Off,
    /// Press and release (1000).
    Clicks,
    /// Also moves with a button held (1002).
    Drags,
    /// Also moves without a button (1003).
    Moves,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseEvent {
    Press,
    Release,
    Move,
}

/// Button codes of the mouse protocol.
pub const NO_BUTTON: u8 = 3;
pub const WHEEL_UP: u8 = 64;
pub const WHEEL_DOWN: u8 = 65;

impl TerminalState {
    /// True when the mouse belongs to the program. Shift keeps it for selecting text.
    pub fn mouse_is_reported(&self, mods: ModifierType) -> bool {
        self.mouse_mode != MouseMode::Off && !mods.contains(ModifierType::SHIFT_MASK)
    }

    /// Encodes a mouse event at a zero-based cell.
    pub fn encode_mouse(
        &self,
        button: u8,
        event: MouseEvent,
        (col, row): (usize, usize),
        mods: ModifierType,
    ) -> Vec<u8> {
        let mut code = button;
        for (modifier, bit) in [
            (ModifierType::SHIFT_MASK, 4),
            (ModifierType::ALT_MASK, 8),
            (ModifierType::CONTROL_MASK, 16),
        ] {
            if mods.contains(modifier) {
                code += bit;
            }
        }
        if event == MouseEvent::Move {
            code += 32;
        }
        if self.sgr_mouse {
            let end = if event == MouseEvent::Release {
                'm'
            } else {
                'M'
            };
            return format!("\x1b[<{code};{};{}{end}", col + 1, row + 1).into_bytes();
        }
        // The old form has one byte per value and does not say which button was released.
        if event == MouseEvent::Release {
            code = code - button + NO_BUTTON;
        }
        let byte = |v: usize| (v + 33).min(255) as u8;
        vec![0x1b, b'[', b'M', code + 32, byte(col), byte(row)]
    }
}

/// The sequence of an arrow, Home, End, Insert, Delete or page key.
pub fn navigation_key(key: Key, mods: ModifierType, application: bool) -> Option<Vec<u8>> {
    let modifier = 1
        + u8::from(mods.contains(ModifierType::SHIFT_MASK))
        + 2 * u8::from(mods.contains(ModifierType::ALT_MASK))
        + 4 * u8::from(mods.contains(ModifierType::CONTROL_MASK));

    let letter = match key {
        Key::Up | Key::KP_Up => 'A',
        Key::Down | Key::KP_Down => 'B',
        Key::Right | Key::KP_Right => 'C',
        Key::Left | Key::KP_Left => 'D',
        Key::Home | Key::KP_Home => 'H',
        Key::End | Key::KP_End => 'F',
        _ => {
            let number = match key {
                Key::Insert | Key::KP_Insert => 2,
                Key::Delete | Key::KP_Delete => 3,
                Key::Page_Up | Key::KP_Page_Up => 5,
                Key::Page_Down | Key::KP_Page_Down => 6,
                _ => return None,
            };
            let sequence = if modifier > 1 {
                format!("\x1b[{number};{modifier}~")
            } else {
                format!("\x1b[{number}~")
            };
            return Some(sequence.into_bytes());
        }
    };
    let sequence = if modifier > 1 {
        format!("\x1b[1;{modifier}{letter}")
    } else if application {
        format!("\x1bO{letter}")
    } else {
        format!("\x1b[{letter}")
    };
    Some(sequence.into_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sent(state: &TerminalState, button: u8, event: MouseEvent, mods: ModifierType) -> String {
        String::from_utf8(state.encode_mouse(button, event, (4, 9), mods)).unwrap()
    }

    #[test]
    fn mouse_events() {
        let mut state = TerminalState::new(80, 24);
        let none = ModifierType::empty();
        assert_eq!(sent(&state, 0, MouseEvent::Press, none), "\x1b[M %*");
        assert_eq!(sent(&state, 0, MouseEvent::Release, none), "\x1b[M#%*");

        state.sgr_mouse = true;
        assert_eq!(sent(&state, 0, MouseEvent::Press, none), "\x1b[<0;5;10M");
        assert_eq!(sent(&state, 2, MouseEvent::Release, none), "\x1b[<2;5;10m");
        assert_eq!(sent(&state, 0, MouseEvent::Move, none), "\x1b[<32;5;10M");
        let ctrl = ModifierType::CONTROL_MASK;
        assert_eq!(
            sent(&state, WHEEL_DOWN, MouseEvent::Press, ctrl),
            "\x1b[<81;5;10M"
        );
    }

    #[test]
    fn navigation_keys() {
        let key =
            |key, mods, app| navigation_key(key, mods, app).map(|b| String::from_utf8(b).unwrap());
        let none = ModifierType::empty();
        assert_eq!(key(Key::Page_Up, none, true).unwrap(), "\x1b[5~");
        assert_eq!(key(Key::Page_Down, none, false).unwrap(), "\x1b[6~");
        assert_eq!(key(Key::Up, none, false).unwrap(), "\x1b[A");
        assert_eq!(key(Key::Up, none, true).unwrap(), "\x1bOA");
        assert_eq!(
            key(Key::Left, ModifierType::CONTROL_MASK, true).unwrap(),
            "\x1b[1;5D"
        );
        assert_eq!(key(Key::a, none, false), None);
    }
}
