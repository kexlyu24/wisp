//! Expanded To-do checklist tab with native `egui::TextEdit` input.
#![allow(dead_code)]

use egui::{pos2, vec2, Align2, CornerRadius, Id, Rect, Sense, Stroke, Ui};

use crate::state::{AppState, TextFocusTarget, PAD};
use crate::tasks::Todo;
use crate::ui::theme::{
    font_medium, font_regular, with_alpha, BLUE, CARD_BG, PILL_BG, SECONDARY, TERTIARY, WHITE,
};
use crate::ui::{styled_text_input, UiActions};

/// Draws the To-do tab inside `content_rect`.
/// Returns `true` if the To-do `TextEdit` holds keyboard focus this frame.
pub(crate) fn draw_todo_tab(
    ui: &mut Ui,
    state: &mut AppState,
    content_rect: Rect,
    alpha: f32,
    actions: &mut UiActions,
) -> bool {
    if alpha <= 0.01 {
        return false;
    }

    let pad = PAD as f32;
    let input_rect = Rect::from_min_size(
        pos2(content_rect.left() + pad, content_rect.top() + 10.0),
        vec2(content_rect.width() - pad * 2.0 - 48.0, 28.0),
    );
    let req_focus = state.request_text_focus == Some(TextFocusTarget::Todo);
    if req_focus {
        state.request_text_focus = None;
    }
    let (edit_resp, submitted) = styled_text_input(
        ui,
        Id::unique("wisp_todo_input"),
        input_rect,
        &mut state.todo_input,
        "Add a to-do…",
        160,
        alpha,
        req_focus,
    );
    let mut text_focused = false;
    if edit_resp.has_focus() {
        text_focused = true;
        state.text_focus = TextFocusTarget::Todo;
    }

    let add_rect = Rect::from_min_size(
        pos2(input_rect.right() + 6.0, input_rect.top()),
        vec2(42.0, 28.0),
    );
    let add_resp = ui.interact(add_rect, Id::unique("wisp_todo_add_btn"), Sense::click());
    let has_text = !state.todo_input.trim().is_empty();
    ui.painter().rect_filled(
        add_rect,
        CornerRadius::same(10),
        with_alpha(
            if has_text { BLUE } else { PILL_BG },
            (if add_resp.hovered() { 0.96 } else { 0.80 }) * alpha,
        ),
    );
    ui.painter().text(
        add_rect.center(),
        Align2::CENTER_CENTER,
        "Add",
        font_medium(11.0),
        with_alpha(if has_text { WHITE } else { TERTIARY }, alpha),
    );

    if (submitted || add_resp.clicked()) && has_text {
        let txt = state.todo_input.trim().to_string();
        state.todos.insert(
            0,
            Todo {
                text: txt,
                done: false,
            },
        );
        state.todo_input.clear();
        actions.todos_changed = true;
        if submitted {
            // Keep typing active after Enter so consecutive tasks can be added seamlessly.
            state.request_text_focus = Some(TextFocusTarget::Todo);
            text_focused = true;
            state.text_focus = TextFocusTarget::Todo;
        }
        state.wake_motion();
    }

    let list_rect = Rect::from_min_max(
        pos2(content_rect.left() + pad, input_rect.bottom() + 8.0),
        pos2(content_rect.right() - pad, content_rect.bottom() - 10.0),
    );

    if state.todos.is_empty() {
        ui.painter().text(
            list_rect.center(),
            Align2::CENTER_CENTER,
            "No to-dos yet",
            font_regular(12.0),
            with_alpha(TERTIARY, alpha),
        );
        return text_focused;
    }

    let mut toggle_idx: Option<usize> = None;
    let mut delete_idx: Option<usize> = None;

    ui.scope_builder(egui::UiBuilder::new().max_rect(list_rect), |ui| {
        egui::ScrollArea::vertical()
            .id_salt("wisp_todo_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (i, item) in state.todos.iter().enumerate() {
                    let (row_rect, row_resp) =
                        ui.allocate_exact_size(vec2(list_rect.width(), 30.0), Sense::click());
                    ui.painter().rect_filled(
                        row_rect,
                        CornerRadius::same(9),
                        with_alpha(
                            if row_resp.hovered() { PILL_BG } else { CARD_BG },
                            0.72 * alpha,
                        ),
                    );

                    // Circular checkbox
                    let cb_center = pos2(row_rect.left() + 14.0, row_rect.center().y);
                    if item.done {
                        ui.painter()
                            .circle_filled(cb_center, 7.0, with_alpha(BLUE, alpha));
                        ui.painter().line_segment(
                            [
                                pos2(cb_center.x - 3.0, cb_center.y),
                                pos2(cb_center.x - 0.8, cb_center.y + 2.5),
                            ],
                            Stroke::new(1.5, with_alpha(WHITE, alpha)),
                        );
                        ui.painter().line_segment(
                            [
                                pos2(cb_center.x - 0.8, cb_center.y + 2.5),
                                pos2(cb_center.x + 3.5, cb_center.y - 2.5),
                            ],
                            Stroke::new(1.5, with_alpha(WHITE, alpha)),
                        );
                    } else {
                        ui.painter().circle_stroke(
                            cb_center,
                            7.0,
                            Stroke::new(1.4, with_alpha(SECONDARY, alpha)),
                        );
                    }

                    // Delete button on right
                    let del_rect = Rect::from_center_size(
                        pos2(row_rect.right() - 14.0, row_rect.center().y),
                        vec2(18.0, 18.0),
                    );
                    let del_resp =
                        ui.interact(del_rect, Id::unique(("wisp_todo_del", i)), Sense::click());
                    ui.painter().text(
                        del_rect.center(),
                        Align2::CENTER_CENTER,
                        "×",
                        font_medium(12.5),
                        with_alpha(if del_resp.hovered() { WHITE } else { TERTIARY }, alpha),
                    );

                    // Task text with optional strikethrough when completed
                    let text_clip = Rect::from_min_max(
                        pos2(row_rect.left() + 28.0, row_rect.top()),
                        pos2(del_rect.left() - 4.0, row_rect.bottom()),
                    );
                    let galley = ui.painter().layout_no_wrap(
                        item.text.clone(),
                        font_regular(12.0),
                        with_alpha(if item.done { TERTIARY } else { WHITE }, alpha),
                    );
                    let text_pos = pos2(
                        text_clip.left(),
                        row_rect.center().y - galley.size().y * 0.5,
                    );
                    let text_w = galley.size().x.min(text_clip.width());
                    let clip_p = ui.painter().with_clip_rect(text_clip);
                    clip_p.galley(text_pos, galley, egui::Color32::WHITE);
                    if item.done {
                        clip_p.line_segment(
                            [
                                pos2(text_clip.left(), row_rect.center().y),
                                pos2(text_clip.left() + text_w, row_rect.center().y),
                            ],
                            Stroke::new(1.0, with_alpha(TERTIARY, alpha)),
                        );
                    }

                    if del_resp.clicked() {
                        delete_idx = Some(i);
                    } else if row_resp.clicked() {
                        toggle_idx = Some(i);
                    }
                    ui.add_space(4.0);
                }
            });
    });

    if let Some(i) = delete_idx {
        if i < state.todos.len() {
            state.todos.remove(i);
            actions.todos_changed = true;
        }
    } else if let Some(i) = toggle_idx {
        if let Some(t) = state.todos.get_mut(i) {
            t.done = !t.done;
            actions.todos_changed = true;
        }
    }

    text_focused
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gpu::egui_pass::TextureRegistry;
    use crate::settings::Settings;
    use crate::state::{HEADER_H, TAB_TODO};
    use crate::ui::draw_notch_ui;
    use egui::{Event, Modifiers, PointerButton, RawInput};

    #[test]
    fn text_edit_activation_resets_on_collapse_or_blur() {
        let ctx = egui::Context::default();
        ctx.set_fonts(crate::gpu::egui_pass::load_wisp_fonts());
        let textures = TextureRegistry::default();
        let mut state = AppState::new(Settings::default(), 1.0, true);
        state.expanded = true;
        state.progress = 1.0;
        state.active_tab = TAB_TODO;
        state.panel_w = AppState::page_w(TAB_TODO);
        state.panel_h = state.page_h(TAB_TODO);

        let geom = state.island_geometry();
        let origin_x = state.origin_x() as f32;
        let top_y = state.top_y_now() as f32;
        let input_click = pos2(
            origin_x + geom.main_x as f32 + PAD as f32 + 40.0,
            top_y + HEADER_H as f32 + 24.0,
        );

        // Warm-up frame so egui registers the TextEdit rect before clicking it
        let mut actions = UiActions::default();
        let mut raw_warm = RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(736.0, 380.0))),
            time: Some(0.05),
            ..Default::default()
        };
        let mut out = ctx.run_ui(raw_warm.take(), |ui| {
            actions = draw_notch_ui(ui, &mut state, &textures);
        });
        out.textures_delta.clear();

        // Frame 1 & 2: click the To-do TextEdit to focus it
        for (t, pressed) in [(0.1, true), (0.15, false)] {
            let mut raw = RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(736.0, 380.0))),
                time: Some(t),
                events: vec![
                    Event::PointerMoved(input_click),
                    Event::PointerButton {
                        pos: input_click,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ],
                ..Default::default()
            };
            let mut out = ctx.run_ui(raw.take(), |ui| {
                actions = draw_notch_ui(ui, &mut state, &textures);
            });
            out.textures_delta.clear();
        }

        assert_eq!(state.text_focus, TextFocusTarget::Todo);
        assert_eq!(actions.request_focus_hwnd, Some(true));

        // Now collapse notch and run one frame -> focus must reset and request_focus_hwnd == Some(false)
        state.expanded = false;
        state.progress = 0.0;
        let mut raw_collapse = RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(736.0, 380.0))),
            time: Some(0.25),
            ..Default::default()
        };
        let mut out = ctx.run_ui(raw_collapse.take(), |ui| {
            actions = draw_notch_ui(ui, &mut state, &textures);
        });
        out.textures_delta.clear();

        assert_eq!(state.text_focus, TextFocusTarget::None);
        assert_eq!(actions.request_focus_hwnd, Some(false));
    }
}
