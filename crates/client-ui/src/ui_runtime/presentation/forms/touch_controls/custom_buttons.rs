//! Player-created virtual controls rendered through the shared touch-button template.

use super::*;
use launcher::menu::settings_options::touch_layout::{CustomTouchButton, MAX_CUSTOM_TOUCH_BUTTONS};

/// The configured slot named by a layout control name.
pub(super) fn slot(name: &str) -> Option<usize> {
    let digits = name.strip_prefix("custom_")?;
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    digits
        .parse()
        .ok()
        .filter(|slot| *slot < MAX_CUSTOM_TOUCH_BUTTONS)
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
    styles: &std::collections::BTreeMap<
        String,
        launcher::menu::settings_options::touch_layout::TouchButtonStyle,
    >,
) {
    for button in buttons
        .iter()
        .filter(|button| button.slot < MAX_CUSTOM_TOUCH_BUTTONS)
    {
        // Each new button is placed to the left of the previous one; the layout editor can
        // subsequently move and resize every slot independently.
        let offset = [-145.0 + button.slot as f32 * 38.0, 64.0];
        let style = styles
            .get(&layout_name(button.slot))
            .copied()
            .unwrap_or_default();
        let color = |rgba: [u8; 4]| rgba.map(|channel| f32::from(channel) / 255.0);
        controls.push(serde_json::json!({
            format!("{}@cinnabar_touch.mod_button", layout_name(button.slot)): {
                "anchor_from": "top_middle",
                "anchor_to": "top_middle",
                "offset": offset,
                "size": [34.0, 34.0],
                "$control": format!("cinnabar.touch.{}", layout_name(button.slot)),
                "$label_binding": label_binding(button.slot),
                "$held_binding": pressed_binding(button.slot),
                "$released_color": color(style.released_color),
                "$pressed_color": color(style.pressed_color),
                "$text_color": color(style.text_color),
                "$pressed_text_color": color(style.pressed_text_color),
                "$font_scale": f32::from(style.font_size) / 14.0,
                "$border_color": color(style.border_color),
                "$border_offset": style.border_width,
                "$border_inset": if style.border_width == 0 {
                    "100%".to_owned()
                } else {
                    format!("100% - {}px", style.border_width * 2)
                },
                "$corner_radius": style.corner_radius,
                "$pressed_size": if style.pressed_scale == 100 && style.border_width == 0 {
                    "100%".to_owned()
                } else {
                    format!("{}% - {}px", style.pressed_scale, style.border_width * 2)
                },
            }
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use launcher::menu::settings_options::touch_layout::TouchButtonStyle;
    use semantic_input::PhysicalControl;

    #[test]
    fn custom_button_nodes_carry_border_radius_and_pressed_scale() {
        let button = CustomTouchButton {
            slot: 12,
            hit_id: 120,
            control: PhysicalControl::KeyboardUsage(0x1a),
            label: "W",
        };
        let style = TouchButtonStyle {
            border_color: [20, 30, 40, 255],
            border_width: 3,
            corner_radius: 10,
            pressed_scale: 92,
            ..TouchButtonStyle::default()
        };
        let styles = std::collections::BTreeMap::from([("custom_12".to_owned(), style)]);
        let mut controls = Vec::new();
        append_nodes(&mut controls, &[button], &styles);
        let node = &controls[0]["custom_12@cinnabar_touch.mod_button"];
        assert_eq!(
            node["$border_color"][0].as_f64().unwrap() as f32,
            20.0_f32 / 255.0
        );
        assert_eq!(node["$border_offset"], serde_json::json!(3));
        assert_eq!(node["$corner_radius"], serde_json::json!(10));
        assert_eq!(node["$pressed_size"], serde_json::json!("92% - 6px"));
    }
}
