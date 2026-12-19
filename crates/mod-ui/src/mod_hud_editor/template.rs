use super::*;
use serde_json::{Value, json};

/// Names a control in the private JSON-UI catalog.
fn named(name: &str, value: Value) -> Value {
    json!({name:value})
}
/// Defines bounded editor chrome through the native rectangle renderer.
fn rect(size: [f64; 2], offset: [f64; 2], color: [f64; 4]) -> Value {
    json!({"type":"custom","renderer":"cinnabar_rounded_rectangle","radius":0,
        "size":size,"offset":offset,"color":color,"anchor_from":"top_left","anchor_to":"top_left"})
}
/// Creates a literal, clipped editor label using the active carrier font.
fn label(style: EditorStyle, text: &str, size: [f64; 2], offset: [f64; 2]) -> Value {
    json!({"type":"label","text":text,"size":[size[0],"default"],"max_size":size,
        "offset":[offset[0],offset[1]+size[1]*0.5-1.],"localize":false,
        "font_type":style.font.name(),"font_scale_factor":style.text_scale,"color":[1,1,1,1],"shadow":true,"text_alignment":"left",
        "anchor_from":"top_left","anchor_to":"left_middle","clip_children":true})
}
/// Gives native hit-testing a host-owned pressed action.
fn button(action: &str, size: [f64; 2], offset: [f64; 2], controls: Vec<Value>) -> Value {
    json!({"type":"button","size":size,"offset":offset,"controls":controls,
        "anchor_from":"top_left","anchor_to":"top_left",
        "button_mappings":[{"from_button_id":"button.menu_select","to_button_id":action,"mapping_type":"pressed"}]})
}

const TEXT_KEYBOARD_ROWS: [&[(&str, &str)]; 5] = [
    &[
        ("text_key_Q", "Q"),
        ("text_key_W", "W"),
        ("text_key_E", "E"),
        ("text_key_R", "R"),
        ("text_key_T", "T"),
        ("text_key_Y", "Y"),
        ("text_key_U", "U"),
        ("text_key_I", "I"),
        ("text_key_O", "O"),
        ("text_key_P", "P"),
        ("text_row_next", "Next"),
        ("text_space", "Space"),
        ("text_backspace", "Back"),
        ("text_done", "Done"),
    ],
    &[
        ("text_key_A", "A"),
        ("text_key_S", "S"),
        ("text_key_D", "D"),
        ("text_key_F", "F"),
        ("text_key_G", "G"),
        ("text_key_H", "H"),
        ("text_key_J", "J"),
        ("text_key_K", "K"),
        ("text_key_L", "L"),
        ("text_row_next", "Next"),
        ("text_space", "Space"),
        ("text_backspace", "Back"),
        ("text_done", "Done"),
    ],
    &[
        ("text_key_Z", "Z"),
        ("text_key_X", "X"),
        ("text_key_C", "C"),
        ("text_key_V", "V"),
        ("text_key_B", "B"),
        ("text_key_N", "N"),
        ("text_key_M", "M"),
        ("text_key_1", "1"),
        ("text_key_2", "2"),
        ("text_key_3", "3"),
        ("text_key_4", "4"),
        ("text_key_5", "5"),
        ("text_row_next", "Next"),
        ("text_space", "Space"),
        ("text_backspace", "Back"),
        ("text_done", "Done"),
    ],
    &[
        ("text_key_6", "6"),
        ("text_key_7", "7"),
        ("text_key_8", "8"),
        ("text_key_9", "9"),
        ("text_key_0", "0"),
        ("text_row_next", "Next"),
        ("text_space", "Space"),
        ("text_backspace", "Back"),
        ("text_done", "Done"),
    ],
    &[
        ("text_key_period", "."),
        ("text_key_comma", ","),
        ("text_key_exclamation", "!"),
        ("text_key_question", "?"),
        ("text_key_hyphen", "-"),
        ("text_key_underscore", "_"),
        ("text_key_plus", "+"),
        ("text_key_equals", "="),
        ("text_key_colon", ":"),
        ("text_key_semicolon", ";"),
        ("text_key_leftparen", "("),
        ("text_key_rightparen", ")"),
        ("text_key_leftbracket", "["),
        ("text_key_rightbracket", "]"),
        ("text_row_next", "Next"),
        ("text_space", "Space"),
        ("text_backspace", "Back"),
        ("text_done", "Done"),
    ],
];

/// Builds stable card previews and a bounded grid with editor controls.
pub(super) fn catalog(
    hud: &Hud,
    viewport: [f64; 2],
    history_buttons: bool,
) -> Result<Catalog, String> {
    let style = EditorStyle::default();
    let color = |value: [f32; 4]| value.map(f64::from);
    let mut controls = Vec::new();
    if hud.surface.is_none() {
        controls.push(named("shade", rect(viewport, [0.; 2], [0., 0., 0., 0.32])));
    }
    // A bounded grid. Larger virtual viewports keep the same drag increment and fewer drawn lines.
    if hud.surface.is_none() {
        let mut lines = Vec::new();
        for axis in 0..2 {
            let spacing =
                snapping::GRID * (viewport[axis] / (192. * snapping::GRID)).ceil().max(1.);
            for n in 1..=(viewport[axis] / spacing) as usize {
                let mut size = viewport;
                size[axis] = 0.5;
                let mut offset = [0.; 2];
                offset[axis] = n as f64 * spacing;
                lines.push(named(
                    &format!("line_{axis}_{n}"),
                    rect(size, offset, color(style.grid)),
                ));
            }
        }
        controls.push(named(
            "grid",
            json!({"type":"panel","size":viewport,"controls":lines,
        "bindings":[{"binding_name":"#grid_visible","binding_name_override":"#visible"}]}),
        ));
    }
    for axis in 0..2 {
        let mut size = viewport;
        size[axis] = GUIDE_WIDTH;
        let mut node = rect(size, [0.; 2], color(style.guide));
        node["bindings"] = json!([
            {"binding_name":format!("#guide_{axis}_visible"),"binding_name_override":"#visible"},
            {"binding_name":format!("#guide_{axis}_offset"),"binding_name_override":"#offset"}
        ]);
        node["layer"] = json!(10);
        controls.push(named(&format!("guide_{axis}"), node));
    }
    controls.push(named(
        "keep_out",
        json!({
            "type":"custom", "renderer":"cinnabar_hud_keep_out", "size":viewport,
            "anchor_from":"top_left", "anchor_to":"top_left", "layer":1,
            "bindings":[{"binding_name":"#hud_dragging","binding_name_override":"#visible"}]
        }),
    ));
    for axis in 0..2 {
        let visible = json!({"binding_name":format!("#measurement_{axis}_visible"), "binding_name_override":"#visible"});
        let mut line = rect([1.; 2], [0.; 2], color(style.guide));
        line["layer"] = json!(10);
        line["bindings"] = json!([visible.clone(),
            {"binding_name":format!("#measurement_{axis}_offset"), "binding_name_override":"#offset"},
            {"binding_name":format!("#measurement_{axis}_width"), "binding_name_override":"#size_binding_x_absolute"},
            {"binding_name":format!("#measurement_{axis}_height"), "binding_name_override":"#size_binding_y_absolute"}]);
        controls.push(named(&format!("measurement_{axis}"), line));
        // The pill width follows its label; the label is centred in it at its natural height.
        let widest = feedback::pill_size("00000");
        let width = json!({"binding_name":format!("#measurement_{axis}_pill_width"),
            "binding_name_override":"#size_binding_x_absolute"});
        let mut text = label(
            style,
            &format!("#measurement_{axis}_label"),
            widest,
            [0.; 2],
        );
        text["offset"] = json!([0, 0]);
        text["size"][1] = json!("default");
        text["max_size"] = json!(widest);
        text["anchor_from"] = json!("center");
        text["anchor_to"] = json!("center");
        text["font_scale_factor"] = json!(MEASUREMENT_FONT_SCALE);
        text["clip_children"] = json!(false);
        text["text_alignment"] = json!("center");
        text["bindings"] = json!([{"binding_name":format!("#measurement_{axis}_label")}]);
        let mut background = rect(widest, [0.; 2], color(style.measurement));
        background["radius"] = json!(MEASUREMENT_PILL_HEIGHT * 0.5);
        background["bindings"] = json!([width.clone()]);
        controls.push(named(&format!("measurement_{axis}_pill"), json!({
            "type":"panel", "size":widest, "anchor_from":"top_left", "anchor_to":"top_left", "layer":11,
            "bindings":[visible, width, {"binding_name":format!("#measurement_{axis}_pill"),"binding_name_override":"#offset"}],
            "controls":[named("background",background),named("label",text)]
        })));
    }
    if style.selection_caption {
        let mut name = label(
            style,
            "#hud_caption_name",
            [30., caption::CAPTION_HEIGHT],
            [5., 0.],
        );
        name["max_size"] = json!(["100%", caption::CAPTION_HEIGHT]);
        name["bindings"] = json!([{"binding_name":"#hud_caption_name"},{"binding_name":"#hud_caption_name_width","binding_name_override":"#size_binding_x_absolute"}]);
        let mut scale = label(
            style,
            "#hud_selected_scale_text",
            [22., caption::CAPTION_HEIGHT],
            [0.; 2],
        );
        scale["text_alignment"] = json!("right");
        scale["size"][0] = json!("100%");
        scale["max_size"][0] = json!("100%");
        // Offset bindings replace the vector, so keep the measured vertical centering inside a wrapper.
        scale["bindings"] = json!([{"binding_name":"#hud_selected_scale_text"}]);
        for text in [&mut name, &mut scale] {
            text["color"] = json!(style.caption_text);
            text["shadow"] = json!(false);
        }
        let mut background = rect(
            [64., caption::CAPTION_HEIGHT],
            [0.; 2],
            color(style.selected),
        );
        background["size"][0] = json!("100%");
        background["radius"] = json!(3.5);
        controls.push(named("selection_caption",json!({"type":"panel","size":[64,caption::CAPTION_HEIGHT],"anchor_from":"top_left","anchor_to":"top_left","layer":30,
            "bindings":[{"binding_name":"#hud_caption_visible","binding_name_override":"#visible"},{"binding_name":"#hud_caption_offset","binding_name_override":"#offset"},{"binding_name":"#hud_caption_width","binding_name_override":"#size_binding_x_absolute"}],
            "controls":[named("background",background),named("name",name),named("scale",json!({"type":"panel","size":[22,caption::CAPTION_HEIGHT],"anchor_from":"top_left","anchor_to":"top_left","bindings":[{"binding_name":"#hud_caption_scale_offset","binding_name_override":"#offset"},{"binding_name":"#hud_caption_scale_width","binding_name_override":"#size_binding_x_absolute"}],"controls":[named("text",scale)]}))]
        })));
    }
    for (index, card) in hud.cards.iter().enumerate() {
        let visible = json!({"binding_name":format!("#hud_card_{index}_visible"), "binding_name_override":"#visible"});
        let mut artwork = cards::card(card, index);
        artwork["bindings"]
            .as_array_mut()
            .expect("card bindings")
            .push(visible.clone());
        controls.push(named(&format!("card_{index}"), artwork));
        let size = cards::dimensions(card);
        let edges = [
            ([size[0], 0.5], [0., 0.]),
            ([size[0], 0.5], [0., size[1] - 0.5]),
            ([0.5, size[1]], [0., 0.]),
            ([0.5, size[1]], [size[0] - 0.5, 0.]),
        ];
        let border:Vec<_>=edges.into_iter().enumerate().map(|(n,(size,offset))| {
            let mut node=rect(size,offset,[1.;4]);
            node["bindings"]=json!([{"binding_name":format!("#bounds_{index}_color"),"binding_name_override":"#color"}]);
            named(&format!("edge_{n}"),node)
        }).collect();
        let mut bounds = button(&format!("hud.card:{index}"), size, [0.; 2], border);
        bounds["bindings"] = json!([{"binding_name":format!("#card_{index}_offset"),"binding_name_override":"#offset"}, visible.clone()]);
        controls.push(named(&format!("bounds_{index}"), bounds));
        if hud.resizable {
            for corner in 0..4 {
                let offset: [f64; 2] = std::array::from_fn(|axis| {
                    if corner & (1 << axis) == 0 {
                        0.
                    } else {
                        size[axis] - 8.
                    }
                });
                let mut visual = rect([5.; 2], [1.5; 2], color(style.handle));
                visual["radius"] = json!(style.handle_radius);
                let mut handle = button(
                    &format!("hud.resize:{index}:{corner}"),
                    [8.; 2],
                    offset,
                    vec![named("square", visual)],
                );
                handle["layer"] = json!(20);
                handle["default_control"] = json!("square");
                handle["hover_control"] = json!("hover");
                handle["pressed_control"] = json!("pressed");
                // The hit target keeps the mark's proportions, so round marks stay round.
                let feedback = |value| {
                    let mut node = rect([8.; 2], [0.; 2], color(value));
                    node["radius"] = json!(style.handle_radius * 8. / 5.);
                    node
                };
                handle["controls"].as_array_mut().unwrap().extend([
                    named("hover", feedback(style.handle_hover)),
                    named("pressed", feedback(style.handle_pressed)),
                ]);
                let mut group = json!({"type":"panel","size":size,"controls":[named("handle",handle)],"anchor_from":"top_left","anchor_to":"top_left","layer":20});
                group["bindings"] = json!([{"binding_name":format!("#card_{index}_offset"),"binding_name_override":"#offset"}, visible.clone()]);
                controls.push(named(&format!("resize_{index}_{corner}"), group));
            }
        }
        if !hud.hide_editor_labels && hud.surface.is_some() {
            let name = format!("#hud_card_{index}_name");
            let mut text = label(style, &name, [size[0], 12.], [0.; 2]);
            text["bindings"] = json!([{"binding_name":format!("#bounds_{index}_label_offset"),"binding_name_override":"#offset"}, {"binding_name":name}, visible]);
            controls.push(named(&format!("name_{index}"), text));
        }
    }
    if let Some(surface) = &hud.surface {
        controls.push(named(&format!("surface@{}", surface.screen), json!({})));
    } else {
        let actions: &[(&str, &str)] = if hud.text_keyboard {
            TEXT_KEYBOARD_ROWS[usize::from(hud.text_keyboard_row.min(4))]
        } else if hud.allow_text_box_tools && hud.autosave {
            &[
                ("close", "Done"),
                ("text_add", "Text +"),
                ("text_delete", "Delete"),
                ("layout_add", "Layout +"),
                ("layout_next", "Next Layout"),
                ("layout_delete", "Delete Layout"),
                ("layout_rename", "Rename Layout"),
                ("layer_add", "Layer +"),
                ("layer_next", "Next Layer"),
                ("layer_toggle", "Layer Visible"),
                ("layer_mode", "Layer Mode"),
                ("layer_visibility", "Game State"),
                ("layer_mouse", "Hide Mouse"),
                ("layer_gamepad", "Hide Gamepad"),
                ("layer_rename", "Rename Layer"),
                ("layer_assign", "Assign Layer"),
                ("layer_unassign", "Unassign"),
                ("layer_delete", "Delete Layer"),
                ("preview_device", "Preview Device"),
                ("preview_scene", "Preview Scene"),
                ("preview_reset", "Preview Reset"),
                ("joy_deadzone_down", "Joy DZ -"),
                ("joy_deadzone_up", "Joy DZ +"),
                ("joy_sensitivity_down", "Joy Sens -"),
                ("joy_sensitivity_up", "Joy Sens +"),
                ("joy_size_down", "Joy Size -"),
                ("joy_size_up", "Joy Size +"),
                ("joy_alpha_down", "Joy Alpha -"),
                ("joy_alpha_up", "Joy Alpha +"),
                ("joy_color", "Joy Color"),
                ("joy_shape", "Joy Shape"),
                ("joy_reset", "Joy Reset"),
                ("event_type", "Event Type"),
                ("event_add", "Event +"),
                ("event_value", "Event Value"),
                ("event_prev", "Event Prev"),
                ("event_next", "Event Next"),
                ("event_up", "Event Up"),
                ("event_down", "Event Down"),
                ("event_delete", "Event Delete"),
                ("reset", "Reset"),
                ("grid", "#grid_label"),
                ("snap", "#snap_label"),
            ]
        } else if hud.allow_text_box_tools && history_buttons {
            &[
                ("save", "Save"),
                ("cancel", "Cancel"),
                ("undo", "Undo"),
                ("redo", "Redo"),
                ("reset", "Reset"),
                ("text_add", "Text +"),
                ("text_delete", "Delete"),
                ("layout_add", "Layout +"),
                ("layout_next", "Next Layout"),
                ("layout_delete", "Delete Layout"),
                ("layout_rename", "Rename Layout"),
                ("layer_add", "Layer +"),
                ("layer_next", "Next Layer"),
                ("layer_toggle", "Layer Visible"),
                ("layer_mode", "Layer Mode"),
                ("layer_visibility", "Game State"),
                ("layer_mouse", "Hide Mouse"),
                ("layer_gamepad", "Hide Gamepad"),
                ("layer_rename", "Rename Layer"),
                ("layer_assign", "Assign Layer"),
                ("layer_unassign", "Unassign"),
                ("layer_delete", "Delete Layer"),
                ("preview_device", "Preview Device"),
                ("preview_scene", "Preview Scene"),
                ("preview_reset", "Preview Reset"),
                ("joy_deadzone_down", "Joy DZ -"),
                ("joy_deadzone_up", "Joy DZ +"),
                ("joy_sensitivity_down", "Joy Sens -"),
                ("joy_sensitivity_up", "Joy Sens +"),
                ("joy_size_down", "Joy Size -"),
                ("joy_size_up", "Joy Size +"),
                ("joy_alpha_down", "Joy Alpha -"),
                ("joy_alpha_up", "Joy Alpha +"),
                ("joy_color", "Joy Color"),
                ("joy_shape", "Joy Shape"),
                ("joy_reset", "Joy Reset"),
                ("event_type", "Event Type"),
                ("event_add", "Event +"),
                ("event_value", "Event Value"),
                ("event_prev", "Event Prev"),
                ("event_next", "Event Next"),
                ("event_up", "Event Up"),
                ("event_down", "Event Down"),
                ("event_delete", "Event Delete"),
                ("font_down", "Font -"),
                ("font_up", "Font +"),
                ("text_bg", "Text BG"),
                ("text_mode", "Edit Text"),
                ("text_color", "Text Color"),
                ("button_font_down", "Button Font -"),
                ("button_font_up", "Button Font +"),
                ("button_color", "Button Colors"),
                ("button_border_color", "Border Color"),
                ("button_text_color", "Text Color"),
                ("button_border_down", "Border -"),
                ("button_border_up", "Border +"),
                ("button_radius_down", "Radius -"),
                ("button_radius_up", "Radius +"),
                ("button_scale_down", "Press Scale -"),
                ("button_scale_up", "Press Scale +"),
                ("button_text", "Button Text"),
                ("grid", "#grid_label"),
                ("snap", "#snap_label"),
            ]
        } else if hud.allow_text_box_tools {
            &[
                ("save", "Save"),
                ("cancel", "Cancel"),
                ("reset", "Reset"),
                ("text_add", "Text +"),
                ("text_delete", "Delete"),
                ("font_down", "Font -"),
                ("font_up", "Font +"),
                ("text_bg", "Text BG"),
                ("text_mode", "Edit Text"),
                ("text_color", "Text Color"),
                ("button_font_down", "Button Font -"),
                ("button_font_up", "Button Font +"),
                ("button_color", "Button Colors"),
                ("button_border_color", "Border Color"),
                ("button_text_color", "Text Color"),
                ("button_border_down", "Border -"),
                ("button_border_up", "Border +"),
                ("button_radius_down", "Radius -"),
                ("button_radius_up", "Radius +"),
                ("button_scale_down", "Press Scale -"),
                ("button_scale_up", "Press Scale +"),
                ("grid", "#grid_label"),
                ("snap", "#snap_label"),
            ]
        } else if hud.autosave {
            &[
                ("close", "Done"),
                ("reset", "Reset"),
                ("grid", "#grid_label"),
                ("snap", "#snap_label"),
            ]
        } else if history_buttons {
            &[
                ("save", "Save"),
                ("cancel", "Cancel"),
                ("undo", "Undo"),
                ("redo", "Redo"),
                ("reset", "Reset"),
                ("grid", "#grid_label"),
                ("snap", "#snap_label"),
            ]
        } else {
            &[
                ("save", "Save"),
                ("cancel", "Cancel"),
                ("reset", "Reset"),
                ("grid", "#grid_label"),
                ("snap", "#snap_label"),
            ]
        };
        // Keep controls finger-sized by wrapping the toolbar instead of compressing
        // every editor action into one narrow horizontal strip.
        let columns = (((viewport[0] - 8.).max(0.) / 53.).floor() as usize)
            .max(1)
            .min(actions.len());
        let rows = actions.len().div_ceil(columns);
        let slot = 53_f64.min((viewport[0] - 8.).max(0.) / columns as f64);
        let width = columns as f64 * slot + 8.;
        let height = rows as f64 * 28.;
        let x = ((viewport[0] - width) * 0.5).max(0.);
        let y = (viewport[1] - height - 4.).max(0.);
        let mut toolbar = vec![named(
            "surface",
            rect([width, height], [0.; 2], [0.055, 0.065, 0.08, 0.97]),
        )];
        for (index, &(action, text)) in actions.iter().enumerate() {
            let mut textnode = label(style, text, [(slot - 4.).max(0.), 12.], [4., 7.]);
            if matches!(action, "grid" | "snap") {
                textnode["bindings"] = json!([{"binding_name":text}]);
            }
            let mut control = button(
                &format!("hud.{action}"),
                [slot, 24.],
                [
                    4. + (index % columns) as f64 * slot,
                    2. + (index / columns) as f64 * 28.,
                ],
                vec![named("text", textnode)],
            );
            if matches!(action, "undo" | "redo") {
                control["bindings"] = json!([
                    {"binding_name":format!("#hud_can_{action}"),"binding_name_override":"#enabled"},
                    {"binding_name":format!("#hud_{action}_alpha"),"binding_name_override":"#alpha"}]);
            }
            toolbar.push(named(action, control));
        }
        controls.push(named(
            "toolbar",
            json!({"type":"panel","size":[width,height],"offset":[x,y],
        "anchor_from":"top_left","anchor_to":"top_left","controls":toolbar}),
        ));
        if !hud.hide_editor_labels {
            let mut caption = label(
                style,
                "#editor_label",
                [390_f64.min(viewport[0] - 12.), 12.],
                [((viewport[0] - 390.) * 0.5).max(6.), (y - 29.).max(0.)],
            );
            caption["text_alignment"] = json!("center");
            caption["bindings"] = json!([{"binding_name":"#editor_label"}]);
            controls.push(named("selection_label", caption));
        }
        controls.push(named(
            "help",
            label(
                style,
                if hud.autosave {
                    "Drag / Shift bypasses snapping / arrows nudge / autosaved"
                } else {
                    "Drag / Shift bypasses snapping / Enter saves / Esc cancels"
                },
                [390_f64.min(viewport[0] - 12.), 12.],
                [((viewport[0] - 390.) * 0.5).max(6.), (y - 14.).max(0.)],
            ),
        ));
    }
    let definition=json!({"namespace":"cinnabar_hud_editor","layout":{"type":"panel","size":["100%","100%"],"controls":controls}}).to_string();
    let defs = if hud.surface.is_some() {
        br#"{"ui_defs":["ui/hud_editor.json","ui/extension_surface.json"]}"#.as_slice()
    } else {
        br#"{"ui_defs":["ui/hud_editor.json"]}"#.as_slice()
    };
    let surface_document = hud
        .surface
        .as_ref()
        .map(ui::mod_panel::Surface::resolved_document)
        .transpose()?;
    let mut files = vec![
        ("ui/_global_variables.json", &b"{}"[..]),
        ("ui/_ui_defs.json", defs),
        ("ui/hud_editor.json", definition.as_bytes()),
    ];
    if let Some(document) = &surface_document {
        files.push(("ui/extension_surface.json", document.as_bytes()));
    }
    let catalog = Catalog::from_files(files)
        .map_err(|e| e.to_string())?
        .with_paint_transforms();
    if !catalog.diagnostics().is_empty() {
        return Err(format!(
            "invalid HUD editor catalog: {}",
            catalog.diagnostics().join("; ")
        ));
    }
    Ok(catalog)
}
