//! Expanded Quick Access app/command launcher tab with search, `+ Add` / `Browse`,
//! async `TextureHandle` app icons, and drag-to-reorder.
#![allow(dead_code)]

use egui::{pos2, vec2, Align2, Color32, CornerRadius, Id, Image, Rect, Sense, Ui};

use crate::gpu::egui_pass::TextureRegistry;
use crate::state::{AppState, TextFocusTarget, PAD, QUICK_CMD_LIMIT};
use crate::tasks::{filter_quick_items, QuickItem};
use crate::ui::theme::{
    font_medium, font_regular, with_alpha, BLUE, CARD_BG, PILL_BG, SECONDARY, TERTIARY, WHITE,
};
use crate::ui::{styled_text_input, UiActions};

/// Draws the Quick Access tab inside `content_rect`.
/// Returns `true` if any Quick Access `TextEdit` holds keyboard focus this frame.
pub(crate) fn draw_quick_tab(
    ui: &mut Ui,
    state: &mut AppState,
    content_rect: Rect,
    alpha: f32,
    textures: &TextureRegistry,
    actions: &mut UiActions,
) -> bool {
    if alpha <= 0.01 {
        return false;
    }

    let pad = PAD as f32;
    let mut text_focused = false;

    if state.quick_add_mode {
        let top_y = content_rect.top() + 10.0;
        ui.painter().text(
            pos2(content_rect.left() + pad, top_y + 9.0),
            Align2::LEFT_CENTER,
            "Add quick shortcut",
            font_medium(12.5),
            with_alpha(WHITE, alpha),
        );

        // Name input
        let name_rect = Rect::from_min_size(
            pos2(content_rect.left() + pad, top_y + 28.0),
            vec2(content_rect.width() - pad * 2.0, 28.0),
        );
        let req_name = state.request_text_focus == Some(TextFocusTarget::QuickName);
        if req_name {
            state.request_text_focus = None;
        }
        let (name_resp, name_enter) = styled_text_input(
            ui,
            Id::unique("wisp_quick_name_input"),
            name_rect,
            &mut state.quick_name_input,
            "Name (e.g. VS Code)",
            64,
            alpha,
            req_name,
        );
        if name_resp.has_focus() {
            text_focused = true;
            state.text_focus = TextFocusTarget::QuickName;
        }

        // Command/path input + Browse button
        let browse_w = 64.0f32;
        let cmd_rect = Rect::from_min_size(
            pos2(content_rect.left() + pad, name_rect.bottom() + 8.0),
            vec2(content_rect.width() - pad * 2.0 - browse_w - 6.0, 28.0),
        );
        let req_cmd = state.request_text_focus == Some(TextFocusTarget::QuickCmd);
        if req_cmd {
            state.request_text_focus = None;
        }
        let (cmd_resp, cmd_enter) = styled_text_input(
            ui,
            Id::unique("wisp_quick_cmd_input"),
            cmd_rect,
            &mut state.quick_cmd_input,
            "Command, URL, or path…",
            QUICK_CMD_LIMIT,
            alpha,
            req_cmd,
        );
        if cmd_resp.has_focus() {
            text_focused = true;
            state.text_focus = TextFocusTarget::QuickCmd;
        }

        let browse_rect = Rect::from_min_size(
            pos2(cmd_rect.right() + 6.0, cmd_rect.top()),
            vec2(browse_w, 28.0),
        );
        let browse_resp = ui.interact(browse_rect, Id::unique("wisp_quick_browse"), Sense::click());
        ui.painter().rect_filled(
            browse_rect,
            CornerRadius::same(10),
            with_alpha(
                PILL_BG,
                (if browse_resp.hovered() { 1.0 } else { 0.80 }) * alpha,
            ),
        );
        ui.painter().text(
            browse_rect.center(),
            Align2::CENTER_CENTER,
            "Browse",
            font_medium(11.0),
            with_alpha(WHITE, alpha),
        );
        if browse_resp.clicked() && !state.modal_dialog_open {
            actions.open_quick_browse = true;
        }

        // Bottom Cancel + Save buttons
        let btn_y = content_rect.bottom() - 24.0;
        let save_rect = Rect::from_center_size(
            pos2(content_rect.right() - pad - 32.0, btn_y),
            vec2(64.0, 26.0),
        );
        let cancel_rect =
            Rect::from_center_size(pos2(save_rect.left() - 38.0, btn_y), vec2(64.0, 26.0));
        let save_resp = ui.interact(save_rect, Id::unique("wisp_quick_add_save"), Sense::click());
        let cancel_resp = ui.interact(
            cancel_rect,
            Id::unique("wisp_quick_add_cancel"),
            Sense::click(),
        );
        let can_save =
            !state.quick_name_input.trim().is_empty() && !state.quick_cmd_input.trim().is_empty();

        ui.painter().rect_filled(
            cancel_rect,
            CornerRadius::same(13),
            with_alpha(
                PILL_BG,
                (if cancel_resp.hovered() { 1.0 } else { 0.75 }) * alpha,
            ),
        );
        ui.painter().text(
            cancel_rect.center(),
            Align2::CENTER_CENTER,
            "Cancel",
            font_medium(11.5),
            with_alpha(SECONDARY, alpha),
        );
        ui.painter().rect_filled(
            save_rect,
            CornerRadius::same(13),
            with_alpha(if can_save { BLUE } else { PILL_BG }, alpha),
        );
        ui.painter().text(
            save_rect.center(),
            Align2::CENTER_CENTER,
            "Add",
            font_medium(11.5),
            with_alpha(if can_save { WHITE } else { TERTIARY }, alpha),
        );

        let escape = ui.input(|i| i.key_pressed(egui::Key::Escape));
        if cancel_resp.clicked() || escape {
            state.quick_add_mode = false;
            state.quick_name_input.clear();
            state.quick_cmd_input.clear();
            text_focused = false;
        } else if (save_resp.clicked() || name_enter || cmd_enter) && can_save {
            state.quick_items.push(QuickItem {
                name: state.quick_name_input.trim().to_string(),
                command: state.quick_cmd_input.trim().to_string(),
            });
            state.quick_name_input.clear();
            state.quick_cmd_input.clear();
            state.quick_add_mode = false;
            actions.quick_changed = true;
            text_focused = false;
        }
        return text_focused;
    }

    // Normal mode: Search bar + "+ Add" button
    let search_rect = Rect::from_min_size(
        pos2(content_rect.left() + pad, content_rect.top() + 10.0),
        vec2(content_rect.width() - pad * 2.0 - 54.0, 28.0),
    );
    let req_search = state.request_text_focus == Some(TextFocusTarget::QuickSearch);
    if req_search {
        state.request_text_focus = None;
    }
    let (search_resp, search_enter) = styled_text_input(
        ui,
        Id::unique("wisp_quick_search_input"),
        search_rect,
        &mut state.quick_search,
        "Search apps or commands…",
        80,
        alpha,
        req_search,
    );
    if search_resp.has_focus() {
        text_focused = true;
        state.text_focus = TextFocusTarget::QuickSearch;
    }

    let add_rect = Rect::from_min_size(
        pos2(search_rect.right() + 6.0, search_rect.top()),
        vec2(48.0, 28.0),
    );
    let add_resp = ui.interact(add_rect, Id::unique("wisp_quick_open_add"), Sense::click());
    ui.painter().rect_filled(
        add_rect,
        CornerRadius::same(10),
        with_alpha(
            PILL_BG,
            (if add_resp.hovered() { 1.0 } else { 0.78 }) * alpha,
        ),
    );
    ui.painter().text(
        add_rect.center(),
        Align2::CENTER_CENTER,
        "+ Add",
        font_medium(11.0),
        with_alpha(WHITE, alpha),
    );
    if add_resp.clicked() {
        state.quick_add_mode = true;
        state.quick_name_input.clear();
        state.quick_cmd_input.clear();
        state.request_text_focus = Some(TextFocusTarget::QuickName);
    }

    // Filtered list (clone lightweight pairs so we can mutate reorder/delete cleanly after loop)
    let filtered: Vec<(usize, String, String)> = {
        let matches = filter_quick_items(&state.quick_items, &state.quick_search);
        matches
            .into_iter()
            .filter_map(|m| {
                state
                    .quick_items
                    .iter()
                    .position(|x| x.name == m.name && x.command == m.command)
                    .map(|orig| (orig, m.name.clone(), m.command.clone()))
            })
            .collect()
    };

    // Pressing Enter in search launches the first match (or the typed command directly if no match)
    if search_enter {
        if let Some((_, _, cmd)) = filtered.first() {
            actions.launch_quick_cmd = Some(cmd.clone());
        } else if !state.quick_search.trim().is_empty() {
            actions.launch_quick_cmd = Some(state.quick_search.trim().to_string());
        }
    }

    let list_rect = Rect::from_min_max(
        pos2(content_rect.left() + pad, search_rect.bottom() + 8.0),
        pos2(content_rect.right() - pad, content_rect.bottom() - 10.0),
    );
    if filtered.is_empty() {
        ui.painter().text(
            list_rect.center(),
            Align2::CENTER_CENTER,
            "No matching shortcuts",
            font_regular(12.0),
            with_alpha(TERTIARY, alpha),
        );
        return text_focused;
    }

    let mut delete_orig: Option<usize> = None;
    let mut swap_pair: Option<(usize, usize)> = None;
    let can_reorder = state.quick_search.trim().is_empty();

    ui.scope_builder(egui::UiBuilder::new().max_rect(list_rect), |ui| {
        egui::ScrollArea::vertical()
            .id_salt("wisp_quick_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let row_h = 34.0f32;
                for (vis_idx, (orig_idx, name, cmd)) in filtered.iter().enumerate() {
                    let (row_rect, row_resp) = ui.allocate_exact_size(
                        vec2(list_rect.width(), row_h),
                        Sense::click_and_drag(),
                    );
                    ui.painter().rect_filled(
                        row_rect,
                        CornerRadius::same(9),
                        with_alpha(
                            if row_resp.hovered() || row_resp.dragged() {
                                PILL_BG
                            } else {
                                CARD_BG
                            },
                            0.74 * alpha,
                        ),
                    );

                    // Icon or monogram badge
                    let icon_rect = Rect::from_min_size(
                        pos2(row_rect.left() + 8.0, row_rect.center().y - 10.0),
                        vec2(20.0, 20.0),
                    );
                    if let Some(tid) = textures.quick_icon_id(cmd) {
                        Image::from_texture((tid, icon_rect.size()))
                            .corner_radius(CornerRadius::same(5))
                            .tint(with_alpha(Color32::WHITE, alpha))
                            .paint_at(ui, icon_rect);
                    } else {
                        ui.painter().rect_filled(
                            icon_rect,
                            CornerRadius::same(5),
                            with_alpha(PILL_BG, alpha),
                        );
                        let ch = name
                            .chars()
                            .next()
                            .unwrap_or('A')
                            .to_ascii_uppercase()
                            .to_string();
                        ui.painter().text(
                            icon_rect.center(),
                            Align2::CENTER_CENTER,
                            ch,
                            font_medium(10.5),
                            with_alpha(WHITE, alpha),
                        );
                    }

                    // Delete button on right
                    let del_rect = Rect::from_center_size(
                        pos2(row_rect.right() - 14.0, row_rect.center().y),
                        vec2(18.0, 18.0),
                    );
                    let del_resp = ui.interact(
                        del_rect,
                        Id::unique(("wisp_quick_del", *orig_idx)),
                        Sense::click(),
                    );
                    ui.painter().text(
                        del_rect.center(),
                        Align2::CENTER_CENTER,
                        "×",
                        font_medium(12.5),
                        with_alpha(if del_resp.hovered() { WHITE } else { TERTIARY }, alpha),
                    );

                    // Name + subtle command preview
                    let clip = Rect::from_min_max(
                        pos2(icon_rect.right() + 8.0, row_rect.top()),
                        pos2(del_rect.left() - 6.0, row_rect.bottom()),
                    );
                    let p = ui.painter().with_clip_rect(clip);
                    p.text(
                        pos2(clip.left(), row_rect.center().y - 6.0),
                        Align2::LEFT_CENTER,
                        name,
                        font_medium(12.0),
                        with_alpha(WHITE, alpha),
                    );
                    p.text(
                        pos2(clip.left(), row_rect.center().y + 7.5),
                        Align2::LEFT_CENTER,
                        cmd,
                        font_regular(9.5),
                        with_alpha(TERTIARY, alpha),
                    );

                    if del_resp.clicked() {
                        delete_orig = Some(*orig_idx);
                    } else if row_resp.clicked() {
                        actions.launch_quick_cmd = Some(cmd.clone());
                    } else if can_reorder && row_resp.dragged() {
                        let dy = row_resp.drag_delta().y;
                        if dy < -14.0 && vis_idx > 0 {
                            swap_pair = Some((*orig_idx, filtered[vis_idx - 1].0));
                        } else if dy > 14.0 && vis_idx + 1 < filtered.len() {
                            swap_pair = Some((*orig_idx, filtered[vis_idx + 1].0));
                        }
                    }

                    ui.add_space(4.0);
                }
            });
    });

    if let Some(i) = delete_orig {
        if i < state.quick_items.len() {
            state.quick_items.remove(i);
            actions.quick_changed = true;
        }
    } else if let Some((a, b)) = swap_pair {
        if a < state.quick_items.len() && b < state.quick_items.len() {
            state.quick_items.swap(a, b);
            actions.quick_changed = true;
        }
    }

    text_focused
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;
    use crate::state::{HEADER_H, QUICK_H, QUICK_W};
    use egui::RawInput;

    #[test]
    fn quick_browse_writes_path_into_cmd_buffer_and_fills_empty_name() {
        let mut state = AppState::new(Settings::default(), 1.0, true);
        state.quick_add_mode = true;
        state.apply_quick_browse_path(r"C:\Tools\MyApp.exe");

        assert_eq!(state.quick_cmd_input, r"C:\Tools\MyApp.exe");
        assert_eq!(state.quick_name_input, "MyApp");

        // Rendering the Quick Access add form in headless egui should succeed cleanly.
        let ctx = egui::Context::default();
        ctx.set_fonts(crate::gpu::egui_pass::load_wisp_fonts());
        let textures = TextureRegistry::default();
        let mut actions = UiActions::default();
        let rect = Rect::from_min_size(
            pos2(100.0, HEADER_H as f32),
            vec2(QUICK_W as f32, (QUICK_H - HEADER_H) as f32),
        );
        let mut raw = RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(736.0, 380.0))),
            time: Some(0.2),
            ..Default::default()
        };
        let mut out = ctx.run_ui(raw.take(), |ui| {
            draw_quick_tab(ui, &mut state, rect, 1.0, &textures, &mut actions);
        });
        out.textures_delta.clear();
    }
}
