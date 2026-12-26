//! Pressing one of the spectator's own keys in the game window, for what the
//! Replay API can't do: the game's camera mode (S manual, D directed; the
//! game's default keys).
//!
//! The game reads the keyboard only while its window has the focus, so the
//! window is brought to the front for the press, and whatever had the focus
//! (the Control Panel, as a champion was just picked there) gets it back
//! right after.

/// A key the game knows, sent by its place on the keyboard (scan code), so
/// that the keyboard layout and a Japanese input mode don't matter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GameKey {
    /// The manual camera (S): the auto camera stops taking the camera away.
    ManualCamera,
    /// The auto (directed) camera (D).
    DirectedCamera,
}

impl GameKey {
    /// The key's set 1 scan code.
    #[cfg_attr(not(windows), allow(dead_code))]
    fn scan_code(self) -> u16 {
        match self {
            Self::ManualCamera => 0x1F,   // S
            Self::DirectedCamera => 0x20, // D
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::ManualCamera => "S",
            Self::DirectedCamera => "D",
        }
    }
}

/// Presses `key` in the game window. Blocks for a moment (about 0.2 s): call
/// it off the async runtime.
#[cfg(windows)]
pub fn press(key: GameKey) -> Result<(), String> {
    use std::thread::sleep;
    use std::time::{Duration, Instant};
    use windows::core::w;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP,
        KEYEVENTF_SCANCODE, VIRTUAL_KEY,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowW, GetForegroundWindow, IsIconic, SetForegroundWindow,
    };

    let game = unsafe { FindWindowW(None, w!("League of Legends (TM) Client")) }
        .map_err(|_| "ゲームのウィンドウが見つかりません".to_string())?;
    if unsafe { IsIconic(game) }.as_bool() {
        return Err("ゲームのウィンドウが最小化されています".to_string());
    }
    let before = unsafe { GetForegroundWindow() };
    if before != game {
        // Allowed while this app has the focus (the Control Panel was just used).
        let _ = unsafe { SetForegroundWindow(game) };
        let start = Instant::now();
        while unsafe { GetForegroundWindow() } != game {
            if start.elapsed() > Duration::from_millis(300) {
                return Err("ゲームのウィンドウを前面にできませんでした".to_string());
            }
            sleep(Duration::from_millis(10));
        }
        // Give the game a moment to take the keyboard.
        sleep(Duration::from_millis(50));
    }
    let event = |flags: KEYBD_EVENT_FLAGS| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(0),
                wScan: key.scan_code(),
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    let send = |input: INPUT| unsafe { SendInput(&[input], std::mem::size_of::<INPUT>() as i32) };
    let down = send(event(KEYEVENTF_SCANCODE));
    sleep(Duration::from_millis(40));
    let up = send(event(KEYEVENTF_SCANCODE | KEYEVENTF_KEYUP));
    sleep(Duration::from_millis(50));
    if before != game && !before.is_invalid() {
        let _ = unsafe { SetForegroundWindow(before) };
    }
    if down != 1 || up != 1 {
        return Err(format!("{} キーを送れませんでした", key.label()));
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn press(key: GameKey) -> Result<(), String> {
    Err(format!("{} キーを送れるのは Windows だけです", key.label()))
}
