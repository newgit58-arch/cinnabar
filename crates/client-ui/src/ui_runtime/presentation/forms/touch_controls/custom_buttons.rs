//! Player-created virtual controls rendered through the shared touch-button template.

use super::*;
use ui::mod_hud::Anchor;
use launcher::menu::settings_options::touch_layout::{CustomTouchButton, custom_placement_name, MAX_CUSTOM_TOUCH_BUTTONS};

/// The configured slot named by a layout control name.
pub(super) fn slot(name: &str) -> Option<usize> {
    let digits = name.strip_prefix("custom_")?;
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok().filter(|slot| *slot < MAX_CUSTOM_TOUCH_BUTTONS)
}

/// JSON-UI name and persisted placement identity for a configured custom slot.
pub(super) fn layout_name(slot: usize) -> String {
    format!("custom_{slot}")
}

/// Global binding carrying the custom button's visible label.
pub(super) fn label_binding(slot: usize) -> String {
    format!("#touch_custom_{slot}_label")
}

/// Global binding carrying the custom button's held state.
pub(super) fn pressed_binding(slot: usize) -> String {
    format!("#touch_custom_{slot}_pressed")
}

/// Appends configured user buttons using the same artwork and hit-region template as mod buttons.
pub(super) fn append_nodes(
    controls: &mut Vec<serde_json::Value>,
    buttons: &[CustomTouchButton],
) {
    for button in buttons.iter().take(MAX_CUSTOM_TOUCH_BUTTONS) {
        let anchor = Anchor::BottomRight;
        // Each new button is placed to the left of the previous one; the layout editor can
        // subsequently move and resize every slot independently.
        let offset = [90.0 + button.slot as f32 * 38.0, 72.0];
        controls.push(serde_json::json!({
            format!("{}@cinnabar_touch.mod_button", layout_name(button.slot)): {
                "anchor_from": "bottom_right",
                "anchor_to": "bottom_right",
                "offset": [-offset[0], -offset[1]],
                "size": [34.0, 34.0],
                "$control": format!("cinnabar.touch.{}", layout_name(button.slot)),
                "$label_binding": label_binding(button.slot),
                "$held_binding": pressed_binding(button.slot),
            }
        }));
        let _ = anchor;
        let _ = custom_placement_name(button.slot);
    }
}
