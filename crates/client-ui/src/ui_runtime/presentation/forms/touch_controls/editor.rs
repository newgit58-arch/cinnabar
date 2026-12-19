//! The built-in touch draft shares the mod editor's geometry, snapping and input handling.
use super::*;
pub(super) mod factory;
use launcher::menu::{MenuView, settings_options::touch_layout::TouchLayout};
use ui::mod_hud::{Card, Hud};

/// Global binding carrying a placeable control's uniform paint scale; unset keeps `1`.
pub(super) fn scale_binding(name: &str) -> String {
    format!("#touch_{name}_scale")
}

/// Allows host placement deltas and a top-left-anchored paint scale on actual controls while
/// preserving their authored anchors and the layout of their neighbours.
pub(super) fn enable_placement(value: &mut serde_json::Value) {
    match value {
        serde_json::Value::Object(object) => {
            let control = object
                .get("$control")
                .and_then(serde_json::Value::as_str)
                .filter(|name| {
                    control_id(Some(name)).is_some_and(placeable_control)
                        || text_box_id(Some(name)).is_some()
                });
            let movement = object
                .get("button_mappings")
                .and_then(serde_json::Value::as_array)
                .and_then(|items| {
                    items.iter().find_map(|item| {
                        item["to_button_id"].as_str().filter(|id| {
                            matches!(*id, "cinnabar.touch.joystick" | "cinnabar.touch.dpad")
                        })
                    })
                });
            if let Some(name) = control
                .or(movement)
                .and_then(|id| id.strip_prefix("cinnabar.touch."))
            {
                let binding = serde_json::json!({
                    "binding_name": scale_binding(name),
                    "binding_name_override": json_ui::transform::SCALE_BINDING,
                });
                object.insert("draggable".into(), serde_json::json!("both"));
                object.insert(
                    json_ui::transform::TRANSFORM_PROPERTY.into(),
                    serde_json::json!({
                        json_ui::transform::SCALE_FIELD: 1,
                        json_ui::transform::ORIGIN_FIELD: [0, 0],
                    }),
                );
                match object
                    .get_mut("bindings")
                    .and_then(serde_json::Value::as_array_mut)
                {
                    Some(bindings) => bindings.push(binding),
                    None => {
                        object.insert("bindings".into(), serde_json::json!([binding]));
                    }
                }
            }
            for child in object.values_mut() {
                enable_placement(child);
            }
            // Packed items cannot translate themselves. Give movable buttons an unpacked
            // parent so each retains the row's factory geometry and can travel independently.
            if object.get("type").and_then(serde_json::Value::as_str) == Some("stack_panel")
                && let Some(children) = object
                    .get_mut("controls")
                    .and_then(serde_json::Value::as_array_mut)
            {
                for child in children {
                    let movable = child
                        .as_object()
                        .and_then(|named| named.iter().next())
                        .is_some_and(|(_, properties)| properties["draggable"] == "both");
                    if movable {
                        let name = child
                            .as_object()
                            .unwrap()
                            .keys()
                            .next()
                            .unwrap()
                            .split('@')
                            .next()
                            .unwrap()
                            .to_owned();
                        let button = std::mem::take(child);
                        *child = serde_json::json!({format!("{name}_slot"): {
                            "type":"panel", "size":["100%c","100%c"], "controls":[button]
                        }});
                    }
                }
            }
        }
        serde_json::Value::Array(items) => {
            for child in items {
                enable_placement(child);
            }
        }
        _ => {}
    }
}

impl UiPresentationRuntime {
    /// Paints actual touch artwork below the shared editor chrome, replacing only Settings.
    pub(in super::super::super) fn append_touch_editor(
        &mut self,
        runtime: &UiRuntime,
        view: &MenuView,
        nodes: &mut Vec<UiNode>,
        next: &mut u32,
        metrics: TextMetrics,
        content: [f32; 2],
    ) -> Result<(), UiPresentationError> {
        // Measure factory geometry even on a desktop host without gameplay touch controls.
        let px = metrics.scale.get() * FONT_DESIGN_PIXEL_TEXELS as f32;
        if self.screens.touch.editor.is_none()
            || self.screens.touch.editor_viewport != Some((content, px, self.safe_area))
        {
            let enabled = self.screens.touch.enabled;
            self.screens.touch.enabled = true;
            let rollback = (nodes.len(), *next);
            let measured = self.append_touch_controls(runtime, nodes, next, metrics, content);
            nodes.truncate(rollback.0);
            *next = rollback.1;
            self.screens.touch.enabled = enabled;
            measured?;
            let Some(base) = self.screens.touch.base.as_ref() else {
                return Ok(());
            };
            let anchors = factory::anchors();
            let cards: Vec<_> = base
                .hits
                .iter()
                .filter_map(|hit| {
                    let pressed = hit.pressed.as_deref()?;
                    let id = control_id(Some(pressed));
                    let text_id = text_box_id(Some(pressed));
                    let text_box =
                        text_id.and_then(|id| self.screens.touch.saved.text_boxes().get(id));
                    if id.is_some_and(|id| !placeable_control(id))
                        || (id.is_none() && text_box.is_none())
                    {
                        return None;
                    }
                    let name = pressed.strip_prefix("cinnabar.touch.")?;
                    let viewport = self.screens.touch.base_viewport.expect("measured viewport");
                    let mods = &self.screens.touch.mod_buttons;
                    let key = text_id
                        .map(
                            launcher::menu::settings_options::touch_layout::text_box_placement_name,
                        )
                        .or_else(|| mod_buttons::placement_name(mods, name))?;
                    let button = mod_buttons::slot(name).and_then(|slot| mods.get(slot));
                    let custom_button = custom_buttons::slot(name).and_then(|slot| {
                        self.screens
                            .touch
                            .custom_buttons
                            .iter()
                            .find(|button| button.slot == slot)
                    });
                    let anchor = button.map_or_else(
                        || {
                            custom_button.map_or_else(
                                || {
                                    if text_box.is_some() {
                                        ui::mod_hud::Anchor::TopCenter
                                    } else {
                                        *anchors.get(name).expect("authored touch control anchor")
                                    }
                                },
                                |_| ui::mod_hud::Anchor::TopCenter,
                            )
                        },
                        |button| button.anchor,
                    );
                    // The factory position matches gameplay, which fits the D-pad on screen.
                    let origin = if id == Some(touch::DPAD) {
                        utilities::fit_inside(hit, viewport.0, viewport.1)
                    } else {
                        [hit.rect.x, hit.rect.y]
                    };
                    let offset = anchor.offset_for_origin(
                        origin,
                        [hit.rect.w, hit.rect.h],
                        viewport.0.map(|v| f64::from(v / viewport.1)),
                    );
                    let saved = view.settings_options.touch_layout();
                    let mut editor_label = button.map_or_else(
                        || {
                            custom_button.map_or_else(
                                || {
                                    text_box.map_or_else(
                                        || builtin_label(name).into(),
                                        |widget| widget.label.clone(),
                                    )
                                },
                                |button| button.label.to_owned(),
                            )
                        },
                        |button| button.label.clone(),
                    );
                    let event_summary = self
                        .screens
                        .touch
                        .saved
                        .button_events(&key)
                        .iter()
                        .map(|event| event.label())
                        .collect::<Vec<_>>()
                        .join(" → ");
                    if !event_summary.is_empty() {
                        editor_label.push_str(&format!(" [Events: {event_summary}]"));
                    }
                    Some(Card {
                        editor_label,
                        position: saved.position(&key),
                        scale: saved.scale(&key),
                        id: key,
                        anchor,
                        offset,
                        reset_anchor: Some(anchor),
                        reset_offset: Some(offset),
                        reset_scale: Some(1.),
                        background_opacity: 0.,
                        background_radius: 0.,
                        // Fixed host previews keep their measured bounds.
                        editor_size: Some([hit.rect.w as f32, hit.rect.h as f32]),
                        width: 1.,
                        ..Card::default()
                    })
                })
                .collect();
            if let Some(editor) = &mut self.screens.touch.editor {
                editor
                    .reflow_factory(&cards)
                    .expect("measured touch controls retain their identities");
            } else {
                self.screens.touch.editor_saved = Some(self.screens.touch.saved.clone());
                self.screens.touch.editor = Some(
                    mod_ui::HudEditor::new(&Hud {
                        cards,
                        resizable: true,
                        allow_text_box_tools: true,
                        scale_range: Some(ui::mod_touch::TOUCH_CONTROL_SCALE),
                        ..Hud::default()
                    })
                    .expect("measured touch controls form a valid layout"),
                );
            }
            self.screens.touch.editor_viewport = Some((content, px, self.safe_area));
        }
        let translate = |key: &str| runtime.translation(key);
        let editor = self.screens.touch.editor.as_mut().expect("opened");
        let rollback = nodes.len();
        editor.paint(
            self.engine.as_deref(),
            &mut PaintFrame {
                layouts: &mut self.layouts,
                font: &self.font,
                metrics,
                solid_page: self.solid_texture_page,
                safe_area: self.safe_area,
                content,
                translate: &translate,
                language: runtime.text_generation(),
                now: self.clock.seconds(),
                nodes,
                next,
                renderers: &mut [],
            },
            view.settings_options
                .value(launcher::menu::settings_options::SettingId::ScreenAnimations)
                != 0,
        );
        let chrome = nodes.split_off(rollback);
        self.append_touch_controls(runtime, nodes, next, metrics, content)?;
        nodes.extend(chrome);
        // Editor previews must never become gameplay activation regions.
        self.screens.touch.frame = None;
        Ok(())
    }
    /// Last painted control rectangle in window-logical coordinates for scripted UI captures.
    #[cfg(any(test, feature = "test-support"))]
    pub fn touch_editor_bounds(&self, name: &str) -> Option<[f32; 4]> {
        let (_, (content, px, safe)) = self
            .screens
            .touch
            .base
            .as_ref()
            .zip(self.screens.touch.base_viewport)?;
        let _ = content;
        let (_, rect) = self
            .screens
            .touch
            .editor
            .as_ref()?
            .rectangles()
            .find(|(id, _)| *id == name)?;
        Some([
            safe.left() + rect[0] as f32 * px,
            safe.top() + rect[1] as f32 * px,
            rect[2] as f32 * px,
            rect[3] as f32 * px,
        ])
    }
    /// Last painted editing action in window-logical coordinates for scripted captures.
    #[cfg(any(test, feature = "test-support"))]
    pub fn touch_editor_action_bounds(&self, action: &str) -> Option<[f32; 4]> {
        self.screens.touch.editor.as_ref()?.action_bounds(action)
    }
    /// Editor card index of a placement name, which its `hud.resize:<index>:<corner>` handles
    /// carry, for scripted captures.
    #[cfg(any(test, feature = "test-support"))]
    pub fn touch_editor_card_index(&self, name: &str) -> Option<usize> {
        let editor = self.screens.touch.editor.as_ref()?;
        editor.draft().cards.iter().position(|card| card.id == name)
    }
    /// Current editor action, used to defer toolbar taps until the owning finger releases.
    pub fn touch_editor_action_at(&self, at: [f32; 2]) -> Option<String> {
        self.screens
            .touch
            .editor
            .as_ref()?
            .action_at(at)
            .map(str::to_owned)
    }
    /// Routes a single captured pointer in window-logical coordinates.
    pub fn touch_editor_pointer(&mut self, at: [f32; 2], pressed: bool, held: bool) {
        let action = self
            .screens
            .touch
            .editor
            .as_ref()
            .and_then(|editor| editor.action_at(at))
            .map(str::to_owned);
        if pressed && !held {
            match action.as_deref() {
                Some("hud.text_add") => {
                    self.add_touch_text_box();
                    return;
                }
                Some("hud.text_delete") => {
                    self.remove_selected_touch_text_box();
                    return;
                }
                Some("hud.font_down") => {
                    self.adjust_selected_touch_text_box(TextBoxAdjustment::FontDown);
                    return;
                }
                Some("hud.font_up") => {
                    self.adjust_selected_touch_text_box(TextBoxAdjustment::FontUp);
                    return;
                }
                Some("hud.text_bg") => {
                    self.adjust_selected_touch_text_box(TextBoxAdjustment::Background);
                    return;
                }
                Some("hud.text_mode") => {
                    let state = &mut self.screens.touch;
                    state.text_edit_mode = !state.text_edit_mode;
                    if let Some(editor) = &mut state.editor {
                        editor.set_text_keyboard(state.text_edit_mode);
                    }
                    return;
                }
                Some("hud.text_row_next") => {
                    if let Some(editor) = &mut self.screens.touch.editor {
                        let row = editor.draft().text_keyboard_row.wrapping_add(1) % 5;
                        editor.set_text_keyboard_row(row);
                    }
                    return;
                }
                Some("hud.text_space") => {
                    self.append_touch_keyboard_text(" ");
                    return;
                }
                Some("hud.text_backspace") => {
                    self.backspace_touch_keyboard_text();
                    return;
                }
                Some("hud.event_type") => {
                    self.screens.touch.selected_event_kind =
                        (self.screens.touch.selected_event_kind + 1) % 15;
                    self.update_selected_touch_event_label();
                    return;
                }
                Some("hud.event_add") => {
                    self.add_selected_touch_button_event();
                    return;
                }
                Some("hud.event_prev") => {
                    self.select_touch_button_event(-1);
                    return;
                }
                Some("hud.event_next") => {
                    self.select_touch_button_event(1);
                    return;
                }
                Some("hud.event_up") => {
                    self.move_selected_touch_button_event(-1);
                    return;
                }
                Some("hud.event_down") => {
                    self.move_selected_touch_button_event(1);
                    return;
                }
                Some("hud.event_delete") => {
                    let state = &mut self.screens.touch;
                    let Some(id) = state
                        .editor
                        .as_ref()
                        .and_then(mod_ui::HudEditor::selected_card_id)
                        .map(str::to_owned)
                    else {
                        return;
                    };
                    let len = state.saved.button_events(&id).len();
                    let index = state.selected_event_index.min(len.saturating_sub(1));
                    if len > 0 && state.saved.remove_button_event(&id, index) {
                        state.selected_event_index = index.min(len.saturating_sub(2));
                        self.update_selected_touch_event_label();
                    }
                    return;
                }
                Some("hud.text_done") => {
                    let state = &mut self.screens.touch;
                    let renamed = state.layer_rename_mode
                        && state.saved.rename_active_layer(&state.layer_rename_draft);
                    let profile_renamed =
                        state.profile_rename_mode
                            && state.saved.active_profile().map(str::to_owned).is_some_and(
                                |current| {
                                    state
                                        .saved
                                        .rename_profile(&current, &state.profile_rename_draft)
                                },
                            );
                    let label_changed = if state.button_label_edit_mode {
                        state
                            .editor
                            .as_ref()
                            .and_then(mod_ui::HudEditor::selected_card_id)
                            .map(str::to_owned)
                            .is_some_and(|id| {
                                state.saved.set_button_label(&id, &state.button_label_draft)
                            })
                    } else {
                        false
                    };
                    let event_value_changed = if state.event_value_edit_mode {
                        state
                            .editor
                            .as_ref()
                            .and_then(mod_ui::HudEditor::selected_card_id)
                            .map(str::to_owned)
                            .is_some_and(|id| {
                                state.saved.set_button_event_value(
                                    &id,
                                    state.selected_event_index,
                                    &state.event_value_draft,
                                )
                            })
                    } else {
                        false
                    };
                    state.layer_rename_mode = false;
                    state.profile_rename_mode = false;
                    state.button_label_edit_mode = false;
                    state.event_value_edit_mode = false;
                    state.text_edit_mode = false;
                    if let Some(editor) = &mut state.editor {
                        editor.set_text_keyboard(false);
                    }
                    if renamed || profile_renamed || label_changed || event_value_changed {
                        Self::invalidate_touch_layout_editor(state);
                        self.update_selected_touch_event_label();
                    }
                    return;
                }
                Some("hud.text_color") => {
                    self.adjust_selected_touch_text_box(TextBoxAdjustment::Color);
                    return;
                }
                Some("hud.button_font_down") => {
                    self.adjust_selected_touch_button_style(ButtonStyleAdjustment::FontDown);
                    return;
                }
                Some("hud.button_font_up") => {
                    self.adjust_selected_touch_button_style(ButtonStyleAdjustment::FontUp);
                    return;
                }
                Some("hud.button_color") => {
                    self.adjust_selected_touch_button_style(ButtonStyleAdjustment::Colors);
                    return;
                }
                Some("hud.button_border_color") => {
                    self.adjust_selected_touch_button_style(ButtonStyleAdjustment::BorderColor);
                    return;
                }
                Some("hud.button_text_color") => {
                    self.adjust_selected_touch_button_style(ButtonStyleAdjustment::TextColor);
                    return;
                }
                Some("hud.button_border_down") => {
                    self.adjust_selected_touch_button_style(ButtonStyleAdjustment::BorderDown);
                    return;
                }
                Some("hud.button_border_up") => {
                    self.adjust_selected_touch_button_style(ButtonStyleAdjustment::BorderUp);
                    return;
                }
                Some("hud.button_radius_down") => {
                    self.adjust_selected_touch_button_style(ButtonStyleAdjustment::RadiusDown);
                    return;
                }
                Some("hud.button_radius_up") => {
                    self.adjust_selected_touch_button_style(ButtonStyleAdjustment::RadiusUp);
                    return;
                }
                Some("hud.button_scale_down") => {
                    self.adjust_selected_touch_button_style(ButtonStyleAdjustment::ScaleDown);
                    return;
                }
                Some("hud.button_scale_up") => {
                    self.adjust_selected_touch_button_style(ButtonStyleAdjustment::ScaleUp);
                    return;
                }
                Some("hud.button_text") => {
                    self.begin_selected_touch_button_text_edit();
                    return;
                }
                Some("hud.event_value") => {
                    self.begin_selected_touch_event_value_edit();
                    return;
                }
                Some(action) if action.starts_with("hud.text_key_") => {
                    let key = action.strip_prefix("hud.text_key_").unwrap_or_default();
                    self.append_touch_keyboard_text(touch_keyboard_value(key));
                    return;
                }
                Some("hud.layout_add") => {
                    self.create_touch_layout_profile();
                    return;
                }
                Some("hud.layout_next") => {
                    self.next_touch_layout_profile();
                    return;
                }
                Some("hud.layout_delete") => {
                    self.delete_touch_layout_profile();
                    return;
                }
                Some("hud.layout_rename") => {
                    self.begin_selected_touch_profile_rename();
                    return;
                }
                Some("hud.layer_add") => {
                    self.create_touch_control_layer();
                    return;
                }
                Some("hud.layer_next") => {
                    self.next_touch_control_layer();
                    return;
                }
                Some("hud.layer_toggle") => {
                    if self.screens.touch.saved.toggle_active_layer_visibility() {
                        Self::invalidate_touch_layout_editor(&mut self.screens.touch);
                    }
                    return;
                }
                Some("hud.layer_mode") => {
                    if self.screens.touch.saved.cycle_active_layer_mode() {
                        Self::invalidate_touch_layout_editor(&mut self.screens.touch);
                        self.update_selected_touch_event_label();
                    }
                    return;
                }
                Some("hud.preview_device") => {
                    self.cycle_touch_layer_preview_device();
                    return;
                }
                Some("hud.preview_scene") => {
                    self.cycle_touch_layer_preview_scene();
                    return;
                }
                Some("hud.preview_reset") => {
                    self.reset_touch_layer_preview();
                    return;
                }
                Some("hud.layer_mouse") => {
                    if self
                        .screens
                        .touch
                        .saved
                        .toggle_active_layer_hide_when_mouse()
                    {
                        Self::invalidate_touch_layout_editor(&mut self.screens.touch);
                        self.update_selected_touch_event_label();
                    }
                    return;
                }
                Some("hud.layer_gamepad") => {
                    if self
                        .screens
                        .touch
                        .saved
                        .toggle_active_layer_hide_when_gamepad()
                    {
                        Self::invalidate_touch_layout_editor(&mut self.screens.touch);
                        self.update_selected_touch_event_label();
                    }
                    return;
                }
                Some("hud.layer_visibility") => {
                    if self.screens.touch.saved.cycle_active_layer_visibility() {
                        Self::invalidate_touch_layout_editor(&mut self.screens.touch);
                        self.update_selected_touch_event_label();
                    }
                    return;
                }
                Some("hud.layer_rename") => {
                    let state = &mut self.screens.touch;
                    let Some(active) = state.saved.active_layer().map(str::to_owned) else {
                        return;
                    };
                    state.layer_rename_draft = active;
                    state.layer_rename_mode = true;
                    state.text_edit_mode = true;
                    if let Some(editor) = &mut state.editor {
                        editor.set_text_keyboard(true);
                        editor.set_text_keyboard_row(0);
                    }
                    return;
                }
                Some("hud.layer_assign") => {
                    self.assign_selected_touch_control_to_layer();
                    return;
                }
                Some("hud.layer_unassign") => {
                    self.unassign_selected_touch_control_from_layer();
                    return;
                }
                Some("hud.layer_delete") => {
                    if self.screens.touch.saved.delete_active_layer() {
                        Self::invalidate_touch_layout_editor(&mut self.screens.touch);
                    }
                    return;
                }
                Some("hud.joy_deadzone_down") => {
                    self.screens.touch.saved.adjust_joystick_deadzone(-1);
                    Self::invalidate_touch_layout_editor(&mut self.screens.touch);
                    return;
                }
                Some("hud.joy_deadzone_up") => {
                    self.screens.touch.saved.adjust_joystick_deadzone(1);
                    Self::invalidate_touch_layout_editor(&mut self.screens.touch);
                    return;
                }
                Some("hud.joy_sensitivity_down") => {
                    self.screens.touch.saved.adjust_joystick_sensitivity(-1);
                    Self::invalidate_touch_layout_editor(&mut self.screens.touch);
                    return;
                }
                Some("hud.joy_sensitivity_up") => {
                    self.screens.touch.saved.adjust_joystick_sensitivity(1);
                    Self::invalidate_touch_layout_editor(&mut self.screens.touch);
                    return;
                }
                Some("hud.joy_reset") => {
                    self.screens.touch.saved.reset_joystick_settings();
                    Self::invalidate_touch_layout_editor(&mut self.screens.touch);
                    return;
                }
                Some("hud.joy_size_down") => {
                    self.adjust_touch_joystick_style(JoystickStyleAdjustment::SizeDown);
                    return;
                }
                Some("hud.joy_size_up") => {
                    self.adjust_touch_joystick_style(JoystickStyleAdjustment::SizeUp);
                    return;
                }
                Some("hud.joy_alpha_down") => {
                    self.adjust_touch_joystick_style(JoystickStyleAdjustment::AlphaDown);
                    return;
                }
                Some("hud.joy_alpha_up") => {
                    self.adjust_touch_joystick_style(JoystickStyleAdjustment::AlphaUp);
                    return;
                }
                Some("hud.joy_color") => {
                    self.adjust_touch_joystick_style(JoystickStyleAdjustment::Colors);
                    return;
                }
                Some("hud.joy_shape") => {
                    self.adjust_touch_joystick_style(JoystickStyleAdjustment::Shape);
                    return;
                }
                _ => {}
            }
        }
        if let Some(editor) = &mut self.screens.touch.editor {
            editor.host_pointer(at, pressed, held);
        }
        self.sync_touch_text_boxes_with_editor();
    }

    /// Creates a named layout snapshot while preserving edits to the previous active profile.
    fn create_touch_layout_profile(&mut self) {
        let state = &mut self.screens.touch;
        let mut serial = 1;
        let name = loop {
            let candidate = format!("Layout {serial}");
            if !state.saved.profile_names().contains(&candidate) {
                break candidate;
            }
            serial += 1;
        };
        if state.saved.create_profile(&name) {
            Self::invalidate_touch_layout_editor(state);
        }
    }

    /// Cycles through saved layouts in stable order.
    fn next_touch_layout_profile(&mut self) {
        let state = &mut self.screens.touch;
        let names = state.saved.profile_names();
        if names.is_empty() {
            self.create_touch_layout_profile();
            return;
        }
        let next = state
            .saved
            .active_profile()
            .and_then(|active| names.iter().position(|name| name == active))
            .map_or(0, |index| (index + 1) % names.len());
        if state.saved.switch_profile(&names[next]) {
            Self::invalidate_touch_layout_editor(state);
        }
    }

    /// Removes the active profile and retains its current arrangement as the default layout.
    fn delete_touch_layout_profile(&mut self) {
        let state = &mut self.screens.touch;
        if state.saved.delete_active_profile() {
            Self::invalidate_touch_layout_editor(state);
        }
    }

    fn invalidate_touch_layout_editor(state: &mut TouchControls) {
        state.catalog = None;
        state.base = None;
        state.base_viewport = None;
        state.editor_viewport = None;
    }

    fn create_touch_control_layer(&mut self) {
        let state = &mut self.screens.touch;
        let mut serial = 1;
        let name = loop {
            let candidate = format!("Layer {serial}");
            if !state.saved.layers().contains_key(&candidate) {
                break candidate;
            }
            serial += 1;
        };
        if state.saved.create_layer(&name) {
            Self::invalidate_touch_layout_editor(state);
        }
    }

    fn next_touch_control_layer(&mut self) {
        let state = &mut self.screens.touch;
        let names: Vec<_> = state.saved.layers().keys().cloned().collect();
        if names.is_empty() {
            self.create_touch_control_layer();
            return;
        }
        let next = state
            .saved
            .active_layer()
            .and_then(|active| names.iter().position(|name| name == active))
            .map_or(0, |index| (index + 1) % names.len());
        if state.saved.select_layer(&names[next]) {
            Self::invalidate_touch_layout_editor(state);
            self.update_selected_touch_event_label();
        }
    }

    fn unassign_selected_touch_control_from_layer(&mut self) {
        let state = &mut self.screens.touch;
        let Some(id) = state
            .editor
            .as_ref()
            .and_then(mod_ui::HudEditor::selected_card_id)
            .map(str::to_owned)
        else {
            return;
        };
        if state.saved.unassign_control_from_layer(&id) {
            Self::invalidate_touch_layout_editor(state);
            self.update_selected_touch_event_label();
        }
    }

    fn assign_selected_touch_control_to_layer(&mut self) {
        let state = &mut self.screens.touch;
        let Some(id) = state
            .editor
            .as_ref()
            .and_then(mod_ui::HudEditor::selected_card_id)
            .map(str::to_owned)
        else {
            return;
        };
        if state.saved.assign_to_active_layer(&id) {
            Self::invalidate_touch_layout_editor(state);
            self.update_selected_touch_event_label();
        }
    }

    fn add_selected_touch_button_event(&mut self) {
        let state = &mut self.screens.touch;
        let Some(id) = state
            .editor
            .as_ref()
            .and_then(mod_ui::HudEditor::selected_card_id)
            .map(str::to_owned)
        else {
            return;
        };
        if id.starts_with("textbox_") {
            return;
        }
        let event = launcher::menu::settings_options::touch_layout::TouchButtonEvent::from_index(
            state.selected_event_kind,
        );
        if state.saved.add_button_event(&id, event) {
            state.selected_event_index = state.saved.button_events(&id).len().saturating_sub(1);
            self.update_selected_touch_event_label();
            if event.requires_value() {
                self.begin_selected_touch_event_value_edit();
            }
        }
    }

    fn begin_selected_touch_profile_rename(&mut self) {
        let state = &mut self.screens.touch;
        let Some(active) = state.saved.active_profile().map(str::to_owned) else {
            return;
        };
        state.profile_rename_draft = active;
        state.profile_rename_mode = true;
        state.text_edit_mode = true;
        if let Some(editor) = &mut state.editor {
            editor.set_text_keyboard(true);
            editor.set_text_keyboard_row(0);
        }
    }

    fn begin_selected_touch_event_value_edit(&mut self) {
        let state = &mut self.screens.touch;
        let Some(id) = state
            .editor
            .as_ref()
            .and_then(mod_ui::HudEditor::selected_card_id)
            .map(str::to_owned)
        else {
            return;
        };
        let Some(event) = state
            .saved
            .button_events(&id)
            .get(state.selected_event_index)
        else {
            return;
        };
        if !event.requires_value() {
            return;
        }
        state.event_value_draft = state
            .saved
            .button_event_value(&id, state.selected_event_index)
            .to_owned();
        state.event_value_edit_mode = true;
        state.text_edit_mode = true;
        if let Some(editor) = &mut state.editor {
            editor.set_text_keyboard(true);
            editor.set_text_keyboard_row(0);
        }
    }

    fn select_touch_button_event(&mut self, direction: isize) {
        let state = &mut self.screens.touch;
        let Some(id) = state
            .editor
            .as_ref()
            .and_then(mod_ui::HudEditor::selected_card_id)
            .map(str::to_owned)
        else {
            return;
        };
        let len = state.saved.button_events(&id).len();
        if len == 0 {
            state.selected_event_index = 0;
            self.update_selected_touch_event_label();
            return;
        }
        let current = state.selected_event_index.min(len - 1);
        state.selected_event_index = if direction < 0 {
            current.saturating_sub(1)
        } else {
            (current + 1).min(len - 1)
        };
        self.update_selected_touch_event_label();
    }

    fn move_selected_touch_button_event(&mut self, direction: isize) {
        let state = &mut self.screens.touch;
        let Some(id) = state
            .editor
            .as_ref()
            .and_then(mod_ui::HudEditor::selected_card_id)
            .map(str::to_owned)
        else {
            return;
        };
        let len = state.saved.button_events(&id).len();
        if len < 2 {
            return;
        }
        let from = state.selected_event_index.min(len - 1);
        let to = if direction < 0 {
            from.saturating_sub(1)
        } else {
            (from + 1).min(len - 1)
        };
        if from != to && state.saved.move_button_event(&id, from, to) {
            state.selected_event_index = to;
            self.update_selected_touch_event_label();
        }
    }

    fn update_selected_touch_event_label(&mut self) {
        let state = &mut self.screens.touch;
        let Some(id) = state
            .editor
            .as_ref()
            .and_then(mod_ui::HudEditor::selected_card_id)
            .map(str::to_owned)
        else {
            return;
        };
        let Some(card) = state
            .editor
            .as_ref()
            .and_then(|editor| editor.draft().cards.iter().find(|card| card.id == id))
        else {
            return;
        };
        let base = card
            .editor_label
            .split(" [Events:")
            .next()
            .unwrap_or(&card.editor_label)
            .split(" [Next:")
            .next()
            .unwrap_or(&card.editor_label)
            .split(" [Layer:")
            .next()
            .unwrap_or(&card.editor_label)
            .to_owned();
        let sequence = state
            .saved
            .button_events(&id)
            .iter()
            .enumerate()
            .map(|(index, event)| {
                if event.requires_value() {
                    format!(
                        "{}: {}",
                        event.label(),
                        state.saved.button_event_value(&id, index)
                    )
                } else {
                    event.label().to_owned()
                }
            })
            .collect::<Vec<_>>()
            .join(" → ");
        let next = launcher::menu::settings_options::touch_layout::TouchButtonEvent::from_index(
            state.selected_event_kind,
        )
        .label();
        let selected = if state.saved.button_events(&id).is_empty() {
            "none".to_owned()
        } else {
            format!(
                "{}/{}",
                state
                    .selected_event_index
                    .min(state.saved.button_events(&id).len() - 1)
                    + 1,
                state.saved.button_events(&id).len()
            )
        };
        let layer = state
            .saved
            .assigned_layer(&id)
            .map(|name| {
                let condition = state.saved.layer_condition(name);
                format!(
                    " [Layer: {name} / {} / {} / mouse hidden:{} / gamepad hidden:{}]",
                    state.saved.layer_mode(name).label(),
                    condition.visibility.label(),
                    condition.hide_when_mouse,
                    condition.hide_when_gamepad
                )
            })
            .unwrap_or_default();
        let label = if sequence.is_empty() {
            format!("{base}{layer} [Next: {next}] [Selected: {selected}]")
        } else {
            format!("{base}{layer} [Events: {sequence}] [Next: {next}] [Selected: {selected}]")
        };
        if let Some(editor) = &mut state.editor {
            editor.set_card_editor_label(&id, &label);
        }
    }

    fn append_touch_keyboard_text(&mut self, text: &str) {
        if self.screens.touch.profile_rename_mode {
            if text.is_empty() {
                return;
            }
            let state = &mut self.screens.touch;
            let remaining = 32_usize.saturating_sub(state.profile_rename_draft.chars().count());
            let accepted: String = text
                .chars()
                .filter(|character| {
                    character.is_ascii_alphanumeric() || matches!(character, ' ' | '_' | '-')
                })
                .take(remaining)
                .collect();
            state.profile_rename_draft.push_str(&accepted);
        } else if self.screens.touch.layer_rename_mode {
            if text.is_empty() {
                return;
            }
            let state = &mut self.screens.touch;
            let remaining = 32_usize.saturating_sub(state.layer_rename_draft.chars().count());
            let accepted: String = text
                .chars()
                .filter(|character| {
                    character.is_ascii_alphanumeric() || matches!(character, ' ' | '_' | '-')
                })
                .take(remaining)
                .collect();
            state.layer_rename_draft.push_str(&accepted);
        } else if self.screens.touch.event_value_edit_mode {
            let state = &mut self.screens.touch;
            let remaining = 256_usize.saturating_sub(state.event_value_draft.chars().count());
            state.event_value_draft.extend(text.chars().take(remaining));
        } else if self.screens.touch.button_label_edit_mode {
            let state = &mut self.screens.touch;
            let remaining = 96_usize.saturating_sub(state.button_label_draft.chars().count());
            state
                .button_label_draft
                .extend(text.chars().take(remaining));
        } else {
            self.append_selected_touch_text_box_text(text);
        }
    }

    fn backspace_touch_keyboard_text(&mut self) {
        if self.screens.touch.profile_rename_mode {
            self.screens.touch.profile_rename_draft.pop();
        } else if self.screens.touch.layer_rename_mode {
            self.screens.touch.layer_rename_draft.pop();
        } else if self.screens.touch.event_value_edit_mode {
            self.screens.touch.event_value_draft.pop();
        } else if self.screens.touch.button_label_edit_mode {
            self.screens.touch.button_label_draft.pop();
        } else {
            self.backspace_selected_touch_text_box();
        }
    }

    fn begin_selected_touch_button_text_edit(&mut self) {
        let state = &mut self.screens.touch;
        let Some(id) = state
            .editor
            .as_ref()
            .and_then(mod_ui::HudEditor::selected_card_id)
            .map(str::to_owned)
        else {
            return;
        };
        if !(id.starts_with("custom_")
            || ui::mod_touch::is_placement_name(&id)
            || BUILTIN_BUTTON_STYLES.contains(&id.as_str()))
        {
            return;
        }
        let fallback = if let Some(slot) = id
            .strip_prefix("custom_")
            .and_then(|slot| slot.parse::<usize>().ok())
        {
            state
                .custom_buttons
                .iter()
                .find(|button| button.slot == slot)
                .map(|button| button.label.to_owned())
        } else if let Some(button) = state
            .mod_buttons
            .iter()
            .find(|button| ui::mod_touch::placement_name(&button.id) == id)
        {
            Some(button.label.clone())
        } else {
            Some(builtin_label(&id).to_owned())
        };
        state.button_label_draft = state
            .saved
            .button_label(&id)
            .map(str::to_owned)
            .or(fallback)
            .unwrap_or_default();
        state.button_label_edit_mode = true;
        state.text_edit_mode = true;
        if let Some(editor) = &mut state.editor {
            editor.set_text_keyboard(true);
            editor.set_text_keyboard_row(0);
        }
    }

    fn append_selected_touch_text_box_text(&mut self, text: &str) {
        if text.is_empty() || text.chars().any(char::is_control) {
            return;
        }
        let state = &mut self.screens.touch;
        let Some(id) = state
            .editor
            .as_ref()
            .and_then(mod_ui::HudEditor::selected_card_id)
            .and_then(|id| id.strip_prefix("textbox_"))
            .map(str::to_owned)
        else {
            return;
        };
        let Some(mut widget) = state.saved.text_boxes().get(&id).cloned() else {
            return;
        };
        let remaining = 96_usize.saturating_sub(widget.label.chars().count());
        widget.label.extend(text.chars().take(remaining));
        if state.saved.set_text_box(&id, widget) {
            Self::invalidate_touch_layout_editor(state);
        }
    }

    fn backspace_selected_touch_text_box(&mut self) {
        let state = &mut self.screens.touch;
        let Some(id) = state
            .editor
            .as_ref()
            .and_then(mod_ui::HudEditor::selected_card_id)
            .and_then(|id| id.strip_prefix("textbox_"))
            .map(str::to_owned)
        else {
            return;
        };
        let Some(mut widget) = state.saved.text_boxes().get(&id).cloned() else {
            return;
        };
        if widget.label.chars().count() > 1 {
            widget.label.pop();
            if state.saved.set_text_box(&id, widget) {
                Self::invalidate_touch_layout_editor(state);
            }
        }
    }

    /// Adds a default text widget to the live draft; it is committed only when Save is pressed.
    fn add_touch_text_box(&mut self) {
        use launcher::menu::settings_options::touch_layout::{
            TouchTextBox, text_box_placement_name,
        };
        let state = &mut self.screens.touch;
        if state.editor.is_none() {
            return;
        }
        let mut serial = 1;
        while state
            .saved
            .text_boxes()
            .contains_key(&format!("text_{serial:04}"))
        {
            serial += 1;
        }
        let id = format!("text_{serial:04}");
        let widget = TouchTextBox::default();
        if !state.saved.set_text_box(&id, widget.clone()) {
            return;
        }
        let index = state.saved.text_boxes().len().saturating_sub(1);
        let card = Card {
            id: text_box_placement_name(&id),
            editor_label: widget.label.clone(),
            editor_size: Some([f32::from(widget.width), f32::from(widget.height)]),
            anchor: ui::mod_hud::Anchor::TopCenter,
            offset: [-48., 72. + index as f32 * 34.],
            background_opacity: 0.,
            width: f32::from(widget.width),
            ..Card::default()
        };
        if state
            .editor
            .as_mut()
            .is_none_or(|editor| editor.add_card(card).is_err())
        {
            state.saved.remove_text_box(&id);
            return;
        }
        state.catalog = None;
        state.base = None;
        state.base_viewport = None;
        state.editor_viewport = None;
    }

    /// Deletes only a selected text widget; built-in and mod controls remain protected.
    fn remove_selected_touch_text_box(&mut self) {
        let state = &mut self.screens.touch;
        let Some(card_id) = state
            .editor
            .as_ref()
            .and_then(mod_ui::HudEditor::selected_card_id)
            .map(str::to_owned)
        else {
            return;
        };
        let Some(id) = card_id.strip_prefix("textbox_") else {
            return;
        };
        let id = id.to_owned();
        if state.saved.remove_text_box(&id)
            && state
                .editor
                .as_mut()
                .is_some_and(|editor| editor.remove_card(&card_id))
        {
            state.catalog = None;
            state.base = None;
            state.base_viewport = None;
            state.editor_viewport = None;
        }
    }

    /// Adjusts the independent movement joystick appearance.
    fn adjust_touch_joystick_style(&mut self, adjustment: JoystickStyleAdjustment) {
        use launcher::menu::settings_options::touch_layout::TouchJoystickShape;
        let state = &mut self.screens.touch;
        let mut style = state.saved.joystick_style();
        match adjustment {
            JoystickStyleAdjustment::SizeDown => {
                style.knob_size = style.knob_size.saturating_sub(5).max(20);
            }
            JoystickStyleAdjustment::SizeUp => {
                style.knob_size = style.knob_size.saturating_add(5).min(100);
            }
            JoystickStyleAdjustment::AlphaDown => {
                style.alpha = style.alpha.saturating_sub(10);
            }
            JoystickStyleAdjustment::AlphaUp => {
                style.alpha = style.alpha.saturating_add(10).min(100);
            }
            JoystickStyleAdjustment::Colors => {
                const PALETTE: [[u8; 4]; 5] = [
                    [255; 4],
                    [120, 210, 255, 255],
                    [255, 210, 90, 255],
                    [130, 235, 160, 255],
                    [255, 130, 150, 255],
                ];
                let index = PALETTE
                    .iter()
                    .position(|color| *color == style.background_color)
                    .map_or(1, |index| (index + 1) % PALETTE.len());
                style.background_color = PALETTE[index];
                style.knob_color = PALETTE[(index + 1) % PALETTE.len()];
            }
            JoystickStyleAdjustment::Shape => {
                let shape = if style.background_shape == TouchJoystickShape::Round {
                    TouchJoystickShape::Square
                } else {
                    TouchJoystickShape::Round
                };
                style.background_shape = shape;
                style.knob_shape = shape;
            }
        }
        if state.saved.set_joystick_style(style) {
            Self::invalidate_touch_layout_editor(state);
        }
    }

    /// Applies a bounded appearance change to the selected player-created button.
    fn adjust_selected_touch_button_style(&mut self, adjustment: ButtonStyleAdjustment) {
        let state = &mut self.screens.touch;
        let Some(id) = state
            .editor
            .as_ref()
            .and_then(mod_ui::HudEditor::selected_card_id)
            .map(str::to_owned)
        else {
            return;
        };
        if !(id.starts_with("custom_") || ui::mod_touch::is_placement_name(&id)) {
            return;
        }
        let mut style = state.saved.button_style(&id);
        match adjustment {
            ButtonStyleAdjustment::FontDown => {
                style.font_size = style.font_size.saturating_sub(1).max(6);
            }
            ButtonStyleAdjustment::FontUp => {
                style.font_size = style.font_size.saturating_add(1).min(32);
            }
            ButtonStyleAdjustment::Colors => {
                const PALETTE: [[u8; 4]; 5] = [
                    [255, 255, 255, 255],
                    [120, 210, 255, 255],
                    [255, 210, 90, 255],
                    [130, 235, 160, 255],
                    [255, 130, 150, 255],
                ];
                let index = PALETTE
                    .iter()
                    .position(|color| *color == style.released_color)
                    .map_or(1, |index| (index + 1) % PALETTE.len());
                style.released_color = PALETTE[index];
                style.pressed_color = PALETTE[(index + 1) % PALETTE.len()];
                style.text_color = [255; 4];
                style.pressed_text_color = [255; 4];
            }
            ButtonStyleAdjustment::BorderColor => {
                const PALETTE: [[u8; 4]; 5] = [
                    [0, 0, 0, 0],
                    [30, 30, 30, 255],
                    [120, 210, 255, 255],
                    [255, 210, 90, 255],
                    [255, 130, 150, 255],
                ];
                let index = PALETTE
                    .iter()
                    .position(|color| *color == style.border_color)
                    .map_or(1, |index| (index + 1) % PALETTE.len());
                style.border_color = PALETTE[index];
            }
            ButtonStyleAdjustment::TextColor => {
                const PALETTE: [[u8; 4]; 4] = [
                    [0, 0, 0, 255],
                    [255, 255, 255, 255],
                    [120, 210, 255, 255],
                    [255, 210, 90, 255],
                ];
                let index = PALETTE
                    .iter()
                    .position(|color| *color == style.text_color)
                    .map_or(1, |index| (index + 1) % PALETTE.len());
                style.text_color = PALETTE[index];
                style.pressed_text_color = PALETTE[(index + 1) % PALETTE.len()];
            }
            ButtonStyleAdjustment::BorderDown => {
                style.border_width = style.border_width.saturating_sub(1);
            }
            ButtonStyleAdjustment::BorderUp => {
                style.border_width = style.border_width.saturating_add(1).min(8);
            }
            ButtonStyleAdjustment::RadiusDown => {
                style.corner_radius = style.corner_radius.saturating_sub(1);
            }
            ButtonStyleAdjustment::RadiusUp => {
                style.corner_radius = style.corner_radius.saturating_add(1).min(16);
            }
            ButtonStyleAdjustment::ScaleDown => {
                style.pressed_scale = style.pressed_scale.saturating_sub(2).max(80);
            }
            ButtonStyleAdjustment::ScaleUp => {
                style.pressed_scale = style.pressed_scale.saturating_add(2).min(100);
            }
        }
        if state.saved.set_button_style(&id, style) {
            Self::invalidate_touch_layout_editor(state);
        }
    }

    /// Applies a bounded style change to the selected authored text widget.
    fn adjust_selected_touch_text_box(&mut self, adjustment: TextBoxAdjustment) {
        let state = &mut self.screens.touch;
        let Some(card_id) = state
            .editor
            .as_ref()
            .and_then(mod_ui::HudEditor::selected_card_id)
            .map(str::to_owned)
        else {
            return;
        };
        let Some(id) = card_id.strip_prefix("textbox_") else {
            return;
        };
        let Some(mut widget) = state.saved.text_boxes().get(id).cloned() else {
            return;
        };
        match adjustment {
            TextBoxAdjustment::FontDown => {
                widget.font_size = widget.font_size.saturating_sub(2).max(6)
            }
            TextBoxAdjustment::FontUp => {
                widget.font_size = widget.font_size.saturating_add(2).min(48)
            }
            TextBoxAdjustment::Background => {
                widget.background = if widget.background[3] > 0 {
                    [0, 0, 0, 0]
                } else {
                    [24, 28, 36, 210]
                };
            }
            TextBoxAdjustment::Color => {
                widget.foreground = if widget.foreground == [255; 4] {
                    [120, 210, 255, 255]
                } else if widget.foreground == [120, 210, 255, 255] {
                    [255, 210, 90, 255]
                } else {
                    [255; 4]
                };
            }
        }
        if state.saved.set_text_box(id, widget) {
            state.catalog = None;
            state.base = None;
            state.base_viewport = None;
            state.editor_viewport = None;
        }
    }

    /// Synchronizes text-box definitions with editor history after add, delete, undo or redo.
    fn sync_touch_text_boxes_with_editor(&mut self) {
        use launcher::menu::settings_options::touch_layout::TouchTextBox;
        let Some(editor) = self.screens.touch.editor.as_ref() else {
            return;
        };
        let ids: std::collections::BTreeSet<String> = editor
            .draft()
            .cards
            .iter()
            .filter_map(|card| card.id.strip_prefix("textbox_").map(str::to_owned))
            .collect();
        let state = &mut self.screens.touch;
        let removed: Vec<_> = state
            .saved
            .text_boxes()
            .keys()
            .filter(|id| !ids.contains(*id))
            .cloned()
            .collect();
        let mut changed = false;
        for id in removed {
            changed |= state.saved.remove_text_box(&id);
        }
        for id in ids {
            if !state.saved.text_boxes().contains_key(&id) {
                changed |= state.saved.set_text_box(&id, TouchTextBox::default());
            }
        }
        if changed {
            state.catalog = None;
            state.base = None;
            state.base_viewport = None;
            state.editor_viewport = None;
        }
    }
    /// Cancels a finger independently from Save/Cancel for the whole draft.
    /// Whether the layout editor was open to cancel its pointer.
    pub fn cancel_touch_editor_pointer(&mut self) -> bool {
        if let Some(editor) = &mut self.screens.touch.editor {
            editor.cancel_pointer();
            return true;
        }
        false
    }
    /// Samples Shift independently of key repetition for continuous snap bypass.
    pub fn touch_editor_modifiers(&mut self, modifiers: ui::mod_panel::FieldModifiers) {
        if let Some(editor) = &mut self.screens.touch.editor {
            editor.set_snap_bypass(modifiers.shift);
        }
    }
    /// Routes editor shortcuts or edits the active text target without sending keys to gameplay.
    pub fn touch_editor_key(&mut self, key: &str, modifiers: ui::mod_panel::FieldModifiers) {
        let state = &self.screens.touch;
        let text_target_active = state.layer_rename_mode
            || state.profile_rename_mode
            || state.button_label_edit_mode
            || state.event_value_edit_mode
            || state
                .editor
                .as_ref()
                .and_then(mod_ui::HudEditor::selected_card_id)
                .is_some_and(|id| id.starts_with("textbox_"));
        if state.text_edit_mode
            && text_target_active
            && !modifiers.control
            && !modifiers.alt
            && !modifiers.super_key
        {
            if key == "Backspace" || key == "Delete" {
                self.backspace_touch_keyboard_text();
            } else if key == "Escape" {
                let state = &mut self.screens.touch;
                state.text_edit_mode = false;
                state.layer_rename_mode = false;
                state.profile_rename_mode = false;
                state.button_label_edit_mode = false;
                state.event_value_edit_mode = false;
                if let Some(editor) = &mut state.editor {
                    editor.set_text_keyboard(false);
                }
            } else if key.chars().count() == 1 && !key.chars().any(char::is_control) {
                self.append_touch_keyboard_text(key);
            } else {
                return;
            }
            return;
        }
        if let Some(editor) = &mut self.screens.touch.editor {
            editor.host_key(key, modifiers);
        }
    }
    /// Drops an abandoned settings surface and all retained input geometry.
    /// Whether the editor was open or left anything to install.
    pub fn close_touch_editor(&mut self) -> bool {
        let state = &mut self.screens.touch;
        let mut changed = state.editor.take().is_some() | state.editor_viewport.take().is_some();
        changed |= std::mem::replace(&mut state.text_edit_mode, false);
        changed |= std::mem::replace(&mut state.layer_rename_mode, false);
        changed |= std::mem::replace(&mut state.profile_rename_mode, false);
        changed |= std::mem::replace(&mut state.button_label_edit_mode, false);
        changed |= std::mem::replace(&mut state.event_value_edit_mode, false);
        changed |= state.preview_operation.take().is_some();
        changed |= state.preview_game_state.take().is_some();
        state.operation = state.actual_operation;
        state.game_state = state.actual_game_state;
        state.layer_rename_draft.clear();
        state.profile_rename_draft.clear();
        state.button_label_draft.clear();
        state.event_value_draft.clear();
        state.selected_event_kind = 0;
        state.selected_event_index = 0;
        if let Some(saved) = state.editor_saved.take() {
            state.saved = saved;
            state.base = None;
            state.base_viewport = None;
            state.catalog = None;
            changed = true;
        }
        if let Some(buttons) = state.deferred_mod_buttons.take() {
            state.install_mod_buttons(buttons.iter().map(|(owner, button)| (*owner, button)));
            changed = true;
        }
        changed
    }
    /// A completed transaction: Save returns its layout; Cancel returns no replacement.
    pub fn take_touch_editor_result(&mut self) -> Option<Option<TouchLayout>> {
        let result = self.screens.touch.editor.as_mut()?.take_result()?;
        let layout = result.saved.then(|| {
            // Placements of mod buttons not presented now survive the replacement.
            let mut layout = self.screens.touch.saved.clone();
            layout.retain(|name| {
                (ui::mod_touch::is_placement_name(name)
                    || launcher::menu::settings_options::touch_layout::is_custom_placement_name(
                        name,
                    ))
                    && !result
                        .placements
                        .iter()
                        .any(|placement| placement.id == name)
            });
            {
                for placement in result.placements {
                    if let Some(position) = placement.position {
                        let factory = self
                            .screens
                            .touch
                            .base
                            .as_ref()
                            .zip(self.screens.touch.base_viewport)
                            .and_then(|(base, (content, px, _))| {
                                base.hits
                                    .iter()
                                    .find(|hit| {
                                        hit.pressed
                                            .as_deref()
                                            .and_then(|p| p.strip_prefix("cinnabar.touch."))
                                            .and_then(|name| {
                                                mod_buttons::placement_name(
                                                    &self.screens.touch.mod_buttons,
                                                    name,
                                                )
                                            })
                                            .as_deref()
                                            == Some(placement.id.as_str())
                                    })
                                    .map(|hit| {
                                        [hit.rect.x, hit.rect.y].into_iter().enumerate().all(
                                            |(axis, at)| {
                                                let size =
                                                    if axis == 0 { hit.rect.w } else { hit.rect.h };
                                                let travel =
                                                    (f64::from(content[axis] / px) - size).max(0.);
                                                (f64::from(position[axis]) * travel - at).abs()
                                                    < 0.01
                                            },
                                        )
                                    })
                            });
                        if factory != Some(true) || placement.scale != 1. {
                            layout.set_scaled(&placement.id, position, placement.scale);
                        }
                    }
                }
            }
            layout
        });
        if let Some(layout) = &layout {
            self.screens.touch.saved = layout.clone();
            self.screens.touch.editor_saved = None;
            self.screens.touch.base = None;
            self.screens.touch.base_viewport = None;
        }
        self.close_touch_editor();
        Some(layout)
    }
}

/// Converts the keyboard action suffix to the character printed on the key.
fn touch_keyboard_value(key: &str) -> &str {
    match key {
        "period" => ".",
        "comma" => ",",
        "exclamation" => "!",
        "question" => "?",
        "hyphen" => "-",
        "underscore" => "_",
        "plus" => "+",
        "equals" => "=",
        "colon" => ":",
        "semicolon" => ";",
        "leftparen" => "(",
        "rightparen" => ")",
        "leftbracket" => "[",
        "rightbracket" => "]",
        _ => key,
    }
}

#[derive(Clone, Copy)]
enum JoystickStyleAdjustment {
    SizeDown,
    SizeUp,
    AlphaDown,
    AlphaUp,
    Colors,
    Shape,
}

#[derive(Clone, Copy)]
enum ButtonStyleAdjustment {
    FontDown,
    FontUp,
    Colors,
    BorderColor,
    TextColor,
    BorderDown,
    BorderUp,
    RadiusDown,
    RadiusUp,
    ScaleDown,
    ScaleUp,
}

#[derive(Clone, Copy)]
enum TextBoxAdjustment {
    FontDown,
    FontUp,
    Background,
    Color,
}

/// Editor captions of the authored controls.
fn builtin_label(name: &str) -> &str {
    match name {
        "joystick" => "Joystick",
        "dpad" => "D-Pad",
        "menu" => "Pause",
        "chat" => "Chat",
        "utilities" => "Menu",
        "jump" => "Jump",
        "sprint" => "Sprint",
        "sneak" => "Sneak",
        "attack" => "Attack",
        "use" => "Use",
        _ => name,
    }
}
