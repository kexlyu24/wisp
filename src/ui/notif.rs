//! Expanded Notifications history tab rendered in `egui`.
#![allow(dead_code)]

use egui::{pos2, vec2, Align2, Color32, CornerRadius, Id, Image, Rect, Sense, Ui};

use crate::gpu::egui_pass::TextureRegistry;
use crate::notify;
use crate::state::{AppState, PAD};
use crate::ui::theme::{
    font_medium, font_regular, with_alpha, CARD_BG, PILL_BG, SECONDARY, TERTIARY, WHITE,
};
use crate::ui::widgets::bell_icon;
use crate::ui::UiActions;

/// Draws the Notifications history tab inside `content_rect`.
pub(crate) fn draw_notif_tab(
    ui: &mut Ui,
    state: &mut AppState,
    content_rect: Rect,
    alpha: f32,
    textures: &TextureRegistry,
    actions: &mut UiActions,
) {
    if alpha <= 0.01 {
        return;
    }

    if state.notif_history.is_empty() {
        bell_icon(
            ui.painter(),
            pos2(content_rect.center().x, content_rect.center().y - 12.0),
            24.0,
            TERTIARY,
            alpha,
            false,
        );
        ui.painter().text(
            pos2(content_rect.center().x, content_rect.center().y + 14.0),
            Align2::CENTER_CENTER,
            "No notifications yet",
            font_regular(12.5),
            with_alpha(TERTIARY, alpha),
        );
        return;
    }

    let pad = PAD as f32;
    let list_rect = Rect::from_min_max(
        pos2(content_rect.left() + pad, content_rect.top() + 8.0),
        pos2(content_rect.right() - pad, content_rect.bottom() - 10.0),
    );
    let mut dismiss_idx: Option<usize> = None;

    ui.scope_builder(egui::UiBuilder::new().max_rect(list_rect), |ui| {
        egui::ScrollArea::vertical()
            .id_salt("wisp_notif_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let row_w = list_rect.width();
                let row_h = 54.0f32;
                for (i, notice) in state.notif_history.iter().enumerate() {
                    let (row_rect, row_resp) =
                        ui.allocate_exact_size(vec2(row_w, row_h), Sense::click());
                    let bg = if row_resp.hovered() {
                        with_alpha(PILL_BG, 0.82 * alpha)
                    } else {
                        with_alpha(CARD_BG, 0.68 * alpha)
                    };
                    ui.painter()
                        .rect_filled(row_rect, CornerRadius::same(11), bg);

                    // App icon or clean monogram/bell fallback
                    let icon_rect = Rect::from_min_size(
                        pos2(row_rect.left() + 10.0, row_rect.center().y - 15.0),
                        vec2(30.0, 30.0),
                    );
                    let icon_key = format!("{}#{}", notice.aumid, notice.arrival);
                    if let Some(tid) = textures.notice_icon_id(&icon_key) {
                        let cr = if notice.circle { 15 } else { 7 };
                        Image::from_texture((tid, icon_rect.size()))
                            .corner_radius(CornerRadius::same(cr))
                            .tint(with_alpha(Color32::WHITE, alpha))
                            .paint_at(ui, icon_rect);
                    } else {
                        ui.painter().rect_filled(
                            icon_rect,
                            CornerRadius::same(8),
                            with_alpha(PILL_BG, alpha),
                        );
                        let initial = notice
                            .app
                            .chars()
                            .next()
                            .unwrap_or('N')
                            .to_ascii_uppercase()
                            .to_string();
                        ui.painter().text(
                            icon_rect.center(),
                            Align2::CENTER_CENTER,
                            initial,
                            font_medium(12.5),
                            with_alpha(WHITE, alpha),
                        );
                    }

                    // Dismiss button (×) on right
                    let dismiss_rect = Rect::from_center_size(
                        pos2(row_rect.right() - 16.0, row_rect.center().y),
                        vec2(20.0, 20.0),
                    );
                    let dismiss_resp = ui.interact(
                        dismiss_rect,
                        Id::unique(("wisp_notif_dismiss", i)),
                        Sense::click(),
                    );
                    if dismiss_resp.hovered() {
                        ui.painter().circle_filled(
                            dismiss_rect.center(),
                            9.0,
                            with_alpha(WHITE, 0.12 * alpha),
                        );
                    }
                    ui.painter().text(
                        dismiss_rect.center(),
                        Align2::CENTER_CENTER,
                        "×",
                        font_medium(13.0),
                        with_alpha(
                            if dismiss_resp.hovered() {
                                WHITE
                            } else {
                                TERTIARY
                            },
                            alpha,
                        ),
                    );
                    if dismiss_resp.clicked() {
                        dismiss_idx = Some(i);
                    } else if row_resp.clicked() && !notice.aumid.is_empty() {
                        actions.open_notice_aumid = Some(notice.aumid.clone());
                    }

                    // App name, relative timestamp, title & body
                    let tx = icon_rect.right() + 10.0;
                    let text_clip = Rect::from_min_max(
                        pos2(tx, row_rect.top() + 5.0),
                        pos2(dismiss_rect.left() - 6.0, row_rect.bottom() - 5.0),
                    );
                    let painter = ui.painter().with_clip_rect(text_clip);
                    painter.text(
                        pos2(tx, row_rect.top() + 7.0),
                        Align2::LEFT_TOP,
                        &notice.app,
                        font_medium(10.5),
                        with_alpha(TERTIARY, alpha),
                    );
                    let rel = notify::relative_time(notice.arrival);
                    painter.text(
                        pos2(dismiss_rect.left() - 8.0, row_rect.top() + 7.0),
                        Align2::RIGHT_TOP,
                        rel,
                        font_regular(10.0),
                        with_alpha(TERTIARY, alpha),
                    );
                    painter.text(
                        pos2(tx, row_rect.top() + 21.0),
                        Align2::LEFT_TOP,
                        &notice.title,
                        font_medium(12.5),
                        with_alpha(WHITE, alpha),
                    );
                    if !notice.body.is_empty() {
                        painter.text(
                            pos2(tx, row_rect.top() + 36.0),
                            Align2::LEFT_TOP,
                            &notice.body,
                            font_regular(11.0),
                            with_alpha(SECONDARY, alpha),
                        );
                    }

                    ui.add_space(6.0);
                }
            });
    });

    if let Some(idx) = dismiss_idx {
        if idx < state.notif_history.len() {
            state.notif_history.remove(idx);
            if state.notif_history.is_empty() {
                state.notif_unread = false;
            }
            state.wake_motion();
        }
    }
}
