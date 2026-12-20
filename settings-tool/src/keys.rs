//! Keyboard actions and key names, taken from Game-TS3.exe's input tables.

/// (save name, label as shown in the game's Keyboard screen, default key, rebindable)
pub const ACTIONS: &[(&str, &str, &str, bool)] = &[
    ("PC_MOVE_UP", "Move Forward/Accelerate", "W", true),
    ("PC_MOVE_DOWN", "Move Backward/Reverse", "S", true),
    ("PC_MOVE_LEFT", "Move Leftward", "A", true),
    ("PC_MOVE_RIGHT", "Move Rightward", "D", true),
    ("PC_JUMP", "Jump", "SPACE", true),
    ("PC_INTERACT", "Pick up/Throw/Interactive/Shoot", "MOUSELEFT", true),
    ("PC_SHOULDCHARGE", "Shoulder Charge/Drop/Dodge", "MOUSERIGHT", true),
    ("PC_SWAP_WOODY", "Switch to Woody", "1", true),
    ("PC_SWAP_BUZZ", "Switch to Buzz", "2", true),
    ("PC_SWAP_JESSIE", "Switch to Jessie", "3", true),
    ("PC_TARGET_MODE", "Enter aiming mode", "E", true),
    ("PC_QUEST", "Quest", "Q", true),
    ("PC_WEAPON_CYCLE_UP", "Cycle weapon up", "MOUSEWHEELUP", true),
    ("PC_WEAPON_CYCLE_DOWN", "Cycle weapon down", "MOUSEWHEELDOWN", true),
    ("PC_TOOL_CYCLE_LEFT", "Cycle tool up", "SHIFT+MOUSEWHEELUP", true),
    ("PC_TOOL_CYCLE_RIGHT", "Cycle tool down", "SHIFT+MOUSEWHEELDOWN", true),
    ("PC_CAMERA", "Rotate Camera in 3D world", "MouseMovement", false),
    ("PC_HELP", "Help", "F1", false),
    ("PC_PAUSE_MENU", "Pause", "ESCAPE", false),
];

/// Keys the player can assign (the game's key-name table; F1 and ESCAPE are
/// taken by Help and Pause).
pub const KEYS: &[&str] = &[
    "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q", "R",
    "S", "T", "U", "V", "W", "X", "Y", "Z", "0", "1", "2", "3", "4", "5", "6", "7", "8", "9",
    "SPACE", "TILDE", "MINUS", "PLUS", "LEFTBRACKET", "RIGHTBRACKET", "FORWARDSLASH",
    "SEMICOLON", "QUOTE", "PERIOD", "COMMA", "BACKSLASH", "BACKSPACE", "TAB", "ENTER",
    "INSERT", "DELETE", "HOME", "END", "PAGEUP", "PAGEDOWN", "UP", "DOWN", "LEFT", "CENTER",
    "RIGHT", "MULTIPLY", "ADD", "SUBTRACT", "DIVIDE", "NUM0", "NUM1", "NUM2", "NUM3", "NUM4",
    "NUM5", "NUM6", "NUM7", "NUM8", "NUM9", "NUMDOT", "NUMENTER", "NUMLOCK", "F2", "F3", "F4",
    "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12", "MOUSELEFT", "MOUSEMIDDLE",
    "MOUSERIGHT", "MOUSEWHEELUP", "MOUSEWHEELDOWN", "LSHIFT", "LCONTROL", "LALT", "RSHIFT",
    "RCONTROL", "RALT",
];

pub fn pretty(key: &str) -> String {
    if let Some(k) = key.strip_prefix("SHIFT+") {
        return format!("Shift + {}", pretty(k));
    }
    let s = match key {
        "SPACE" => "Space",
        "TILDE" => "~ (tilde)",
        "MINUS" => "-",
        "PLUS" => "= / +",
        "LEFTBRACKET" => "[",
        "RIGHTBRACKET" => "]",
        "FORWARDSLASH" => "/",
        "SEMICOLON" => ";",
        "QUOTE" => "'",
        "PERIOD" => ".",
        "COMMA" => ",",
        "BACKSLASH" => "\\",
        "BACKSPACE" => "Backspace",
        "TAB" => "Tab",
        "ENTER" => "Enter",
        "INSERT" => "Insert",
        "DELETE" => "Delete",
        "HOME" => "Home",
        "END" => "End",
        "PAGEUP" => "Page Up",
        "PAGEDOWN" => "Page Down",
        "UP" => "Arrow Up",
        "DOWN" => "Arrow Down",
        "LEFT" => "Arrow Left",
        "RIGHT" => "Arrow Right",
        "CENTER" => "Numpad 5 (center)",
        "MULTIPLY" => "Numpad *",
        "ADD" => "Numpad +",
        "SUBTRACT" => "Numpad -",
        "DIVIDE" => "Numpad /",
        "NUMDOT" => "Numpad .",
        "NUMENTER" => "Numpad Enter",
        "NUMLOCK" => "Num Lock",
        "MOUSELEFT" => "Mouse Left",
        "MOUSEMIDDLE" => "Mouse Middle",
        "MOUSERIGHT" => "Mouse Right",
        "MOUSEWHEELUP" => "Mouse Wheel Up",
        "MOUSEWHEELDOWN" => "Mouse Wheel Down",
        "LSHIFT" => "Left Shift",
        "LCONTROL" => "Left Ctrl",
        "LALT" => "Left Alt",
        "RSHIFT" => "Right Shift",
        "RCONTROL" => "Right Ctrl",
        "RALT" => "Right Alt",
        "ESCAPE" => "Esc",
        "MouseMovement" => "Mouse Movement",
        k if k.starts_with("NUM") && k.len() == 4 => return format!("Numpad {}", &k[3..]),
        k => k,
    };
    s.to_string()
}

pub fn defaults() -> Vec<(String, String)> {
    ACTIONS.iter().map(|(a, _, k, _)| (a.to_string(), k.to_string())).collect()
}

/// Bring a saved layout into the game's order, filling missing actions with defaults.
pub fn normalize(saved: Option<Vec<(String, String)>>) -> Vec<(String, String)> {
    let saved = saved.unwrap_or_default();
    ACTIONS
        .iter()
        .map(|(a, _, d, _)| {
            let k = saved.iter().find(|(sa, _)| sa == a).map(|(_, k)| k.clone()).unwrap_or(d.to_string());
            (a.to_string(), k)
        })
        .collect()
}

pub fn valid(key: &str) -> bool {
    let k = key.strip_prefix("SHIFT+").unwrap_or(key);
    KEYS.contains(&k)
}
