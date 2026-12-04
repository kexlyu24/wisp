//! Expanded Shelf file/folder tray tab rendered in `egui`.
//! Preserves BLUE drop highlight, folder grouping/ungrouping, breadcrumb navigation,
//! and >= 6 pt drag-out gesture emitting `actions.start_shelf_drag`.
#![allow(dead_code)]

use egui::{pos2, vec2, Align2, Color32, CornerRadius, Id, Image, Rect, Sense, Stroke, Ui};

use crate::gpu::egui_pass::TextureRegistry;
use crate::state::{AppState, ShelfItem, PAD};
use crate::ui::theme::{
    font_medium, font_regular, with_alpha, BLUE, CARD_BG, PILL_BG, SECONDARY, TERTIARY, WHITE,
};
use crate::ui::UiActions;

/// Draws the Shelf tab inside `content_rect`.
pub(crate) fn draw_shelf_tab(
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

    let pad = PAD as f32;
    let tray_rect = Rect::from_min_max(
        pos2(content_rect.left() + pad, content_rect.top() + 8.0),
        pos2(content_rect.right() - pad, content_rect.bottom() - 10.0),
    );

    // BLUE drag-over highlight when an external OLE file drag hovers over the Shelf
    if state.shelf_drag_over {
        ui.painter().rect_filled(
            tray_rect,
            CornerRadius::same(14),
            with_alpha(BLUE, 0.14 * alpha),
        );
        ui.painter().rect_stroke(
            tray_rect,
            CornerRadius::same(14),
            Stroke::new(1.6, with_alpha(BLUE, 0.85 * alpha)),
            egui::StrokeKind::Inside,
        );
    }

    // Determine visible tiles: either root shelf items or children of `active_folder`
    let in_folder = state.active_folder.filter(|&i| i < state.shelf_items.len());
    let items: Vec<ShelfItem> = if let Some(fi) = in_folder {
        state.shelf_items[fi].children.clone()
    } else {
        state.shelf_items.clone()
    };

    if items.is_empty() {
        let hint = if state.shelf_drag_over {
            "Drop files to stash on Shelf"
        } else {
            "Drag files here to keep them handy"
        };
        ui.painter().text(
            tray_rect.center(),
            Align2::CENTER_CENTER,
            hint,
            font_regular(12.5),
            with_alpha(
                if state.shelf_drag_over {
                    BLUE
                } else {
                    TERTIARY
                },
                alpha,
            ),
        );
        return;
    }

    let tile_w = 104.0f32;
    let tile_h = 108.0f32;
    let gap = 10.0f32;
    let mut remove_idx: Option<usize> = None;
    let mut open_folder_idx: Option<usize> = None;
    let mut merge_pair: Option<(usize, usize)> = None;
    let mut tile_rects: Vec<Rect> = Vec::with_capacity(items.len());

    ui.scope_builder(egui::UiBuilder::new().max_rect(tray_rect), |ui| {
        egui::ScrollArea::horizontal()
            .id_salt("wisp_shelf_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = vec2(gap, 0.0);
                    for (idx, item) in items.iter().enumerate() {
                        let (tile_rect, resp) =
                            ui.allocate_exact_size(vec2(tile_w, tile_h), Sense::click_and_drag());
                        tile_rects.push(tile_rect);

                        let bg = if resp.hovered() || resp.dragged() {
                            with_alpha(PILL_BG, 0.90 * alpha)
                        } else {
                            with_alpha(CARD_BG, 0.78 * alpha)
                        };
                        ui.painter()
                            .rect_filled(tile_rect, CornerRadius::same(12), bg);

                        // Remove button (top-right corner on hover or always subtle)
                        let del_rect = Rect::from_center_size(
                            pos2(tile_rect.right() - 12.0, tile_rect.top() + 12.0),
                            vec2(18.0, 18.0),
                        );
                        let del_resp = ui.interact(
                            del_rect,
                            Id::unique(("wisp_shelf_del", in_folder, idx)),
                            Sense::click(),
                        );
                        if del_resp.hovered() {
                            ui.painter().circle_filled(
                                del_rect.center(),
                                8.0,
                                with_alpha(WHITE, 0.14 * alpha),
                            );
                        }
                        ui.painter().text(
                            del_rect.center(),
                            Align2::CENTER_CENTER,
                            "×",
                            font_medium(11.5),
                            with_alpha(if del_resp.hovered() { WHITE } else { TERTIARY }, alpha),
                        );

                        // Thumbnail / folder badge / extension badge
                        let icon_rect = Rect::from_center_size(
                            pos2(tile_rect.center().x, tile_rect.top() + 38.0),
                            vec2(48.0, 48.0),
                        );
                        if item.is_group() {
                            ui.painter().rect_filled(
                                icon_rect,
                                CornerRadius::same(10),
                                with_alpha(BLUE, 0.22 * alpha),
                            );
                            ui.painter().text(
                                icon_rect.center(),
                                Align2::CENTER_CENTER,
                                format!("{}", item.children.len()),
                                font_medium(18.0),
                                with_alpha(WHITE, alpha),
                            );
                        } else if let Some(tid) = textures.shelf_thumb_id(&item.path) {
                            Image::from_texture((tid, icon_rect.size()))
                                .corner_radius(CornerRadius::same(8))
                                .tint(with_alpha(Color32::WHITE, alpha))
                                .paint_at(ui, icon_rect);
                        } else {
                            ui.painter().rect_filled(
                                icon_rect,
                                CornerRadius::same(10),
                                with_alpha(PILL_BG, alpha),
                            );
                            let badge = if item.is_dir {
                                "DIR".to_string()
                            } else if item.ext.is_empty() {
                                "FILE".to_string()
                            } else {
                                item.ext.chars().take(4).collect()
                            };
                            ui.painter().text(
                                icon_rect.center(),
                                Align2::CENTER_CENTER,
                                badge,
                                font_medium(11.5),
                                with_alpha(SECONDARY, alpha),
                            );
                        }

                        // Label + size
                        let label_clip = Rect::from_min_max(
                            pos2(tile_rect.left() + 6.0, icon_rect.bottom() + 4.0),
                            pos2(tile_rect.right() - 6.0, tile_rect.bottom() - 4.0),
                        );
                        let p = ui.painter().with_clip_rect(label_clip);
                        p.text(
                            pos2(tile_rect.center().x, icon_rect.bottom() + 12.0),
                            Align2::CENTER_CENTER,
                            &item.name,
                            font_medium(11.0),
                            with_alpha(WHITE, alpha),
                        );
                        p.text(
                            pos2(tile_rect.center().x, icon_rect.bottom() + 26.0),
                            Align2::CENTER_CENTER,
                            &item.size_str,
                            font_regular(9.5),
                            with_alpha(TERTIARY, alpha),
                        );

                        if del_resp.clicked() {
                            remove_idx = Some(idx);
                        } else if resp.clicked() && item.is_group() && in_folder.is_none() {
                            open_folder_idx = Some(idx);
                        } else if resp.dragged() {
                            // Drag-out threshold >= 6 pt starts native OLE drag-out
                            let delta = resp.drag_delta();
                            if delta.length() >= 6.0 {
                                // Check if dropped onto another root tile for folder grouping
                                let pointer = resp.interact_pointer_pos();
                                let over_other = in_folder.is_none()
                                    && pointer.is_some_and(|pt| {
                                        tile_rects
                                            .iter()
                                            .enumerate()
                                            .any(|(j, r)| j != idx && r.contains(pt))
                                    });
                                if !over_other {
                                    let paths = item.all_paths();
                                    if !paths.is_empty() {
                                        actions.start_shelf_drag = Some(paths);
                                    }
                                }
                            }
                        } else if resp.drag_stopped() && in_folder.is_none() {
                            if let Some(pt) = resp.interact_pointer_pos() {
                                if let Some((target_idx, _)) = tile_rects
                                    .iter()
                                    .enumerate()
                                    .find(|(j, r)| *j != idx && r.contains(pt))
                                {
                                    merge_pair = Some((idx, target_idx));
                                }
                            }
                        }
                    }
                });
            });
    });

    if let Some(idx) = remove_idx {
        if let Some(fi) = in_folder {
            state.remove_folder_child(fi, idx);
        } else if idx < state.shelf_items.len() {
            state.shelf_items.remove(idx);
        }
        actions.shelf_changed = true;
    } else if let Some(fi) = open_folder_idx {
        state.active_folder = Some(fi);
    } else if let Some((from, into)) = merge_pair {
        state.merge_shelf_items(from, into);
        actions.shelf_changed = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;
    use crate::state::{CAL_H, CAL_W, EXP_H, EXP_W, HEADER_H, TODO_W};
    use crate::ui::calendar::draw_calendar_tab;
    use crate::ui::todo::draw_todo_tab;
    use egui::{Event, Modifiers, PointerButton, RawInput};

    fn frame(ctx: &egui::Context, events: Vec<Event>, f: impl FnMut(&mut Ui)) {
        let mut raw = RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(736.0, 380.0))),
            time: Some(0.3),
            events,
            ..Default::default()
        };
        let mut out = ctx.run_ui(raw.take(), f);
        out.textures_delta.clear();
    }

    #[test]
    fn calendar_todo_shelf_tabs_render_and_mutate_state() {
        let ctx = egui::Context::default();
        ctx.set_fonts(crate::gpu::egui_pass::load_wisp_fonts());
        let textures = TextureRegistry::default();
        let mut state = AppState::new(Settings::default(), 1.0, true);
        let mut actions = UiActions::default();

        // 1. Calendar composer: populate title, render, click Save
        state.cal_editing = true;
        state.cal_input = "Design sync".into();
        state.cal_time = Some(10 * 60);
        let cal_rect = Rect::from_min_size(
            pos2(100.0, HEADER_H as f32),
            vec2(CAL_W as f32, (CAL_H - HEADER_H) as f32),
        );
        // Save button is at bottom-right of inner right_rect
        frame(&ctx, vec![], |ui| {
            draw_calendar_tab(ui, &mut state, cal_rect, 1.0, &mut actions);
        });
        let save_pt = pos2(
            cal_rect.right() - PAD as f32 - 38.0,
            cal_rect.bottom() - 34.0,
        );
        frame(
            &ctx,
            vec![
                Event::PointerMoved(save_pt),
                Event::PointerButton {
                    pos: save_pt,
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                },
            ],
            |ui| {
                draw_calendar_tab(ui, &mut state, cal_rect, 1.0, &mut actions);
            },
        );
        frame(
            &ctx,
            vec![Event::PointerButton {
                pos: save_pt,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            }],
            |ui| {
                draw_calendar_tab(ui, &mut state, cal_rect, 1.0, &mut actions);
            },
        );
        assert!(actions.calendar_changed);
        assert_eq!(state.calendar.selected_schedule_count(), 1);

        // 2. To-do add via Add button
        let todo_rect = Rect::from_min_size(
            pos2(100.0, HEADER_H as f32),
            vec2(TODO_W as f32, (EXP_H - HEADER_H) as f32),
        );
        state.todo_input = "Ship egui+wgpu".into();
        frame(&ctx, vec![], |ui| {
            draw_todo_tab(ui, &mut state, todo_rect, 1.0, &mut actions);
        });
        let add_pt = pos2(
            todo_rect.right() - PAD as f32 - 20.0,
            todo_rect.top() + 24.0,
        );
        frame(
            &ctx,
            vec![
                Event::PointerMoved(add_pt),
                Event::PointerButton {
                    pos: add_pt,
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                },
            ],
            |ui| {
                draw_todo_tab(ui, &mut state, todo_rect, 1.0, &mut actions);
            },
        );
        frame(
            &ctx,
            vec![Event::PointerButton {
                pos: add_pt,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            }],
            |ui| {
                draw_todo_tab(ui, &mut state, todo_rect, 1.0, &mut actions);
            },
        );
        assert!(actions.todos_changed);
        assert_eq!(state.todos.len(), 1);

        // 3. Shelf: add 2 files, group them, drill into folder, and trigger drag-out >= 6 pt
        state
            .shelf_items
            .push(ShelfItem::from_path(r"C:\tmp\a.txt"));
        state
            .shelf_items
            .push(ShelfItem::from_path(r"C:\tmp\b.txt"));
        state.merge_shelf_items(0, 1);
        assert_eq!(state.shelf_items.len(), 1);
        assert!(state.shelf_items[0].is_group());

        let shelf_rect = Rect::from_min_size(
            pos2(48.0, HEADER_H as f32),
            vec2(EXP_W as f32, (EXP_H - HEADER_H) as f32),
        );
        let tile_center = pos2(
            shelf_rect.left() + PAD as f32 + 52.0,
            shelf_rect.top() + 62.0,
        );
        frame(&ctx, vec![], |ui| {
            draw_shelf_tab(ui, &mut state, shelf_rect, 1.0, &textures, &mut actions);
        });
        // Drag > 6 pt downward from tile_center -> emits start_shelf_drag with both paths
        frame(
            &ctx,
            vec![
                Event::PointerMoved(tile_center),
                Event::PointerButton {
                    pos: tile_center,
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                },
            ],
            |ui| {
                draw_shelf_tab(ui, &mut state, shelf_rect, 1.0, &textures, &mut actions);
            },
        );
        frame(
            &ctx,
            vec![Event::PointerMoved(pos2(
                tile_center.x,
                tile_center.y + 18.0,
            ))],
            |ui| {
                draw_shelf_tab(ui, &mut state, shelf_rect, 1.0, &textures, &mut actions);
            },
        );
        assert_eq!(
            actions.start_shelf_drag,
            Some(vec![
                r"C:\tmp\b.txt".to_string(),
                r"C:\tmp\a.txt".to_string()
            ])
        );
    }
}
