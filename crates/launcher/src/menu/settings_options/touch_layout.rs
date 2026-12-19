//! Saved touch-control placements: positions as fractions of available safe-screen travel, plus
//! optional uniform size multipliers.
use super::SettingsOptions;
use semantic_input::{PhysicalControl, TouchControlMode};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use ui::mod_touch::TOUCH_CONTROL_SCALE;

/// Fixed-point resolution of persisted normalized positions.
const UNITS: f32 = 10_000.;
/// Fixed-point resolution of persisted scales.
const SCALE_UNITS: f32 = 1_000.;
/// Mod button placements kept for mods that are not loaded, beyond which later names drop.
const MAX_MOD_PLACEMENTS: usize = 64;
pub const MAX_TEXT_BOXES: usize = 32;
pub const MAX_TOUCH_LAYOUT_PROFILES: usize = 64;
pub const MAX_TOUCH_CONTROL_LAYERS: usize = 64;
pub const MAX_TOUCH_BUTTON_EVENTS: usize = 64;
pub const MAX_TEXT_BOX_ID_BYTES: usize = 32;
pub const MAX_CUSTOM_TOUCH_BUTTONS: usize = (u16::MAX - 80) as usize;

/// A configured player-owned touch button, addressed by its stable slot.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CustomTouchButton {
    pub slot: usize,
    pub hit_id: u16,
    pub control: PhysicalControl,
    pub label: &'static str,
}

/// Maps a Touch settings dropdown index to a physical keyboard or mouse control.
pub fn custom_touch_control(value: i32) -> Option<(PhysicalControl, &'static str)> {
    use PhysicalControl::{KeyboardUsage as Key, MouseButton as Mouse};
    Some(match value {
        1 => (Key(0x1a), "W"),
        2 => (Key(0x04), "A"),
        3 => (Key(0x16), "S"),
        4 => (Key(0x07), "D"),
        5 => (Key(0x2c), "Space"),
        6 => (Key(0xe1), "Shift"),
        7 => (Key(0xe0), "Ctrl"),
        8 => (Key(0xe2), "Alt"),
        9 => (Key(0x14), "Q"),
        10 => (Key(0x08), "E"),
        11 => (Key(0x09), "F"),
        12 => (Key(0x15), "R"),
        13 => (Key(0x17), "T"),
        14 => (Key(0x0a), "G"),
        15 => (Key(0x06), "C"),
        16 => (Key(0x1b), "X"),
        17 => (Key(0x1d), "Z"),
        18 => (Key(0x19), "V"),
        19 => (Key(0x05), "B"),
        20 => (Key(0x1e), "1"),
        21 => (Key(0x1f), "2"),
        22 => (Key(0x20), "3"),
        23 => (Key(0x21), "4"),
        24 => (Key(0x22), "5"),
        25 => (Key(0x23), "6"),
        26 => (Key(0x24), "7"),
        27 => (Key(0x25), "8"),
        28 => (Key(0x26), "9"),
        29 => (Key(0x27), "0"),
        30 => (Key(0x28), "Enter"),
        31 => (Key(0x2b), "Tab"),
        32 => (Key(0x29), "Escape"),
        33 => (Mouse(1), "Mouse Left"),
        34 => (Mouse(2), "Mouse Right"),
        35 => (Mouse(3), "Mouse Middle"),
        36 => (Mouse(4), "Mouse 4"),
        37 => (Mouse(5), "Mouse 5"),
        38 => (Key(0x3a), "F1"),
        39 => (Key(0x3b), "F2"),
        40 => (Key(0x3c), "F3"),
        41 => (Key(0x3d), "F4"),
        42 => (Key(0x3e), "F5"),
        43 => (Key(0x3f), "F6"),
        44 => (Key(0x40), "F7"),
        45 => (Key(0x41), "F8"),
        46 => (Key(0x42), "F9"),
        47 => (Key(0x43), "F10"),
        48 => (Key(0x44), "F11"),
        49 => (Key(0x45), "F12"),
        50 => (Key(0x2a), "Backspace"),
        51 => (Key(0x0c), "I"),
        52 => (Key(0x12), "O"),
        53 => (Key(0x13), "P"),
        54 => (Key(0x0b), "H"),
        55 => (Key(0x1c), "Y"),
        56 => (Key(0x18), "U"),
        57 => (Key(0x0d), "J"),
        58 => (Key(0x0e), "K"),
        59 => (Key(0x0f), "L"),
        60 => (Key(0x10), "M"),
        61 => (Key(0x11), "N"),
        62 => (Key(0x52), "Arrow Up"),
        63 => (Key(0x51), "Arrow Down"),
        64 => (Key(0x50), "Arrow Left"),
        65 => (Key(0x4f), "Arrow Right"),
        66 => (Key(0x39), "Caps Lock"),
        67 => (Key(0xe3), "Super"),
        _ => return None,
    })
}

/// Stable placement identity for a player-created text box.
pub fn text_box_placement_name(id: &str) -> String {
    format!("textbox_{id}")
}

/// Validates a saved layout profile name.
fn valid_profile_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 32
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '_' | '-'))
}

/// Validates a persisted text widget.
fn valid_text_box(id: &str, widget: &TouchTextBox) -> bool {
    valid_text_box_id(id)
        && !widget.label.trim().is_empty()
        && widget.label.len() <= 96
        && (8..=512).contains(&widget.width)
        && (8..=256).contains(&widget.height)
        && (6..=48).contains(&widget.font_size)
}

/// Validates a stable text-box identity.
pub fn valid_text_box_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_TEXT_BOX_ID_BYTES
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"_-".contains(&byte))
}

/// Whether a placement key belongs to an authored text box.
pub fn is_text_box_placement_name(name: &str) -> bool {
    name.strip_prefix("textbox_").is_some_and(valid_text_box_id)
}

/// Stable placement identity for a player-created button.
pub fn custom_placement_name(slot: usize) -> String {
    format!("custom_{slot}")
}

/// Whether a saved placement belongs to one of the bounded player-created button slots.
pub fn is_custom_placement_name(name: &str) -> bool {
    name.strip_prefix("custom_")
        .and_then(|slot| slot.parse::<usize>().ok())
        .is_some_and(|slot| slot < MAX_CUSTOM_TOUCH_BUTTONS)
}

/// A player-authored text-only touch widget. It never dispatches gameplay input.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TouchTextBox {
    pub label: String,
    pub width: u16,
    pub height: u16,
    pub font_size: u16,
    pub foreground: [u8; 4],
    pub background: [u8; 4],
}

impl Default for TouchTextBox {
    fn default() -> Self {
        Self {
            label: "Text".into(),
            width: 96,
            height: 28,
            font_size: 14,
            foreground: [255; 4],
            background: [24, 28, 36, 210],
        }
    }
}

/// Shape of the joystick's background or draggable knob.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TouchJoystickShape {
    #[default]
    Round,
    Square,
}

/// Independent appearance settings for the movement joystick.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TouchJoystickStyle {
    pub background_color: [u8; 4],
    pub knob_color: [u8; 4],
    pub alpha: u8,
    pub knob_size: u8,
    pub background_shape: TouchJoystickShape,
    pub knob_shape: TouchJoystickShape,
}

impl Default for TouchJoystickStyle {
    fn default() -> Self {
        Self {
            background_color: [255; 4],
            knob_color: [255; 4],
            alpha: 100,
            knob_size: 50,
            background_shape: TouchJoystickShape::Round,
            knob_shape: TouchJoystickShape::Round,
        }
    }
}

fn valid_joystick_style(style: TouchJoystickStyle) -> bool {
    style.alpha <= 100 && (20..=100).contains(&style.knob_size)
}

/// Appearance settings for one authored button, with independent released and pressed states.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TouchButtonStyle {
    pub released_color: [u8; 4],
    pub pressed_color: [u8; 4],
    pub text_color: [u8; 4],
    pub pressed_text_color: [u8; 4],
    pub font_size: u8,
    #[serde(default)]
    pub border_color: [u8; 4],
    #[serde(default)]
    pub border_width: u8,
    #[serde(default = "default_touch_button_corner_radius")]
    pub corner_radius: u8,
    #[serde(default = "default_touch_button_pressed_scale")]
    pub pressed_scale: u8,
}

const fn default_touch_button_corner_radius() -> u8 {
    8
}

const fn default_touch_button_pressed_scale() -> u8 {
    100
}

impl Default for TouchButtonStyle {
    fn default() -> Self {
        Self {
            released_color: [255; 4],
            pressed_color: [255; 4],
            text_color: [0, 0, 0, 255],
            pressed_text_color: [230, 230, 230, 255],
            font_size: 14,
            border_color: [0, 0, 0, 0],
            border_width: 0,
            corner_radius: default_touch_button_corner_radius(),
            pressed_scale: default_touch_button_pressed_scale(),
        }
    }
}

fn valid_button_style(style: TouchButtonStyle) -> bool {
    (6..=32).contains(&style.font_size)
        && style.border_width <= 8
        && style.corner_radius <= 16
        && (80..=100).contains(&style.pressed_scale)
}

/// Explicit placements, authored text widgets and per-button appearance. Flattening preserves the old placement JSON.
/// Ordered actions run when a configured touch control completes a tap.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TouchButtonEvent {
    ToggleUtilities,
    ToggleDebugOverlay,
    TogglePlayerList,
    OpenEmotes,
    OpenChat,
    OpenPause,
    ToggleActiveLayerVisibility,
    ScrollUp,
    ScrollDown,
    Key,
    LauncherEvent,
    SwitchLayer,
    ShowLayer,
    HideLayer,
    SendText,
}

impl TouchButtonEvent {
    /// Stable short label used in the touch editor's selected-widget caption.
    pub const fn label(self) -> &'static str {
        match self {
            Self::ToggleUtilities => "Utilities",
            Self::ToggleDebugOverlay => "Debug",
            Self::TogglePlayerList => "Player List",
            Self::OpenEmotes => "Emotes",
            Self::OpenChat => "Chat",
            Self::OpenPause => "Pause Menu",
            Self::ToggleActiveLayerVisibility => "Toggle Layer",
            Self::ScrollUp => "Scroll Up",
            Self::ScrollDown => "Scroll Down",
            Self::Key => "Key",
            Self::LauncherEvent => "Launcher Event",
            Self::SwitchLayer => "Switch Layer",
            Self::ShowLayer => "Show Layer",
            Self::HideLayer => "Hide Layer",
            Self::SendText => "Send Text",
        }
    }

    /// Whether this event needs a string value in the event editor.
    pub const fn requires_value(self) -> bool {
        matches!(
            self,
            Self::Key
                | Self::LauncherEvent
                | Self::SwitchLayer
                | Self::ShowLayer
                | Self::HideLayer
                | Self::SendText
        )
    }

    /// Cycles the editor's event picker through supported actions.
    pub const fn from_index(index: u8) -> Self {
        match index % 15 {
            0 => Self::ToggleUtilities,
            1 => Self::ToggleDebugOverlay,
            2 => Self::TogglePlayerList,
            3 => Self::OpenEmotes,
            4 => Self::OpenChat,
            5 => Self::OpenPause,
            6 => Self::ToggleActiveLayerVisibility,
            7 => Self::ScrollUp,
            8 => Self::ScrollDown,
            9 => Self::Key,
            10 => Self::LauncherEvent,
            11 => Self::SwitchLayer,
            12 => Self::ShowLayer,
            13 => Self::HideLayer,
            _ => Self::SendText,
        }
    }
}

/// Operation mode that makes a control layer eligible for display.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TouchLayerMode {
    #[default]
    Always,
    Touch,
    Classic,
    Crosshair,
}

impl TouchLayerMode {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Always => "Always",
            Self::Touch => "Touch mode",
            Self::Classic => "Classic mode",
            Self::Crosshair => "Crosshair mode",
        }
    }

    const fn next(self) -> Self {
        match self {
            Self::Always => Self::Touch,
            Self::Touch => Self::Classic,
            Self::Classic => Self::Crosshair,
            Self::Crosshair => Self::Always,
        }
    }

    const fn matches(self, mode: TouchControlMode) -> bool {
        match self {
            Self::Always => true,
            Self::Touch => matches!(mode, TouchControlMode::Touch),
            Self::Classic => matches!(mode, TouchControlMode::Classic),
            Self::Crosshair => matches!(mode, TouchControlMode::Crosshair),
        }
    }
}

/// Input operation that controls whether a layer is suppressed.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TouchLayerOperation {
    #[default]
    Touch,
    PhysicalMouse,
    Gamepad,
}

/// Game scene in which a layer is eligible for display.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TouchLayerVisibility {
    #[default]
    Always,
    InGame,
    InMenu,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TouchGameState {
    #[default]
    InGame,
    InMenu,
}

impl TouchLayerVisibility {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Always => "Always",
            Self::InGame => "In-Game",
            Self::InMenu => "In-Menu",
        }
    }

    const fn matches(self, state: TouchGameState) -> bool {
        matches!(self, Self::Always)
            || matches!(
                (self, state),
                (Self::InGame, TouchGameState::InGame) | (Self::InMenu, TouchGameState::InMenu)
            )
    }

    const fn next(self) -> Self {
        match self {
            Self::Always => Self::InGame,
            Self::InGame => Self::InMenu,
            Self::InMenu => Self::Always,
        }
    }
}

/// Zalith-compatible visibility policy for one control layer.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TouchLayerCondition {
    #[serde(default = "default_true")]
    pub hide_when_mouse: bool,
    #[serde(default = "default_true")]
    pub hide_when_gamepad: bool,
    #[serde(default)]
    pub visibility: TouchLayerVisibility,
}

const fn default_true() -> bool {
    true
}

impl Default for TouchLayerCondition {
    fn default() -> Self {
        Self {
            hide_when_mouse: true,
            hide_when_gamepad: true,
            visibility: TouchLayerVisibility::Always,
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct TouchLayoutProfile {
    #[serde(default)]
    placements: BTreeMap<String, Placement>,
    #[serde(default)]
    text_boxes: BTreeMap<String, TouchTextBox>,
    #[serde(default)]
    layers: BTreeMap<String, bool>,
    #[serde(default)]
    layer_modes: BTreeMap<String, TouchLayerMode>,
    #[serde(default)]
    layer_conditions: BTreeMap<String, TouchLayerCondition>,
    #[serde(default)]
    assignments: BTreeMap<String, String>,
    #[serde(default)]
    active_layer: Option<String>,
    #[serde(default)]
    joystick_deadzone: Option<u8>,
    #[serde(default)]
    joystick_sensitivity: Option<u8>,
    #[serde(default)]
    joystick_style: Option<TouchJoystickStyle>,
    #[serde(default)]
    button_events: BTreeMap<String, Vec<TouchButtonEvent>>,
    #[serde(default)]
    button_event_values: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    button_styles: BTreeMap<String, TouchButtonStyle>,
    #[serde(default)]
    button_labels: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct TouchLayout {
    #[serde(flatten)]
    placements: BTreeMap<String, Placement>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    text_boxes: BTreeMap<String, TouchTextBox>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    profiles: BTreeMap<String, TouchLayoutProfile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    active_profile: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    layers: BTreeMap<String, bool>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    layer_modes: BTreeMap<String, TouchLayerMode>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    layer_conditions: BTreeMap<String, TouchLayerCondition>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    assignments: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    active_layer: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    joystick_deadzone: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    joystick_sensitivity: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    joystick_style: Option<TouchJoystickStyle>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    button_events: BTreeMap<String, Vec<TouchButtonEvent>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    button_event_values: BTreeMap<String, Vec<String>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    button_styles: BTreeMap<String, TouchButtonStyle>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    button_labels: BTreeMap<String, String>,
}

/// One control's fixed-point position and, when resized, its fixed-point scale.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(from = "Stored", into = "Stored")]
struct Placement {
    position: [u16; 2],
    scale: Option<u16>,
}

/// Persisted form: `[x, y]` keeps the authored size and `[x, y, scale]` resizes the control.
#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum Stored {
    Scaled([u16; 3]),
    Placed([u16; 2]),
}

impl From<Stored> for Placement {
    fn from(stored: Stored) -> Self {
        match stored {
            Stored::Scaled([x, y, scale]) => Self {
                position: [x, y],
                scale: Some(scale),
            },
            Stored::Placed(position) => Self {
                position,
                scale: None,
            },
        }
    }
}

impl From<Placement> for Stored {
    fn from(placement: Placement) -> Self {
        let [x, y] = placement.position;
        match placement.scale {
            Some(scale) => Self::Scaled([x, y, scale]),
            None => Self::Placed([x, y]),
        }
    }
}

/// Whether a fixed-point scale lies within the player-selectable touch control range.
fn valid_scale(scale: u16) -> bool {
    let [lo, hi] = TOUCH_CONTROL_SCALE.map(|bound| (bound * SCALE_UNITS).round() as u16);
    (lo..=hi).contains(&scale)
}

impl TouchLayout {
    /// Reads a validated position as a fraction of travel after subtracting control size.
    pub fn position(&self, name: &str) -> Option<[f32; 2]> {
        self.placements
            .get(name)
            .map(|placement| placement.position.map(|v| f32::from(v) / UNITS))
    }
    /// The control's uniform size multiplier; unplaced and unresized controls keep `1`.
    pub fn scale(&self, name: &str) -> f32 {
        self.placements
            .get(name)
            .and_then(|placement| placement.scale)
            .map_or(1., |scale| f32::from(scale) / SCALE_UNITS)
    }
    /// Stores a finite, bounded position at the authored size.
    pub fn set(&mut self, name: &str, position: [f32; 2]) {
        self.set_scaled(name, position, 1.);
    }
    /// Stores a finite, bounded position and a scale within [`TOUCH_CONTROL_SCALE`]; the
    /// scale's travel fraction subtracts the scaled control size. Control identities are
    /// checked when loading settings.
    pub fn set_scaled(&mut self, name: &str, position: [f32; 2], scale: f32) {
        let scale = (scale * SCALE_UNITS).round();
        let scale = (scale != SCALE_UNITS).then_some(scale as u16);
        if position
            .into_iter()
            .all(|v| v.is_finite() && (0.0..=1.0).contains(&v))
            && scale.is_none_or(valid_scale)
        {
            self.placements.insert(
                name.to_owned(),
                Placement {
                    position: position.map(|v| (v * UNITS).round() as u16),
                    scale,
                },
            );
            self.sync_active_profile();
        }
    }
    /// Keeps only the placements whose names satisfy `keep`.
    pub fn retain(&mut self, mut keep: impl FnMut(&str) -> bool) {
        self.placements.retain(|name, _| keep(name));
        self.sync_active_profile();
    }

    /// Read-only authored text widgets, keyed by stable IDs.
    pub fn text_boxes(&self) -> &BTreeMap<String, TouchTextBox> {
        &self.text_boxes
    }

    /// Names of saved layouts in stable alphabetical order.
    pub fn profile_names(&self) -> Vec<String> {
        self.profiles.keys().cloned().collect()
    }

    /// Name of the currently active named layout, if any.
    pub fn active_profile(&self) -> Option<&str> {
        self.active_profile.as_deref()
    }

    /// Creates a snapshot of the current layout and makes it active.
    pub fn create_profile(&mut self, name: &str) -> bool {
        let name = name.trim();
        if !valid_profile_name(name)
            || self.profiles.contains_key(name)
            || self.profiles.len() >= MAX_TOUCH_LAYOUT_PROFILES
        {
            return false;
        }
        self.sync_active_profile();
        self.profiles.insert(
            name.to_owned(),
            TouchLayoutProfile {
                placements: self.placements.clone(),
                text_boxes: self.text_boxes.clone(),
                layers: self.layers.clone(),
                layer_modes: self.layer_modes.clone(),
                layer_conditions: self.layer_conditions.clone(),
                assignments: self.assignments.clone(),
                active_layer: self.active_layer.clone(),
                joystick_deadzone: self.joystick_deadzone,
                joystick_sensitivity: self.joystick_sensitivity,
                joystick_style: self.joystick_style,
                button_events: self.button_events.clone(),
                button_event_values: self.button_event_values.clone(),
                button_styles: self.button_styles.clone(),
                button_labels: self.button_labels.clone(),
            },
        );
        self.active_profile = Some(name.to_owned());
        true
    }

    /// Renames a saved layout profile without changing its contents or active selection.
    pub fn rename_profile(&mut self, current_name: &str, new_name: &str) -> bool {
        let new_name = new_name.trim();
        if current_name == new_name
            || !valid_profile_name(new_name)
            || self.profiles.contains_key(new_name)
        {
            return false;
        }
        self.sync_active_profile();
        let Some(profile) = self.profiles.remove(current_name) else {
            return false;
        };
        self.profiles.insert(new_name.to_owned(), profile);
        if self.active_profile.as_deref() == Some(current_name) {
            self.active_profile = Some(new_name.to_owned());
        }
        self.sync_active_profile();
        true
    }

    /// Saves current edits and activates a different named layout.
    pub fn switch_profile(&mut self, name: &str) -> bool {
        if self.active_profile() == Some(name) {
            return false;
        }
        self.sync_active_profile();
        let Some(target) = self.profiles.get(name).cloned() else {
            return false;
        };
        self.placements = target.placements;
        self.text_boxes = target.text_boxes;
        self.layers = target.layers;
        self.layer_modes = target.layer_modes;
        self.layer_conditions = target.layer_conditions;
        self.assignments = target.assignments;
        self.joystick_deadzone = target.joystick_deadzone;
        self.joystick_sensitivity = target.joystick_sensitivity;
        self.joystick_style = target.joystick_style;
        self.button_events = target.button_events;
        self.button_event_values = target.button_event_values;
        self.button_styles = target.button_styles;
        self.button_labels = target.button_labels;
        self.active_layer = target.active_layer;
        self.active_profile = Some(name.to_owned());
        true
    }

    /// Removes the active profile but leaves its layout as the unnamed default.
    pub fn delete_active_profile(&mut self) -> bool {
        let Some(active) = self.active_profile.take() else {
            return false;
        };
        self.profiles.remove(&active).is_some()
    }

    /// Renames the active profile without changing its contents.
    pub fn rename_active_profile(&mut self, name: &str) -> bool {
        let name = name.trim();
        let Some(active) = self.active_profile.clone() else {
            return false;
        };
        if !valid_profile_name(name) || (name != active && self.profiles.contains_key(name)) {
            return false;
        }
        if name == active {
            return false;
        }
        self.sync_active_profile();
        let Some(profile) = self.profiles.remove(&active) else {
            return false;
        };
        self.profiles.insert(name.to_owned(), profile);
        self.active_profile = Some(name.to_owned());
        true
    }

    /// Saved control layers and their visibility flags.
    pub fn layers(&self) -> &BTreeMap<String, bool> {
        &self.layers
    }
    /// Current display condition of a named layer; old saved layers default to Always.
    pub fn layer_mode(&self, name: &str) -> TouchLayerMode {
        self.layer_modes.get(name).copied().unwrap_or_default()
    }

    /// Cycles the active layer's display condition.
    pub fn cycle_active_layer_mode(&mut self) -> bool {
        let Some(active) = self.active_layer.clone() else {
            return false;
        };
        if !self.layers.contains_key(&active) {
            return false;
        }
        let next = self.layer_mode(&active).next();
        self.layer_modes.insert(active, next);
        self.sync_active_profile();
        true
    }

    /// Current Zalith-compatible visibility policy for a named layer.
    pub fn layer_condition(&self, name: &str) -> TouchLayerCondition {
        self.layer_conditions.get(name).copied().unwrap_or_default()
    }

    /// Toggles whether the active layer is hidden during physical mouse operation.
    pub fn toggle_active_layer_hide_when_mouse(&mut self) -> bool {
        let Some(active) = self.active_layer.clone() else {
            return false;
        };
        if !self.layers.contains_key(&active) {
            return false;
        }
        let mut condition = self.layer_condition(&active);
        condition.hide_when_mouse = !condition.hide_when_mouse;
        self.layer_conditions.insert(active, condition);
        self.sync_active_profile();
        true
    }

    /// Toggles whether the active layer is hidden during gamepad operation.
    pub fn toggle_active_layer_hide_when_gamepad(&mut self) -> bool {
        let Some(active) = self.active_layer.clone() else {
            return false;
        };
        if !self.layers.contains_key(&active) {
            return false;
        }
        let mut condition = self.layer_condition(&active);
        condition.hide_when_gamepad = !condition.hide_when_gamepad;
        self.layer_conditions.insert(active, condition);
        self.sync_active_profile();
        true
    }

    /// Cycles the active layer's game-scene visibility: Always, In-Game, In-Menu.
    pub fn cycle_active_layer_visibility(&mut self) -> bool {
        let Some(active) = self.active_layer.clone() else {
            return false;
        };
        if !self.layers.contains_key(&active) {
            return false;
        }
        let mut condition = self.layer_condition(&active);
        condition.visibility = condition.visibility.next();
        self.layer_conditions.insert(active, condition);
        self.sync_active_profile();
        true
    }

    /// Whether a layer is eligible in the current device-operation and game-scene states.
    pub fn layer_visible_in_state(
        &self,
        name: &str,
        operation: TouchLayerOperation,
        game_state: TouchGameState,
    ) -> bool {
        if !self.layers.get(name).copied().unwrap_or(false) {
            return false;
        }
        let condition = self.layer_condition(name);
        let operation_visible = match operation {
            TouchLayerOperation::Touch => true,
            TouchLayerOperation::PhysicalMouse => !condition.hide_when_mouse,
            TouchLayerOperation::Gamepad => !condition.hide_when_gamepad,
        };
        operation_visible && condition.visibility.matches(game_state)
    }

    /// Whether a layer is enabled by its manual visibility and current control mode.
    pub fn layer_visible_in_mode(&self, name: &str, mode: TouchControlMode) -> bool {
        self.layers.get(name).copied().unwrap_or(false) && self.layer_mode(name).matches(mode)
    }

    /// Layer selected for editor assignment and visibility operations.
    pub fn active_layer(&self) -> Option<&str> {
        self.active_layer.as_deref()
    }

    /// Creates a visible layer and selects it.
    pub fn create_layer(&mut self, name: &str) -> bool {
        let name = name.trim();
        if !valid_profile_name(name)
            || self.layers.contains_key(name)
            || self.layers.len() >= MAX_TOUCH_CONTROL_LAYERS
        {
            return false;
        }
        self.layers.insert(name.to_owned(), true);
        self.layer_modes
            .insert(name.to_owned(), TouchLayerMode::Always);
        self.active_layer = Some(name.to_owned());
        self.sync_active_profile();
        true
    }

    /// Renames the active layer while preserving visibility, mode and control assignments.
    pub fn rename_active_layer(&mut self, name: &str) -> bool {
        let name = name.trim();
        let Some(active) = self.active_layer.clone() else {
            return false;
        };
        if !valid_profile_name(name) || (name != active && self.layers.contains_key(name)) {
            return false;
        }
        if name == active {
            return false;
        }
        let Some(visible) = self.layers.remove(&active) else {
            return false;
        };
        self.layers.insert(name.to_owned(), visible);
        if let Some(mode) = self.layer_modes.remove(&active) {
            self.layer_modes.insert(name.to_owned(), mode);
        }
        if let Some(condition) = self.layer_conditions.remove(&active) {
            self.layer_conditions.insert(name.to_owned(), condition);
        }
        for assigned in self.assignments.values_mut() {
            if assigned == &active {
                *assigned = name.to_owned();
            }
        }
        self.active_layer = Some(name.to_owned());
        self.sync_active_profile();
        true
    }

    /// Selects an existing layer.
    pub fn select_layer(&mut self, name: &str) -> bool {
        if !self.layers.contains_key(name) || self.active_layer() == Some(name) {
            return false;
        }
        self.active_layer = Some(name.to_owned());
        self.sync_active_profile();
        true
    }

    /// Toggles visibility of the active layer.
    pub fn toggle_active_layer_visibility(&mut self) -> bool {
        let Some(active) = self.active_layer.clone() else {
            return false;
        };
        let Some(visible) = self.layers.get_mut(&active) else {
            return false;
        };
        *visible = !*visible;
        self.sync_active_profile();
        true
    }

    /// Sets manual visibility for a named layer.
    pub fn set_layer_visibility(&mut self, name: &str, visible: bool) -> bool {
        let Some(current) = self.layers.get_mut(name) else {
            return false;
        };
        if *current == visible {
            return false;
        }
        *current = visible;
        self.sync_active_profile();
        true
    }

    /// Toggles manual visibility for a named layer.
    pub fn toggle_layer_visibility(&mut self, name: &str) -> bool {
        let Some(current) = self.layers.get_mut(name) else {
            return false;
        };
        *current = !*current;
        self.sync_active_profile();
        true
    }

    /// Assigns a placement identity to the active layer.
    pub fn assign_to_active_layer(&mut self, control: &str) -> bool {
        if control.is_empty() || control.len() > 96 {
            return false;
        }
        let Some(active) = self.active_layer.clone() else {
            return false;
        };
        if !self.layers.contains_key(&active) || self.assignments.get(control) == Some(&active) {
            return false;
        }
        self.assignments.insert(control.to_owned(), active);
        self.sync_active_profile();
        true
    }

    /// Returns one control to the always-visible base layer.
    pub fn unassign_control_from_layer(&mut self, control: &str) -> bool {
        if self.assignments.remove(control).is_none() {
            return false;
        }
        self.sync_active_profile();
        true
    }

    /// Deletes the active layer and returns its controls to the always-visible base layer.
    pub fn delete_active_layer(&mut self) -> bool {
        let Some(active) = self.active_layer.take() else {
            return false;
        };
        if self.layers.remove(&active).is_none() {
            return false;
        }
        self.assignments.retain(|_, layer| layer != &active);
        self.layer_modes.remove(&active);
        self.layer_conditions.remove(&active);
        self.sync_active_profile();
        true
    }

    /// Layer assigned to a control placement identity.
    pub fn assigned_layer(&self, control: &str) -> Option<&str> {
        self.assignments.get(control).map(String::as_str)
    }

    /// Per-button released/pressed appearance. Unconfigured controls use the default style.
    pub fn button_style(&self, control: &str) -> TouchButtonStyle {
        self.button_styles.get(control).copied().unwrap_or_default()
    }

    /// Read-only button appearance definitions keyed by placement identity.
    pub fn button_styles(&self) -> &BTreeMap<String, TouchButtonStyle> {
        &self.button_styles
    }

    /// Stores validated independent released and pressed button appearance.
    pub fn set_button_style(&mut self, control: &str, style: TouchButtonStyle) -> bool {
        if control.is_empty() || control.len() > 96 || !valid_button_style(style) {
            return false;
        }
        if self.button_style(control) == style {
            return false;
        }
        self.button_styles.insert(control.to_owned(), style);
        self.sync_active_profile();
        true
    }

    /// Optional authored label override for a button placement.
    pub fn button_label(&self, control: &str) -> Option<&str> {
        self.button_labels.get(control).map(String::as_str)
    }

    /// Sets a button label override; an empty string intentionally hides the label.
    pub fn set_button_label(&mut self, control: &str, label: &str) -> bool {
        if control.is_empty()
            || control.len() > 96
            || label.len() > 96
            || label.chars().any(char::is_control)
        {
            return false;
        }
        if self
            .button_labels
            .get(control)
            .is_some_and(|saved| saved == label)
        {
            return false;
        }
        self.button_labels
            .insert(control.to_owned(), label.to_owned());
        self.sync_active_profile();
        true
    }

    /// Ordered tap actions configured for a placement identity.
    pub fn button_events(&self, control: &str) -> &[TouchButtonEvent] {
        self.button_events.get(control).map_or(&[], Vec::as_slice)
    }

    /// Appends one event to a bounded ordered tap sequence.
    pub fn add_button_event(&mut self, control: &str, event: TouchButtonEvent) -> bool {
        if control.is_empty() || control.len() > 96 {
            return false;
        }
        let events = self.button_events.entry(control.to_owned()).or_default();
        if events.len() >= MAX_TOUCH_BUTTON_EVENTS {
            return false;
        }
        events.push(event);
        let event_count = events.len();
        self.button_event_values
            .entry(control.to_owned())
            .or_default()
            .resize(event_count, String::new());
        self.sync_active_profile();
        true
    }

    /// Value associated with a payload-bearing event in an ordered tap sequence.
    pub fn button_event_value(&self, control: &str, index: usize) -> &str {
        self.button_event_values
            .get(control)
            .and_then(|values| values.get(index))
            .map(String::as_str)
            .unwrap_or("")
    }

    /// Stores a bounded payload for a payload-bearing event.
    pub fn set_button_event_value(&mut self, control: &str, index: usize, value: &str) -> bool {
        if value.len() > 256 || value.chars().any(char::is_control) {
            return false;
        }
        let Some(event_count) = self.button_events.get(control).map(Vec::len) else {
            return false;
        };
        if index >= event_count {
            return false;
        }
        let values = self
            .button_event_values
            .entry(control.to_owned())
            .or_default();
        values.resize(event_count, String::new());
        if values[index] == value {
            return false;
        }
        values[index] = value.to_owned();
        self.sync_active_profile();
        true
    }

    /// Removes one event from a sequence by its zero-based position.
    pub fn remove_button_event(&mut self, control: &str, index: usize) -> bool {
        let empty = {
            let Some(events) = self.button_events.get_mut(control) else {
                return false;
            };
            if index >= events.len() {
                return false;
            }
            events.remove(index);
            events.is_empty()
        };
        if let Some(values) = self.button_event_values.get_mut(control) {
            if index < values.len() {
                values.remove(index);
            }
            if empty {
                self.button_event_values.remove(control);
            }
        }
        if empty {
            self.button_events.remove(control);
        }
        self.sync_active_profile();
        true
    }

    /// Removes the final event from a sequence for backwards-compatible callers.
    pub fn remove_last_button_event(&mut self, control: &str) -> bool {
        let Some(index) = self
            .button_events
            .get(control)
            .map(|events| events.len().saturating_sub(1))
        else {
            return false;
        };
        self.remove_button_event(control, index)
    }

    /// Reorders one event without changing the relative order of the others.
    pub fn move_button_event(&mut self, control: &str, from: usize, to: usize) -> bool {
        let Some(events) = self.button_events.get_mut(control) else {
            return false;
        };
        if from >= events.len() || to >= events.len() || from == to {
            return false;
        }
        let event = events.remove(from);
        events.insert(to, event);
        let event_count = events.len();
        let values = self
            .button_event_values
            .entry(control.to_owned())
            .or_default();
        values.resize(event_count, String::new());
        let value = values.remove(from);
        values.insert(to, value);
        self.sync_active_profile();
        true
    }

    /// Joystick deadzone and sensitivity as normalized fractions.
    pub fn joystick_settings(&self) -> (f32, f32) {
        (
            f32::from(self.joystick_deadzone.unwrap_or(0)) / 100.0,
            f32::from(self.joystick_sensitivity.unwrap_or(100)) / 100.0,
        )
    }

    /// Changes the radial deadzone in five-point steps, bounded to 50 percent.
    pub fn adjust_joystick_deadzone(&mut self, delta: i8) {
        let current = i16::from(self.joystick_deadzone.unwrap_or(0));
        self.joystick_deadzone = Some((current + i16::from(delta) * 5).clamp(0, 50) as u8);
        self.sync_active_profile();
    }

    /// Current independent joystick appearance, defaulting to the native style.
    pub fn joystick_style(&self) -> TouchJoystickStyle {
        self.joystick_style.unwrap_or_default()
    }

    /// Stores a validated independent joystick appearance.
    pub fn set_joystick_style(&mut self, style: TouchJoystickStyle) -> bool {
        if !valid_joystick_style(style) || self.joystick_style() == style {
            return false;
        }
        self.joystick_style = Some(style);
        self.sync_active_profile();
        true
    }

    /// Changes joystick output sensitivity in five-point steps, bounded to 25–200 percent.
    pub fn adjust_joystick_sensitivity(&mut self, delta: i8) {
        let current = i16::from(self.joystick_sensitivity.unwrap_or(100));
        self.joystick_sensitivity = Some((current + i16::from(delta) * 5).clamp(25, 200) as u8);
        self.sync_active_profile();
    }

    /// Restores native joystick response.
    pub fn reset_joystick_settings(&mut self) {
        self.joystick_deadzone = None;
        self.joystick_sensitivity = None;
        self.joystick_style = None;
        self.sync_active_profile();
    }

    fn sync_active_profile(&mut self) {
        if let Some(active) = self.active_profile.clone() {
            self.profiles.insert(
                active,
                TouchLayoutProfile {
                    placements: self.placements.clone(),
                    text_boxes: self.text_boxes.clone(),
                    layers: self.layers.clone(),
                    layer_modes: self.layer_modes.clone(),
                    layer_conditions: self.layer_conditions.clone(),
                    assignments: self.assignments.clone(),
                    active_layer: self.active_layer.clone(),
                    joystick_deadzone: self.joystick_deadzone,
                    joystick_sensitivity: self.joystick_sensitivity,
                    joystick_style: self.joystick_style,
                    button_events: self.button_events.clone(),
                    button_event_values: self.button_event_values.clone(),
                    button_styles: self.button_styles.clone(),
                    button_labels: self.button_labels.clone(),
                },
            );
        }
    }

    /// Adds or replaces a text widget after validating its ID and bounded style.
    pub fn set_text_box(&mut self, id: &str, widget: TouchTextBox) -> bool {
        if !valid_text_box_id(id)
            || widget.label.trim().is_empty()
            || widget.label.len() > 96
            || !(8..=512).contains(&widget.width)
            || !(8..=256).contains(&widget.height)
            || !(6..=48).contains(&widget.font_size)
            || (!self.text_boxes.contains_key(id) && self.text_boxes.len() >= MAX_TEXT_BOXES)
        {
            return false;
        }
        if self.text_boxes.get(id) == Some(&widget) {
            return false;
        }
        self.text_boxes.insert(id.to_owned(), widget);
        self.sync_active_profile();
        true
    }

    /// Removes a text widget and its saved placement.
    pub fn remove_text_box(&mut self, id: &str) -> bool {
        let removed = self.text_boxes.remove(id).is_some();
        self.placements.remove(&text_box_placement_name(id));
        if removed {
            self.sync_active_profile();
        }
        removed
    }
    /// Removes obsolete control identities and malformed fixed-point coordinates, and resets
    /// out-of-range scales to the authored size. Mod button placements are kept by name,
    /// bounded, whether or not their mod is loaded.
    pub(super) fn validate(&mut self) {
        if let Some(position) = self.placements.remove("emote") {
            self.placements
                .entry("utilities".into())
                .or_insert(position);
        }
        let document: serde_json::Value =
            serde_json::from_slice(assets::TOUCH_LAYOUT).expect("built-in touch layout parses");
        let mut names = std::collections::BTreeSet::new();
        control_names(&document, &mut names);
        self.text_boxes
            .retain(|id, widget| valid_text_box(id, widget));
        self.profiles.retain(|name, profile| {
            valid_profile_name(name)
                && profile
                    .text_boxes
                    .iter()
                    .all(|(id, widget)| valid_text_box(id, widget))
                && profile.layers.len() <= MAX_TOUCH_CONTROL_LAYERS
                && profile.layers.keys().all(|layer| valid_profile_name(layer))
                && profile
                    .layer_modes
                    .keys()
                    .all(|layer| profile.layers.contains_key(layer))
                && profile
                    .layer_conditions
                    .keys()
                    .all(|layer| profile.layers.contains_key(layer))
                && profile.assignments.iter().all(|(control, layer)| {
                    !control.is_empty() && control.len() <= 96 && profile.layers.contains_key(layer)
                })
                && profile
                    .active_layer
                    .as_ref()
                    .is_none_or(|layer| profile.layers.contains_key(layer))
                && profile.joystick_deadzone.is_none_or(|value| value <= 50)
                && profile
                    .joystick_sensitivity
                    .is_none_or(|value| (25..=200).contains(&value))
                && profile.joystick_style.is_none_or(valid_joystick_style)
                && profile.button_styles.iter().all(|(control, style)| {
                    !control.is_empty() && control.len() <= 96 && valid_button_style(*style)
                })
                && profile.button_labels.iter().all(|(control, label)| {
                    !control.is_empty()
                        && control.len() <= 96
                        && label.len() <= 96
                        && !label.chars().any(char::is_control)
                })
                && profile.button_events.iter().all(|(control, events)| {
                    !control.is_empty()
                        && control.len() <= 96
                        && events.len() <= MAX_TOUCH_BUTTON_EVENTS
                })
        });
        self.button_styles.retain(|control, style| {
            !control.is_empty() && control.len() <= 96 && valid_button_style(*style)
        });
        self.button_labels.retain(|control, label| {
            !control.is_empty()
                && control.len() <= 96
                && label.len() <= 96
                && !label.chars().any(char::is_control)
        });
        self.layers.retain(|name, _| valid_profile_name(name));
        self.layer_modes
            .retain(|name, _| self.layers.contains_key(name));
        self.layer_conditions
            .retain(|name, _| self.layers.contains_key(name));
        if self.profiles.len() > MAX_TOUCH_LAYOUT_PROFILES {
            let keep: std::collections::BTreeSet<_> = self
                .profiles
                .keys()
                .take(MAX_TOUCH_LAYOUT_PROFILES)
                .cloned()
                .collect();
            self.profiles.retain(|name, _| keep.contains(name));
        }
        if self.layers.len() > MAX_TOUCH_CONTROL_LAYERS {
            let keep: std::collections::BTreeSet<_> = self
                .layers
                .keys()
                .take(MAX_TOUCH_CONTROL_LAYERS)
                .cloned()
                .collect();
            self.layers.retain(|name, _| keep.contains(name));
        }
        self.assignments.retain(|control, layer| {
            !control.is_empty() && control.len() <= 96 && self.layers.contains_key(layer)
        });
        if self
            .active_layer
            .as_ref()
            .is_some_and(|name| !self.layers.contains_key(name))
        {
            self.active_layer = None;
        }
        self.joystick_deadzone = self.joystick_deadzone.filter(|value| *value <= 50);
        self.joystick_sensitivity = self
            .joystick_sensitivity
            .filter(|value| (25..=200).contains(value));
        self.joystick_style = self
            .joystick_style
            .filter(|style| valid_joystick_style(*style));
        self.button_events.retain(|control, events| {
            !control.is_empty() && control.len() <= 96 && events.len() <= MAX_TOUCH_BUTTON_EVENTS
        });
        self.button_event_values.retain(|control, values| {
            self.button_events.get(control).is_some_and(|events| {
                values.len() <= events.len()
                    && values
                        .iter()
                        .all(|value| value.len() <= 256 && !value.chars().any(char::is_control))
            })
        });
        if self
            .active_profile
            .as_ref()
            .is_some_and(|name| !self.profiles.contains_key(name))
        {
            self.active_profile = None;
        }
        let text_box_ids: std::collections::BTreeSet<_> =
            self.text_boxes.keys().map(String::as_str).collect();
        let mut mods = 0;
        self.placements.retain(|name, placement| {
            let known = if ui::mod_touch::is_placement_name(name) {
                mods += 1;
                mods <= MAX_MOD_PLACEMENTS
            } else {
                name != "look"
                    && (names.contains(name.as_str())
                        || is_custom_placement_name(name)
                        || name
                            .strip_prefix("textbox_")
                            .is_some_and(|id| text_box_ids.contains(id)))
            };
            placement.scale = placement
                .scale
                .filter(|&scale| valid_scale(scale) && f32::from(scale) != SCALE_UNITS);
            known && placement.position.iter().all(|v| f32::from(*v) <= UNITS)
        });
    }
}
/// Derives identities from the authored control actions rather than maintaining a second registry.
fn control_names<'a>(
    value: &'a serde_json::Value,
    names: &mut std::collections::BTreeSet<&'a str>,
) {
    match value {
        serde_json::Value::String(text) => {
            if let Some(name) = text
                .strip_prefix("cinnabar.touch.")
                .filter(|name| !name.is_empty())
            {
                names.insert(name);
            }
        }
        serde_json::Value::Array(values) => {
            for value in values {
                control_names(value, names);
            }
        }
        serde_json::Value::Object(values) => {
            for value in values.values() {
                control_names(value, names);
            }
        }
        _ => {}
    }
}

impl SettingsOptions {
    /// Sets or removes one player-created touch button. Zero removes the slot; positive
    /// values use the physical key/mouse choice table. Slots are stable and may be sparse.
    pub fn set_custom_touch_button(&mut self, slot: usize, value: i32) -> bool {
        if slot >= MAX_CUSTOM_TOUCH_BUTTONS || !(0..=67).contains(&value) {
            return false;
        }
        let key = format!("custom_touch_button_{slot}");
        if value == 0 {
            self.values.remove(&key).is_some()
        } else {
            self.values.insert(key, value) != Some(value)
        }
    }

    /// Enabled player-created buttons, in stable slot order. The original eight registered
    /// settings remain readable for backwards compatibility; new slots are stored sparsely.
    pub fn custom_touch_buttons(&self) -> Vec<CustomTouchButton> {
        use super::SettingId;
        let legacy = [
            SettingId::TouchButton1Key,
            SettingId::TouchButton2Key,
            SettingId::TouchButton3Key,
            SettingId::TouchButton4Key,
            SettingId::TouchButton5Key,
            SettingId::TouchButton6Key,
            SettingId::TouchButton7Key,
            SettingId::TouchButton8Key,
        ];
        let mut configured = std::collections::BTreeMap::new();
        for (slot, setting) in legacy.into_iter().enumerate() {
            let value = self.value(setting);
            if value != 0 {
                configured.insert(slot, value);
            }
        }
        for (key, value) in &self.values {
            if let Some(slot) = key
                .strip_prefix("custom_touch_button_")
                .and_then(|slot| slot.parse::<usize>().ok())
                .filter(|slot| *slot < MAX_CUSTOM_TOUCH_BUTTONS)
            {
                if *value == 0 {
                    configured.remove(&slot);
                } else {
                    configured.insert(slot, *value);
                }
            }
        }
        configured
            .into_iter()
            .filter_map(|(slot, value)| {
                let (control, label) = custom_touch_control(value)?;
                Some(CustomTouchButton {
                    slot,
                    hit_id: semantic_input::touch::custom_button(slot)?,
                    control,
                    label,
                })
            })
            .collect()
    }

    /// The saved layout used by both touch rendering and input regions.
    pub fn touch_layout(&self) -> &TouchLayout {
        &self.touch_layout
    }
    /// Replaces a completed layout draft; callers persist only after Save.
    pub fn set_touch_layout(&mut self, mut layout: TouchLayout) {
        layout.validate();
        self.touch_layout = layout;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn authored_text_boxes_round_trip_with_legacy_flat_placements() {
        let mut layout = TouchLayout::default();
        layout.set("jump", [0.25, 0.5]);
        assert!(layout.set_text_box(
            "status",
            TouchTextBox {
                label: "CPS: 12".into(),
                width: 112,
                height: 30,
                font_size: 16,
                foreground: [240, 245, 255, 255],
                background: [12, 18, 28, 190],
            }
        ));
        layout.set("textbox_status", [0.4, 0.7]);
        let mut options = SettingsOptions::default();
        options.set_touch_layout(layout);
        let decoded = SettingsOptions::decode(&serde_json::to_vec(&options).unwrap()).unwrap();
        assert_eq!(decoded.touch_layout().position("jump"), Some([0.25, 0.5]));
        assert_eq!(
            decoded.touch_layout().position("textbox_status"),
            Some([0.4, 0.7])
        );
        assert_eq!(
            decoded.touch_layout().text_boxes()["status"].label,
            "CPS: 12"
        );
    }

    #[test]
    fn authored_text_boxes_reject_invalid_definitions_and_remove_placements() {
        let mut layout = TouchLayout::default();
        assert!(!layout.set_text_box("../bad", TouchTextBox::default()));
        assert!(!layout.set_text_box(
            "empty",
            TouchTextBox {
                label: " ".into(),
                ..Default::default()
            }
        ));
        assert!(!layout.set_text_box(
            "huge",
            TouchTextBox {
                width: u16::MAX,
                ..Default::default()
            }
        ));
        assert!(layout.set_text_box("status", TouchTextBox::default()));
        layout.set("textbox_status", [0.5, 0.5]);
        assert!(layout.remove_text_box("status"));
        assert_eq!(layout.position("textbox_status"), None);
    }

    #[test]
    fn named_layout_profiles_preserve_edits_across_switch_rename_delete_and_reload() {
        let mut layout = TouchLayout::default();
        layout.set("jump", [0.2, 0.3]);
        assert!(layout.create_profile("Combat"));
        layout.set("jump", [0.8, 0.7]);
        assert!(layout.create_profile("Builder"));
        assert!(layout.switch_profile("Combat"));
        assert_eq!(layout.position("jump"), Some([0.8, 0.7]));
        layout.set("jump", [0.4, 0.5]);
        assert!(layout.switch_profile("Builder"));
        assert_eq!(layout.position("jump"), Some([0.8, 0.7]));
        assert!(layout.switch_profile("Combat"));
        assert_eq!(layout.position("jump"), Some([0.4, 0.5]));
        assert!(layout.rename_active_profile("PvP"));
        let decoded =
            serde_json::from_slice::<TouchLayout>(&serde_json::to_vec(&layout).unwrap()).unwrap();
        assert_eq!(decoded.active_profile(), Some("PvP"));
        assert_eq!(decoded.profile_names(), vec!["Builder", "PvP"]);
        assert!(layout.delete_active_profile());
        assert_eq!(layout.active_profile(), None);
        assert_eq!(layout.profile_names(), vec!["Builder"]);
    }

    #[test]
    fn named_layout_profiles_reject_invalid_duplicate_and_excessive_names() {
        let mut layout = TouchLayout::default();
        assert!(!layout.create_profile("../bad"));
        assert!(!layout.create_profile(""));
        assert!(layout.create_profile("Default"));
        assert!(!layout.create_profile("Default"));
        assert!(!layout.rename_active_profile("../bad"));
    }

    #[test]
    fn layers_assign_controls_toggle_visibility_and_survive_profile_switches() {
        let mut layout = TouchLayout::default();
        assert!(layout.create_layer("Vehicle"));
        assert!(layout.assign_to_active_layer("jump"));
        assert_eq!(layout.assigned_layer("jump"), Some("Vehicle"));
        assert!(layout.unassign_control_from_layer("jump"));
        assert_eq!(layout.assigned_layer("jump"), None);
        assert!(layout.assign_to_active_layer("jump"));
        assert!(layout.create_profile("Driving"));
        assert!(layout.toggle_active_layer_visibility());
        assert_eq!(layout.layers()["Vehicle"], false);
        assert!(layout.create_profile("Combat"));
        assert!(layout.create_layer("CombatLayer"));
        assert!(layout.assign_to_active_layer("attack"));
        assert!(layout.switch_profile("Driving"));
        assert_eq!(layout.assigned_layer("jump"), Some("Vehicle"));
        assert_eq!(layout.layers()["Vehicle"], false);
        assert_eq!(layout.assigned_layer("attack"), None);
        assert!(layout.delete_active_layer());
        assert_eq!(layout.assigned_layer("jump"), None);
    }

    #[test]
    fn selecting_a_layer_is_saved_in_the_active_profile() {
        let mut layout = TouchLayout::default();
        assert!(layout.create_layer("Vehicle"));
        assert!(layout.create_layer("Combat"));
        assert!(layout.select_layer("Vehicle"));
        assert!(layout.create_profile("Profile"));
        assert!(layout.select_layer("Combat"));
        assert!(layout.create_profile("Other"));
        assert!(layout.switch_profile("Profile"));
        assert_eq!(layout.active_layer(), Some("Vehicle"));
    }

    #[test]
    fn joystick_settings_are_bounded_and_profile_specific() {
        let mut layout = TouchLayout::default();
        layout.adjust_joystick_deadzone(20);
        layout.adjust_joystick_sensitivity(10);
        assert_eq!(layout.joystick_settings(), (0.5, 1.5));
        assert!(layout.create_profile("Precision"));
        assert!(layout.create_profile("Normal"));
        layout.adjust_joystick_deadzone(-20);
        layout.adjust_joystick_sensitivity(-30);
        assert_eq!(layout.joystick_settings(), (0.0, 0.25));
        assert!(layout.switch_profile("Precision"));
        assert_eq!(layout.joystick_settings(), (0.5, 1.5));
        layout.adjust_joystick_deadzone(20);
        assert_eq!(layout.joystick_settings(), (0.5, 1.5));
        layout.reset_joystick_settings();
        assert_eq!(layout.joystick_settings(), (0.0, 1.0));
    }

    #[test]
    fn touch_button_event_sequences_keep_order_and_roundtrip_per_profile() {
        let mut layout = TouchLayout::default();
        assert!(layout.add_button_event("custom_0", TouchButtonEvent::ToggleUtilities));
        assert!(layout.add_button_event("custom_0", TouchButtonEvent::OpenChat));
        assert_eq!(
            layout.button_events("custom_0"),
            [
                TouchButtonEvent::ToggleUtilities,
                TouchButtonEvent::OpenChat
            ]
        );
        assert!(layout.create_profile("Chat"));
        assert!(layout.create_profile("Pause"));
        assert!(layout.add_button_event("custom_0", TouchButtonEvent::OpenPause));
        assert!(layout.switch_profile("Chat"));
        assert_eq!(
            layout.button_events("custom_0"),
            [
                TouchButtonEvent::ToggleUtilities,
                TouchButtonEvent::OpenChat
            ]
        );
        let decoded =
            serde_json::from_slice::<TouchLayout>(&serde_json::to_vec(&layout).unwrap()).unwrap();
        assert_eq!(
            decoded.button_events("custom_0"),
            layout.button_events("custom_0")
        );
        assert!(layout.remove_last_button_event("custom_0"));
        assert_eq!(layout.button_events("custom_0").len(), 1);
    }

    #[test]
    fn custom_touch_buttons_support_sparse_slots_beyond_the_original_eight() {
        let mut options = SettingsOptions::default();
        assert!(options.set_custom_touch_button(8, 5));
        assert!(options.set_custom_touch_button(127, 33));
        assert_eq!(
            options
                .custom_touch_buttons()
                .iter()
                .map(|button| button.slot)
                .collect::<Vec<_>>(),
            vec![8, 127]
        );
        assert!(options.set_custom_touch_button(8, 0));
        assert_eq!(
            options
                .custom_touch_buttons()
                .iter()
                .map(|button| button.slot)
                .collect::<Vec<_>>(),
            vec![127]
        );
        let decoded = SettingsOptions::decode(&serde_json::to_vec(&options).unwrap()).unwrap();
        assert_eq!(decoded.custom_touch_buttons()[0].slot, 127);
    }

    #[test]
    fn emote_button_placement_migrates_to_the_utility_trigger() {
        let options =
            SettingsOptions::decode(br#"{"touch_layout":{"emote":[1234,7500]}}"#).unwrap();
        assert_eq!(
            options.touch_layout().position("utilities"),
            Some([0.1234, 0.75])
        );
        assert_eq!(options.touch_layout().position("emote"), None);
        let both = SettingsOptions::decode(
            br#"{"touch_layout":{"emote":[1234,7500],"utilities":[2500,5000]}}"#,
        )
        .unwrap();
        assert_eq!(both.touch_layout().position("utilities"), Some([0.25, 0.5]));
    }

    #[test]
    fn positions_round_trip_and_reject_stale_or_invalid_controls() {
        let mut options = SettingsOptions::default();
        let mut layout = TouchLayout::default();
        layout.set("jump", [0.1234, 0.75]);
        layout.set("look", [0.5, 0.5]);
        layout.set("old-control", [0.5, 0.5]);
        layout.set("chat", [f32::NAN, 0.]);
        options.set_touch_layout(layout);
        let decoded = SettingsOptions::decode(&serde_json::to_vec(&options).unwrap()).unwrap();
        assert_eq!(
            decoded.touch_layout().position("jump"),
            Some([0.1234, 0.75])
        );
        for name in ["look", "old-control", "chat"] {
            assert_eq!(decoded.touch_layout().position(name), None);
        }
        let old = SettingsOptions::decode(b"{}").unwrap();
        assert_eq!(old.touch_layout(), &TouchLayout::default());
        let corrupt = SettingsOptions::decode(br#"{"touch_layout":{"jump":[65535,4]}}"#).unwrap();
        assert_eq!(corrupt.touch_layout().position("jump"), None);
    }

    /// Resized controls round-trip their scale, while older two-value placements, unit scales
    /// and out-of-range scales keep the authored size.
    #[test]
    fn scales_round_trip_beside_legacy_positions() {
        let mut layout = TouchLayout::default();
        layout.set_scaled("jump", [0.25, 0.5], 1.75);
        layout.set_scaled("sneak", [0.25, 0.5], 1.);
        layout.set_scaled("sprint", [0.25, 0.5], 100.);
        let mut options = SettingsOptions::default();
        options.set_touch_layout(layout);
        let encoded = serde_json::to_value(&options).unwrap();
        assert_eq!(
            encoded["touch_layout"]["jump"],
            serde_json::json!([2500, 5000, 1750])
        );
        assert_eq!(
            encoded["touch_layout"]["sneak"],
            serde_json::json!([2500, 5000])
        );
        let decoded = SettingsOptions::decode(&serde_json::to_vec(&options).unwrap()).unwrap();
        let layout = decoded.touch_layout();
        assert_eq!(layout.position("jump"), Some([0.25, 0.5]));
        assert_eq!(layout.scale("jump"), 1.75);
        assert_eq!(layout.scale("sneak"), 1.);
        assert_eq!(layout.position("sprint"), None);
        let stored = SettingsOptions::decode(
            br#"{"touch_layout":{"jump":[2500,5000],"chat":[1,2,9000],"menu":[1,2,1000]}}"#,
        )
        .unwrap();
        let layout = stored.touch_layout();
        assert_eq!(layout.scale("jump"), 1.);
        assert_eq!(layout.position("chat"), Some([0.0001, 0.0002]));
        assert_eq!(layout.scale("chat"), 1.);
        assert_eq!(layout.scale("menu"), 1.);
        assert_eq!(
            serde_json::to_value(layout).unwrap()["menu"],
            serde_json::json!([1, 2])
        );
    }

    /// Mod button placements persist by id while their mod is unloaded, within a bound.
    #[test]
    fn mod_button_placements_persist_by_name_and_are_bounded() {
        let mut layout = TouchLayout::default();
        layout.set("mod-client-menu", [0.25, 0.5]);
        layout.set("mod-Bad", [0.25, 0.5]);
        for index in 0..MAX_MOD_PLACEMENTS {
            layout.set(&format!("mod-x{index:03}"), [0.5, 0.5]);
        }
        let mut options = SettingsOptions::default();
        options.set_touch_layout(layout);
        let decoded = SettingsOptions::decode(&serde_json::to_vec(&options).unwrap()).unwrap();
        let layout = decoded.touch_layout();
        assert_eq!(layout.position("mod-client-menu"), Some([0.25, 0.5]));
        assert_eq!(layout.position("mod-Bad"), None);
        assert_eq!(layout.position("mod-x000"), Some([0.5, 0.5]));
        assert_eq!(
            layout.position(&format!("mod-x{:03}", MAX_MOD_PLACEMENTS - 1)),
            None
        );
    }

    #[test]
    fn custom_button_placements_survive_settings_round_trip() {
        let mut layout = TouchLayout::default();
        layout.set("custom_0", [0.31, 0.62]);
        layout.set_scaled("custom_1", [0.7, 0.2], 1.5);
        layout.set("custom_99", [0.5, 0.5]);
        let mut options = SettingsOptions::default();
        options.set_touch_layout(layout);
        let decoded = SettingsOptions::decode(&serde_json::to_vec(&options).unwrap()).unwrap();
        assert_eq!(
            decoded.touch_layout().position("custom_0"),
            Some([0.31, 0.62])
        );
        assert_eq!(
            decoded.touch_layout().position("custom_1"),
            Some([0.7, 0.2])
        );
        assert_eq!(decoded.touch_layout().scale("custom_1"), 1.5);
        assert_eq!(decoded.touch_layout().position("custom_99"), None);
    }
    #[test]
    fn layout_profiles_layers_and_event_sequences_preserve_their_full_supported_capacity() {
        let mut layout = TouchLayout::default();
        for index in 0..MAX_TOUCH_CONTROL_LAYERS {
            assert!(layout.create_layer(&format!("Layer {index}")));
        }
        for index in 0..MAX_TOUCH_BUTTON_EVENTS {
            assert!(
                layout.add_button_event("jump", TouchButtonEvent::from_index((index % 7) as u8),)
            );
        }
        for index in 0..MAX_TOUCH_LAYOUT_PROFILES {
            assert!(layout.create_profile(&format!("Layout {index}")));
        }
        let mut options = SettingsOptions::default();
        options.set_touch_layout(layout);
        let decoded = SettingsOptions::decode(&serde_json::to_vec(&options).unwrap()).unwrap();
        let restored = decoded.touch_layout();
        assert_eq!(restored.profile_names().len(), MAX_TOUCH_LAYOUT_PROFILES);
        assert_eq!(restored.layers().len(), MAX_TOUCH_CONTROL_LAYERS);
        assert_eq!(
            restored.button_events("jump").len(),
            MAX_TOUCH_BUTTON_EVENTS
        );
    }

    #[test]
    fn button_event_sequences_support_removal_and_reordering_by_position() {
        let mut layout = TouchLayout::default();
        let events = [
            TouchButtonEvent::OpenChat,
            TouchButtonEvent::OpenPause,
            TouchButtonEvent::OpenEmotes,
        ];
        for event in events {
            assert!(layout.add_button_event("jump", event));
        }
        assert!(layout.move_button_event("jump", 2, 0));
        assert_eq!(
            layout.button_events("jump"),
            [events[2], events[0], events[1]]
        );
        assert!(layout.remove_button_event("jump", 1));
        assert_eq!(layout.button_events("jump"), [events[2], events[1]]);
        assert!(!layout.move_button_event("jump", 8, 0));
        assert!(!layout.remove_button_event("jump", 8));
    }

    #[test]
    fn event_picker_includes_payload_bearing_zalith_actions() {
        assert_eq!(TouchButtonEvent::from_index(7), TouchButtonEvent::ScrollUp);
        assert_eq!(
            TouchButtonEvent::from_index(8),
            TouchButtonEvent::ScrollDown
        );
        assert_eq!(TouchButtonEvent::from_index(9), TouchButtonEvent::Key);
        assert_eq!(TouchButtonEvent::from_index(14), TouchButtonEvent::SendText);
        assert_eq!(
            TouchButtonEvent::from_index(15),
            TouchButtonEvent::ToggleUtilities
        );
        assert!(TouchButtonEvent::from_index(9).requires_value());
        assert!(!TouchButtonEvent::from_index(7).requires_value());
    }

    #[test]
    fn layer_modes_filter_visibility_and_persist_per_profile() {
        let mut layout = TouchLayout::default();
        assert!(layout.create_layer("Touch HUD"));
        assert!(layout.layer_visible_in_mode("Touch HUD", TouchControlMode::Touch));
        assert!(layout.cycle_active_layer_mode());
        assert_eq!(layout.layer_mode("Touch HUD"), TouchLayerMode::Touch);
        assert!(layout.layer_visible_in_mode("Touch HUD", TouchControlMode::Touch));
        assert!(!layout.layer_visible_in_mode("Touch HUD", TouchControlMode::Classic));
        assert!(layout.create_profile("Touch"));
        assert!(layout.cycle_active_layer_mode());
        assert_eq!(layout.layer_mode("Touch HUD"), TouchLayerMode::Classic);
        assert!(layout.create_profile("Classic"));
        assert!(layout.cycle_active_layer_mode());
        assert_eq!(layout.layer_mode("Touch HUD"), TouchLayerMode::Crosshair);
        assert!(layout.switch_profile("Touch"));
        assert_eq!(layout.layer_mode("Touch HUD"), TouchLayerMode::Classic);
    }

    #[test]
    fn renaming_active_layer_preserves_assignments_and_visibility_mode() {
        let mut layout = TouchLayout::default();
        assert!(layout.create_layer("Old"));
        assert!(layout.assign_to_active_layer("jump"));
        assert!(layout.cycle_active_layer_mode());
        assert!(layout.rename_active_layer("Combat"));
        assert_eq!(layout.active_layer(), Some("Combat"));
        assert_eq!(layout.assigned_layer("jump"), Some("Combat"));
        assert_eq!(layout.layer_mode("Combat"), TouchLayerMode::Touch);
        assert!(layout.layer_visible_in_mode("Combat", TouchControlMode::Touch));
        assert!(!layout.rename_active_layer(" "));
    }
    #[test]
    fn legacy_button_styles_default_new_geometry_fields() {
        let style: TouchButtonStyle = serde_json::from_value(serde_json::json!({
            "released_color": [255, 255, 255, 255],
            "pressed_color": [220, 220, 220, 255],
            "text_color": [255, 255, 255, 255],
            "pressed_text_color": [230, 230, 230, 255],
            "font_size": 14
        }))
        .unwrap();
        assert_eq!(style.border_color, [0; 4]);
        assert_eq!(style.border_width, 0);
        assert_eq!(style.corner_radius, 8);
        assert_eq!(style.pressed_scale, 100);
    }

    #[test]
    fn custom_button_styles_are_bounded_and_profile_specific() {
        let mut layout = TouchLayout::default();
        let style = TouchButtonStyle {
            released_color: [120, 210, 255, 255],
            pressed_color: [255, 210, 90, 255],
            text_color: [255; 4],
            pressed_text_color: [240, 240, 240, 255],
            font_size: 20,
            border_color: [20, 30, 40, 255],
            border_width: 3,
            corner_radius: 10,
            pressed_scale: 92,
        };
        assert!(layout.create_profile("Default"));
        assert!(layout.set_button_style("custom_12", style));
        assert_eq!(layout.button_style("custom_12"), style);
        assert!(layout.create_profile("Styled"));
        assert!(layout.switch_profile("Default"));
        let mut alternate = style;
        alternate.font_size = 10;
        assert!(layout.set_button_style("custom_12", alternate));
        assert!(layout.switch_profile("Styled"));
        assert_eq!(layout.button_style("custom_12"), style);
        let decoded =
            serde_json::from_slice::<TouchLayout>(&serde_json::to_vec(&layout).unwrap()).unwrap();
        assert_eq!(decoded.button_style("custom_12"), style);
        assert!(!layout.set_button_style(
            "custom_12",
            TouchButtonStyle {
                font_size: 33,
                ..style
            }
        ));
        assert!(!layout.set_button_style(
            "custom_12",
            TouchButtonStyle {
                border_width: 9,
                ..style
            }
        ));
        assert!(!layout.set_button_style(
            "custom_12",
            TouchButtonStyle {
                corner_radius: 17,
                ..style
            }
        ));
        assert!(!layout.set_button_style(
            "custom_12",
            TouchButtonStyle {
                pressed_scale: 79,
                ..style
            }
        ));
        assert!(!layout.set_button_style("", style));
    }
    #[test]
    fn custom_button_labels_persist_per_profile_and_allow_hidden_labels() {
        let mut layout = TouchLayout::default();
        assert!(layout.create_profile("Default"));
        assert!(layout.set_button_label("custom_4", "Inventory"));
        assert_eq!(layout.button_label("custom_4"), Some("Inventory"));
        assert!(layout.create_profile("Labeled"));
        assert!(layout.switch_profile("Default"));
        assert!(layout.set_button_label("custom_4", "Items"));
        assert!(layout.switch_profile("Labeled"));
        assert_eq!(layout.button_label("custom_4"), Some("Inventory"));
        assert!(layout.set_button_label("custom_4", ""));
        assert_eq!(layout.button_label("custom_4"), Some(""));
        assert!(!layout.set_button_label("custom_4", &"x".repeat(97)));
        let decoded =
            serde_json::from_slice::<TouchLayout>(&serde_json::to_vec(&layout).unwrap()).unwrap();
        assert_eq!(decoded.button_label("custom_4"), Some(""));
    }

    #[test]
    fn layer_conditions_match_mouse_gamepad_and_game_scene_states() {
        let mut layout = TouchLayout::default();
        assert!(layout.create_layer("Combat"));
        assert!(layout.layer_visible_in_state(
            "Combat",
            TouchLayerOperation::Touch,
            TouchGameState::InGame
        ));
        assert!(!layout.layer_visible_in_state(
            "Combat",
            TouchLayerOperation::PhysicalMouse,
            TouchGameState::InGame
        ));
        assert!(!layout.layer_visible_in_state(
            "Combat",
            TouchLayerOperation::Gamepad,
            TouchGameState::InGame
        ));
        assert!(layout.toggle_active_layer_hide_when_mouse());
        assert!(layout.toggle_active_layer_hide_when_gamepad());
        assert!(layout.layer_visible_in_state(
            "Combat",
            TouchLayerOperation::PhysicalMouse,
            TouchGameState::InGame
        ));
        assert!(layout.layer_visible_in_state(
            "Combat",
            TouchLayerOperation::Gamepad,
            TouchGameState::InGame
        ));
        assert!(layout.cycle_active_layer_visibility());
        assert!(layout.cycle_active_layer_visibility());
        assert!(!layout.layer_visible_in_state(
            "Combat",
            TouchLayerOperation::Touch,
            TouchGameState::InGame
        ));
        assert!(layout.layer_visible_in_state(
            "Combat",
            TouchLayerOperation::Touch,
            TouchGameState::InMenu
        ));
        assert!(layout.create_profile("Menu"));
        assert!(layout.cycle_active_layer_visibility());
        assert!(layout.switch_profile("Menu"));
        assert_eq!(
            layout.layer_condition("Combat").visibility,
            TouchLayerVisibility::InMenu
        );
    }
    #[test]
    fn joystick_appearance_is_independent_and_profile_specific() {
        let mut layout = TouchLayout::default();
        let mut style = TouchJoystickStyle::default();
        style.background_color = [20, 30, 40, 255];
        style.knob_color = [120, 210, 255, 255];
        style.alpha = 75;
        style.knob_size = 65;
        style.background_shape = TouchJoystickShape::Square;
        assert!(layout.set_joystick_style(style));
        assert!(layout.create_profile("Styled"));
        assert!(layout.create_profile("Default"));
        assert!(layout.switch_profile("Default"));
        let mut alternate = style;
        alternate.knob_size = 40;
        assert!(layout.set_joystick_style(alternate));
        assert!(layout.switch_profile("Styled"));
        assert_eq!(layout.joystick_style(), style);
        assert!(!layout.set_joystick_style(TouchJoystickStyle {
            alpha: 101,
            ..style
        }));
        let decoded =
            serde_json::from_slice::<TouchLayout>(&serde_json::to_vec(&layout).unwrap()).unwrap();
        assert_eq!(decoded.joystick_style(), style);
    }
    #[test]
    fn payload_event_values_follow_event_reorder_remove_and_profile_switch() {
        let mut layout = TouchLayout::default();
        assert!(layout.create_profile("Default"));
        assert!(layout.add_button_event("custom_3", TouchButtonEvent::Key));
        assert!(layout.add_button_event("custom_3", TouchButtonEvent::SendText));
        assert!(layout.set_button_event_value("custom_3", 0, "key.keyboard.w"));
        assert!(layout.set_button_event_value("custom_3", 1, "/spawn"));
        assert!(layout.create_profile("Payloads"));
        assert!(layout.move_button_event("custom_3", 0, 1));
        assert_eq!(layout.button_event_value("custom_3", 0), "/spawn");
        assert_eq!(layout.button_event_value("custom_3", 1), "key.keyboard.w");
        assert!(layout.remove_button_event("custom_3", 0));
        assert_eq!(layout.button_event_value("custom_3", 0), "key.keyboard.w");
        assert!(layout.switch_profile("Payloads"));
        assert_eq!(layout.button_event_value("custom_3", 0), "key.keyboard.w");
        assert_eq!(layout.button_event_value("custom_3", 1), "/spawn");
        assert!(!layout.set_button_event_value("custom_3", 0, &"x".repeat(257)));
        let decoded =
            serde_json::from_slice::<TouchLayout>(&serde_json::to_vec(&layout).unwrap()).unwrap();
        assert_eq!(decoded.button_event_value("custom_3", 1), "/spawn");
    }
    #[test]
    fn renaming_layout_profile_preserves_active_profile_and_contents() {
        let mut layout = TouchLayout::default();
        assert!(layout.create_profile("Default"));
        assert!(layout.set_position("jump", [0.25, 0.75]));
        assert!(layout.rename_profile("Default", "Combat"));
        assert_eq!(layout.active_profile(), Some("Combat"));
        assert_eq!(layout.position("jump"), Some([0.25, 0.75]));
        assert!(!layout.rename_profile("Combat", "Combat"));
        assert!(!layout.rename_profile("Combat", " "));
        assert!(layout.create_profile("Builder"));
        assert!(!layout.rename_profile("Combat", "Builder"));
        assert!(layout.switch_profile("Builder"));
        assert!(layout.rename_profile("Combat", "PvP"));
        assert_eq!(layout.active_profile(), Some("Builder"));
        assert!(layout.switch_profile("PvP"));
        assert_eq!(layout.position("jump"), Some([0.25, 0.75]));
    }
}
