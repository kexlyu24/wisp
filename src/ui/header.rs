//! Expanded notch header bar: 7 icon tabs with gliding active capsule + hover pill + 1.5 pt lift,
//! Clear action (on To-do / Shelf / Notif), Gear button (Settings), and Shelf folder breadcrumb.
#![allow(dead_code)]

use egui::{pos2, vec2, Align2, Color32, CornerRadius, Id, Rect, Sense, Ui};

use crate::state::{AppState, HEADER_H, PAD, TAB_COUNT, TAB_NOTIF, TAB_SHELF, TAB_TODO};
use crate::ui::theme::{font_medium, with_alpha, HAIRLINE, PILL_BG, SECONDARY, WHITE};
use crate::ui::widgets::{gear_icon, tab_icon};
use crate::ui::UiActions;

/// Draws the expanded top header bar inside `panel_rect`.
pub(crate) fn draw_header(
    ui: &mut Ui,
    state: &mut AppState,
    panel_rect: Rect,
    reveal: f32,
    actions: &mut UiActions,
) {
    if reveal <= 0.01 {
        return;
    }

    let header_rect =
        Rect::from_min_size(panel_rect.min, vec2(panel_rect.width(), HEADER_H as f32));
    let cy = header_rect.center().y;

    // Scroll wheel or horizontal trackpad swipe over the header bar steps between tabs
    if ui.rect_contains_pointer(header_rect) {
        let delta = ui.input(|i| i.smooth_scroll_delta);
        let step = if delta.y.abs() >= delta.x.abs() {
            delta.y
        } else {
            delta.x
        };
        if step.abs() >= 18.0 {
            let next = if step < 0.0 {
                (state.active_tab + 1) % TAB_COUNT
            } else {
                (state.active_tab + TAB_COUNT - 1) % TAB_COUNT
            };
            if next != state.active_tab {
                state.active_tab = next;
                if next == TAB_NOTIF {
                    state.notif_unread = false;
                }
                if next != TAB_SHELF {
                    state.active_folder = None;
                }
                state.wake_motion();
                actions.request_layout_region = true;
            }
        }
    }

    // Right-side Settings gear button
    let gear_rect = Rect::from_center_size(
        pos2(header_rect.right() - PAD as f32 - 12.0, cy),
        vec2(26.0, 26.0),
    );
    let gear_resp = ui.interact(gear_rect, Id::unique("wisp_header_gear"), Sense::click());
    if gear_resp.hovered() {
        ui.painter().rect_filled(
            gear_rect,
            CornerRadius::same(13),
            with_alpha(WHITE, 0.10 * reveal),
        );
    }
    gear_icon(
        ui.painter(),
        gear_rect.center(),
        6.5,
        if gear_resp.hovered() {
            WHITE
        } else {
            SECONDARY
        },
        reveal,
    );
    if gear_resp.clicked() {
        actions.open_settings = true;
    }

    // Optional Clear button (left of gear) on To-do, Shelf, or Notifications when non-empty
    let can_clear = match state.active_tab {
        TAB_TODO => state.todos.iter().any(|t| t.done),
        TAB_SHELF => !state.shelf_items.is_empty() && state.active_folder.is_none(),
        TAB_NOTIF => !state.notif_history.is_empty(),
        _ => false,
    };
    let mut right_edge = gear_rect.left() - 6.0;
    if can_clear {
        let clear_rect = Rect::from_center_size(pos2(right_edge - 24.0, cy), vec2(46.0, 22.0));
        let clear_resp = ui.interact(clear_rect, Id::unique("wisp_header_clear"), Sense::click());
        ui.painter().rect_filled(
            clear_rect,
            CornerRadius::same(11),
            with_alpha(
                PILL_BG,
                (if clear_resp.hovered() { 0.95 } else { 0.7 }) * reveal,
            ),
        );
        ui.painter().text(
            clear_rect.center(),
            Align2::CENTER_CENTER,
            "Clear",
            font_medium(11.0),
            with_alpha(
                if clear_resp.hovered() {
                    WHITE
                } else {
                    SECONDARY
                },
                reveal,
            ),
        );
        if clear_resp.clicked() {
            match state.active_tab {
                TAB_TODO => {
                    state.todos.retain(|t| !t.done);
                    actions.todos_changed = true;
                }
                TAB_SHELF => {
                    state.shelf_items.clear();
                    state.active_folder = None;
                    actions.shelf_changed = true;
                }
                TAB_NOTIF => {
                    state.notif_history.clear();
                    state.notif_unread = false;
                }
                _ => {}
            }
            state.wake_motion();
        }
        right_edge = clear_rect.left() - 6.0;
    }

    // Shelf folder back breadcrumb when viewing a group
    let mut left_edge = header_rect.left() + PAD as f32;
    if state.active_tab == TAB_SHELF && state.active_folder.is_some() {
        let back_rect = Rect::from_min_size(pos2(left_edge, cy - 11.0), vec2(58.0, 22.0));
        let back_resp = ui.interact(back_rect, Id::unique("wisp_shelf_back"), Sense::click());
        ui.painter().rect_filled(
            back_rect,
            CornerRadius::same(11),
            with_alpha(
                PILL_BG,
                (if back_resp.hovered() { 0.95 } else { 0.7 }) * reveal,
            ),
        );
        ui.painter().text(
            back_rect.center(),
            Align2::CENTER_CENTER,
            "‹ Shelf",
            font_medium(11.5),
            with_alpha(WHITE, reveal),
        );
        if back_resp.clicked() {
            state.active_folder = None;
            state.wake_motion();
        }
        left_edge = back_rect.right() + 8.0;
    }

    // 7 icon tabs with gliding active capsule + subtle hover pill + 1.5 pt micro-lift
    let slot_w = 32.0f32;
    let slot_gap = 4.0f32;
    let total_tabs_w = TAB_COUNT as f32 * slot_w + (TAB_COUNT - 1) as f32 * slot_gap;
    let avail_w = (right_edge - left_edge).max(total_tabs_w);
    let tabs_x0 = left_edge + ((avail_w - total_tabs_w) * 0.5).max(0.0).min(18.0);

    // Gliding active capsule interpolated between `tab_from` and `tab_to` by `tab_t`.
    let from_x = tabs_x0 + state.tab_from as f32 * (slot_w + slot_gap);
    let to_x = tabs_x0 + state.tab_to as f32 * (slot_w + slot_gap);
    let cap_x = from_x + (to_x - from_x) * (state.tab_t as f32).clamp(0.0, 1.0);
    let cap_rect = Rect::from_min_size(pos2(cap_x, cy - 12.0), vec2(slot_w, 24.0));
    ui.painter().rect_filled(
        cap_rect,
        CornerRadius::same(12),
        with_alpha(WHITE, 0.14 * reveal),
    );

    let mut any_hovered = false;
    for tab in 0..TAB_COUNT {
        let tx = tabs_x0 + tab as f32 * (slot_w + slot_gap);
        let tab_rect = Rect::from_min_size(pos2(tx, cy - 12.0), vec2(slot_w, 24.0));
        let resp = ui.interact(
            tab_rect,
            Id::unique(("wisp_header_tab", tab)),
            Sense::click(),
        );
        let active = state.active_tab == tab;
        let hovered = resp.hovered();
        if hovered {
            any_hovered = true;
            state.header_hover_x = tx as f64;
            state.header_hover_w = slot_w as f64;
            state.header_hover_a = 1.0;
            if !active {
                ui.painter().rect_filled(
                    tab_rect,
                    CornerRadius::same(12),
                    with_alpha(WHITE, 0.07 * reveal),
                );
            }
        }
        let lift = if hovered && !active { -1.5 } else { 0.0 };
        let color = if active {
            WHITE
        } else if hovered {
            Color32::from_rgb(215, 215, 220)
        } else {
            SECONDARY
        };
        tab_icon(
            ui.painter(),
            tab,
            pos2(tab_rect.center().x, tab_rect.center().y + lift),
            color,
            reveal,
            tab == TAB_NOTIF && state.notif_unread && !state.notif_history.is_empty(),
        );
        if resp.clicked() && state.active_tab != tab {
            state.active_tab = tab;
            if tab == TAB_NOTIF {
                state.notif_unread = false;
            }
            if tab != TAB_SHELF {
                state.active_folder = None;
            }
            state.wake_motion();
            actions.request_layout_region = true;
        }
    }
    if !any_hovered {
        state.header_hover_a = 0.0;
    }

    // Subtle hairline separator beneath header
    ui.painter().line_segment(
        [
            pos2(panel_rect.left() + PAD as f32, header_rect.bottom()),
            pos2(panel_rect.right() - PAD as f32, header_rect.bottom()),
        ],
        egui::Stroke::new(1.0, with_alpha(HAIRLINE, reveal)),
    );
}
