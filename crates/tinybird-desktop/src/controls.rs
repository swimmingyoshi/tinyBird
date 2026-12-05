//! Which key or gamepad button drives which GBA button.
//!
//! This is the desktop's copy of the web player's `controls.js`: the same
//! actions in the same order, the same key names (the W3C `KeyboardEvent.code`
//! names, which winit's `KeyCode` variants already use), the same defaults,
//! the same rules, and the same JSON shape in `settings.json` as the web keeps
//! in `tinybird:controls`. A test reads `controls.js` and fails if the two
//! disagree, so a binding means the same thing in both apps.
//!
//! The rules, as on the web:
//! - An action may have several keys and several pad buttons.
//! - Binding an input takes it away from whatever action had it, because one
//!   key driving two GBA buttons is a mistake someone is about to make.
//! - A key bound to the game belongs to the game: the app's single-key
//!   shortcuts on that key stop firing (see `App::handle_key`).

use gilrs::Button as PadButton;
use serde_json::{Map, Value};
use tinybird_core::GbaButton;
use winit::keyboard::KeyCode;

/// Everything that can be bound, in the order the Controls tab lists them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Action {
    Up,
    Down,
    Left,
    Right,
    A,
    B,
    L,
    R,
    Start,
    Select,
    /// Held: run at 4x. Not a GBA button; the cartridge never sees it.
    FastForward,
}

pub const ACTIONS: [Action; 11] = [
    Action::Up,
    Action::Down,
    Action::Left,
    Action::Right,
    Action::A,
    Action::B,
    Action::L,
    Action::R,
    Action::Start,
    Action::Select,
    Action::FastForward,
];

impl Action {
    /// The id stored in settings, and the key in the web's table.
    pub fn id(self) -> &'static str {
        match self {
            Action::Up => "UP",
            Action::Down => "DOWN",
            Action::Left => "LEFT",
            Action::Right => "RIGHT",
            Action::A => "A",
            Action::B => "B",
            Action::L => "L",
            Action::R => "R",
            Action::Start => "START",
            Action::Select => "SELECT",
            Action::FastForward => "FAST_FORWARD",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Action::Up => "Up",
            Action::Down => "Down",
            Action::Left => "Left",
            Action::Right => "Right",
            Action::A => "A",
            Action::B => "B",
            Action::L => "L shoulder",
            Action::R => "R shoulder",
            Action::Start => "Start",
            Action::Select => "Select",
            Action::FastForward => "Fast forward",
        }
    }

    /// The GBA button this presses, or `None` for host-side actions.
    pub fn button(self) -> Option<GbaButton> {
        Some(match self {
            Action::Up => GbaButton::UP,
            Action::Down => GbaButton::DOWN,
            Action::Left => GbaButton::LEFT,
            Action::Right => GbaButton::RIGHT,
            Action::A => GbaButton::A,
            Action::B => GbaButton::B,
            Action::L => GbaButton::L,
            Action::R => GbaButton::R,
            Action::Start => GbaButton::START,
            Action::Select => GbaButton::SELECT,
            Action::FastForward => return None,
        })
    }

    fn index(self) -> usize {
        ACTIONS.iter().position(|&a| a == self).unwrap_or(0)
    }
}

/// The keys and pad buttons bound to one action.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Binding {
    /// `KeyboardEvent.code` names, such as `KeyZ` or `ShiftRight`.
    pub keys: Vec<String>,
    /// W3C "standard gamepad" button indices.
    pub pads: Vec<u8>,
}

/// One thing that can be bound.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Input {
    Key(String),
    Pad(u8),
}

/// The defaults, shared with the web player.
///
/// Face buttons are mapped by position, not by letter: a GBA has A on the
/// right and B to its left, which on a standard pad are buttons 1 and 0.
fn default_binding(action: Action) -> Binding {
    let (keys, pads): (&[&str], &[u8]) = match action {
        Action::Up => (&["ArrowUp"], &[12]),
        Action::Down => (&["ArrowDown"], &[13]),
        Action::Left => (&["ArrowLeft"], &[14]),
        Action::Right => (&["ArrowRight"], &[15]),
        Action::A => (&["KeyZ", "KeyJ"], &[1]),
        Action::B => (&["KeyX", "KeyK"], &[0]),
        Action::L => (&["KeyA", "KeyQ"], &[4]),
        Action::R => (&["KeyS", "KeyW"], &[5]),
        Action::Start => (&["Enter"], &[9]),
        Action::Select => (&["ShiftRight", "ShiftLeft", "Backspace"], &[8]),
        Action::FastForward => (&["Space"], &[7]),
    };
    Binding {
        keys: keys.iter().map(|k| k.to_string()).collect(),
        pads: pads.to_vec(),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Controls {
    table: [Binding; ACTIONS.len()],
}

impl Default for Controls {
    fn default() -> Self {
        Self {
            table: ACTIONS.map(default_binding),
        }
    }
}

impl Controls {
    /// Read the stored table, the way the web's `normalize` does: unknown
    /// actions are dropped, a missing or malformed list falls back to its
    /// default, and an explicitly empty list is kept, because someone unbound
    /// that action on purpose.
    pub fn from_json(stored: &Map<String, Value>) -> Self {
        let mut controls = Self::default();
        for action in ACTIONS {
            let Some(entry) = stored.get(action.id()).and_then(Value::as_object) else {
                continue;
            };
            let binding = &mut controls.table[action.index()];
            if let Some(keys) = entry.get("keys").and_then(Value::as_array) {
                binding.keys = keys
                    .iter()
                    .filter_map(Value::as_str)
                    .filter(|k| !k.is_empty())
                    .map(str::to_string)
                    .collect();
            }
            if let Some(pads) = entry.get("pads").and_then(Value::as_array) {
                binding.pads = pads
                    .iter()
                    .filter_map(Value::as_u64)
                    .filter(|&i| i < 32)
                    .map(|i| i as u8)
                    .collect();
            }
        }
        controls
    }

    /// The whole table, in the shape `from_json` reads and the web stores.
    pub fn to_json(&self) -> Map<String, Value> {
        ACTIONS
            .iter()
            .map(|&action| {
                let binding = &self.table[action.index()];
                let entry = serde_json::json!({ "keys": binding.keys, "pads": binding.pads });
                (action.id().to_string(), entry)
            })
            .collect()
    }

    pub fn binding(&self, action: Action) -> &Binding {
        &self.table[action.index()]
    }

    pub fn action_for_key(&self, code: &str) -> Option<Action> {
        ACTIONS
            .into_iter()
            .find(|&action| self.binding(action).keys.iter().any(|k| k == code))
    }

    pub fn action_for_pad(&self, index: u8) -> Option<Action> {
        ACTIONS
            .into_iter()
            .find(|&action| self.binding(action).pads.contains(&index))
    }

    /// Add `input` to `action`, taking it from whichever action had it.
    /// Returns that action, if another one lost it.
    pub fn bind(&mut self, action: Action, input: Input) -> Option<Action> {
        let mut previous = None;
        for other in ACTIONS {
            let binding = &mut self.table[other.index()];
            let before = binding.keys.len() + binding.pads.len();
            match &input {
                Input::Key(code) => binding.keys.retain(|k| k != code),
                Input::Pad(index) => binding.pads.retain(|p| p != index),
            }
            if other != action && binding.keys.len() + binding.pads.len() < before {
                previous = Some(other);
            }
        }
        let binding = &mut self.table[action.index()];
        match input {
            Input::Key(code) => binding.keys.push(code),
            Input::Pad(index) => binding.pads.push(index),
        }
        previous
    }

    /// Remove every key and pad button from `action`.
    pub fn clear(&mut self, action: Action) {
        self.table[action.index()] = Binding::default();
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// The home screen's reminder of the keys: "Move: arrows  A/B: Z/X",
    /// "L/R: A/S", "Start: Enter", from the first key bound to each action.
    pub fn home_hint(&self) -> [String; 3] {
        const DIRECTIONS: [Action; 4] = [Action::Up, Action::Down, Action::Left, Action::Right];
        let first = |action: Action| {
            self.binding(action)
                .keys
                .first()
                .map(|key| key_label(key))
                .unwrap_or_else(|| "-".to_string())
        };
        let on_arrows = DIRECTIONS
            .iter()
            .zip(["ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight"])
            .all(|(&action, arrow)| {
                self.binding(action).keys.first().map(String::as_str) == Some(arrow)
            });
        let moves = if on_arrows {
            "arrows".to_string()
        } else {
            DIRECTIONS.map(first).join("/")
        };
        [
            format!(
                "Move: {moves}  A/B: {}/{}",
                first(Action::A),
                first(Action::B)
            ),
            format!("L/R: {}/{}", first(Action::L), first(Action::R)),
            format!("Start: {}", first(Action::Start)),
        ]
    }

    /// What the Controls tab shows for an action: keys, then pad buttons.
    pub fn describe(&self, action: Action) -> String {
        let binding = self.binding(action);
        let keys: Vec<String> = binding.keys.iter().map(|k| key_label(k)).collect();
        let pads: Vec<&str> = binding.pads.iter().map(|&p| pad_label(p)).collect();
        match (keys.is_empty(), pads.is_empty()) {
            (true, true) => String::new(),
            (false, true) => keys.join("  "),
            (true, false) => format!("Pad: {}", pads.join(", ")),
            (false, false) => format!("{}  /  {}", keys.join("  "), pads.join(", ")),
        }
    }
}

/// The stored name of a key: winit's `KeyCode` variants are the W3C codes.
pub fn key_name(code: KeyCode) -> String {
    format!("{code:?}")
}

/// Keys the desktop keeps for itself. Esc cancels listening for a key (and
/// pauses), the F-keys are commands, Ctrl and Alt are for shortcuts and the
/// menu bar. Binding one would make the key do two things or none.
pub fn is_reserved(code: KeyCode) -> bool {
    let name = key_name(code);
    matches!(
        code,
        KeyCode::Escape
            | KeyCode::ControlLeft
            | KeyCode::ControlRight
            | KeyCode::AltLeft
            | KeyCode::AltRight
            | KeyCode::SuperLeft
            | KeyCode::SuperRight
            | KeyCode::Meta
    ) || (name.len() > 1 && name.starts_with('F') && name[1..].chars().all(|c| c.is_ascii_digit()))
}

/// A key name as a person reads it. The desktop font has no arrow glyphs, so
/// arrows are spelled out where the web draws them.
pub fn key_label(code: &str) -> String {
    if let Some(rest) = code.strip_prefix("Key") {
        return rest.to_string();
    }
    if let Some(rest) = code.strip_prefix("Digit") {
        return rest.to_string();
    }
    if let Some(rest) = code.strip_prefix("Numpad") {
        return format!("Num {rest}");
    }
    if let Some(rest) = code.strip_prefix("Arrow") {
        return rest.to_string();
    }
    match code {
        "Backspace" => "Bksp",
        "ShiftLeft" => "L Shift",
        "ShiftRight" => "R Shift",
        "BracketLeft" => "[",
        "BracketRight" => "]",
        "Minus" => "-",
        "Equal" => "=",
        "Comma" => ",",
        "Period" => ".",
        "Slash" => "/",
        "Semicolon" => ";",
        "Quote" => "'",
        "Backquote" => "`",
        "Backslash" => "\\",
        other => other,
    }
    .to_string()
}

/// A standard-gamepad button index as a position, as the web names it.
pub fn pad_label(index: u8) -> &'static str {
    match index {
        0 => "Face down",
        1 => "Face right",
        2 => "Face left",
        3 => "Face up",
        4 => "L bumper",
        5 => "R bumper",
        6 => "L trigger",
        7 => "R trigger",
        8 => "Select",
        9 => "Start",
        10 => "L stick",
        11 => "R stick",
        12 => "Pad up",
        13 => "Pad down",
        14 => "Pad left",
        15 => "Pad right",
        _ => "Other button",
    }
}

/// A gilrs button as its standard-gamepad index, the numbering the web uses.
pub fn pad_index(button: PadButton) -> Option<u8> {
    Some(match button {
        PadButton::South => 0,
        PadButton::East => 1,
        PadButton::West => 2,
        PadButton::North => 3,
        PadButton::LeftTrigger => 4,
        PadButton::RightTrigger => 5,
        PadButton::LeftTrigger2 => 6,
        PadButton::RightTrigger2 => 7,
        PadButton::Select => 8,
        PadButton::Start => 9,
        PadButton::LeftThumb => 10,
        PadButton::RightThumb => 11,
        PadButton::DPadUp => 12,
        PadButton::DPadDown => 13,
        PadButton::DPadLeft => 14,
        PadButton::DPadRight => 15,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const WEB: &str = include_str!("../../tinybird-web/src/assets/controls.js");

    /// The quoted strings and numbers inside `[...]` after `field:` on `line`.
    fn list_after<'a>(line: &'a str, field: &str) -> Vec<&'a str> {
        let start = line.find(&format!("{field}: [")).expect("field present") + field.len() + 3;
        let end = start + line[start..].find(']').expect("list closed");
        line[start..end]
            .split(',')
            .map(|item| item.trim().trim_matches('"'))
            .filter(|item| !item.is_empty())
            .collect()
    }

    #[test]
    fn the_home_screen_hint_follows_the_bindings() {
        let mut controls = Controls::default();
        assert_eq!(
            controls.home_hint(),
            ["Move: arrows  A/B: Z/X", "L/R: A/S", "Start: Enter"].map(String::from)
        );
        controls.clear(Action::Up);
        controls.bind(Action::Up, Input::Key("KeyW".into()));
        controls.clear(Action::B);
        let hint = controls.home_hint();
        assert_eq!(hint[0], "Move: W/Down/Left/Right  A/B: Z/-");
        assert_eq!(
            hint[1], "L/R: A/S",
            "W was R's second key, so S still leads"
        );
    }

    #[test]
    fn the_defaults_match_the_web_player() {
        let block = &WEB[WEB.find("export const DEFAULTS").expect("DEFAULTS")..];
        let block = &block[..block.find("});").expect("DEFAULTS closed")];
        for action in ACTIONS {
            let prefix = format!("  {}: {{", action.id());
            let line = block
                .lines()
                .find(|line| line.starts_with(&prefix))
                .unwrap_or_else(|| panic!("controls.js has no default for {}", action.id()));
            let ours = default_binding(action);
            assert_eq!(
                list_after(line, "keys"),
                ours.keys,
                "{} keys differ",
                action.id()
            );
            let pads: Vec<u8> = list_after(line, "pads")
                .iter()
                .map(|p| p.parse().unwrap())
                .collect();
            assert_eq!(pads, ours.pads, "{} pads differ", action.id());
        }
    }

    #[test]
    fn the_actions_and_labels_match_the_web_player_in_order() {
        let web: Vec<(&str, &str)> = WEB
            .lines()
            .filter(|line| line.trim_start().starts_with("{ id: \""))
            .map(|line| {
                let field = |name: &str| {
                    let at = line.find(&format!("{name}: \"")).unwrap() + name.len() + 3;
                    &line[at..at + line[at..].find('"').unwrap()]
                };
                (field("id"), field("label"))
            })
            .collect();
        let ours: Vec<(&str, &str)> = ACTIONS.iter().map(|a| (a.id(), a.label())).collect();
        assert_eq!(web, ours);
    }

    #[test]
    fn every_default_key_is_a_real_winit_key_name() {
        // Spot-check that winit's names are the W3C ones the web stores.
        assert_eq!(key_name(KeyCode::KeyZ), "KeyZ");
        assert_eq!(key_name(KeyCode::ShiftRight), "ShiftRight");
        assert_eq!(key_name(KeyCode::ArrowUp), "ArrowUp");
        assert_eq!(key_name(KeyCode::Space), "Space");
        assert_eq!(key_name(KeyCode::Backspace), "Backspace");
        assert_eq!(key_name(KeyCode::Enter), "Enter");
    }

    #[test]
    fn binding_a_key_takes_it_from_its_old_action() {
        let mut controls = Controls::default();
        let previous = controls.bind(Action::A, Input::Key("Space".into()));
        assert_eq!(previous, Some(Action::FastForward));
        assert_eq!(controls.action_for_key("Space"), Some(Action::A));
        assert!(controls.binding(Action::FastForward).keys.is_empty());
        assert_eq!(controls.binding(Action::A).keys, ["KeyZ", "KeyJ", "Space"]);
    }

    #[test]
    fn rebinding_a_key_to_its_own_action_reports_no_loss() {
        let mut controls = Controls::default();
        assert_eq!(controls.bind(Action::A, Input::Key("KeyZ".into())), None);
        assert_eq!(controls.binding(Action::A).keys, ["KeyJ", "KeyZ"]);
    }

    #[test]
    fn stored_tables_are_read_like_the_web_reads_them() {
        let stored: Map<String, Value> = serde_json::from_str(
            r#"{
                "A": { "keys": ["KeyP"], "pads": [2] },
                "B": { "keys": [] },
                "SELECT": { "keys": "not a list" },
                "TURBO": { "keys": ["KeyT"] }
            }"#,
        )
        .unwrap();
        let controls = Controls::from_json(&stored);
        assert_eq!(controls.binding(Action::A).keys, ["KeyP"]);
        assert_eq!(controls.binding(Action::A).pads, [2]);
        assert!(
            controls.binding(Action::B).keys.is_empty(),
            "an empty list is kept"
        );
        assert_eq!(
            controls.binding(Action::B).pads,
            [0],
            "a missing list is the default"
        );
        assert_eq!(
            controls.binding(Action::Select),
            &default_binding(Action::Select)
        );
        assert_eq!(Controls::from_json(&controls.to_json()), controls);
    }

    #[test]
    fn escape_function_keys_and_modifiers_are_reserved() {
        for code in [
            KeyCode::Escape,
            KeyCode::F1,
            KeyCode::F12,
            KeyCode::ControlLeft,
            KeyCode::AltRight,
        ] {
            assert!(is_reserved(code), "{code:?} should be reserved");
        }
        for code in [
            KeyCode::KeyF,
            KeyCode::Space,
            KeyCode::Tab,
            KeyCode::ShiftLeft,
        ] {
            assert!(!is_reserved(code), "{code:?} should be bindable");
        }
    }

    #[test]
    fn descriptions_read_as_keys_then_pad_buttons() {
        let controls = Controls::default();
        assert_eq!(controls.describe(Action::A), "Z  J  /  Face right");
        assert_eq!(controls.describe(Action::Up), "Up  /  Pad up");
        let mut empty = Controls::default();
        empty.clear(Action::Start);
        assert_eq!(empty.describe(Action::Start), "");
    }
}
