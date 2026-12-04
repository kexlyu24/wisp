//! Expanded Music & Lyrics tab rendered in `egui`.
#![allow(dead_code)]

use std::time::{Duration, Instant};

use egui::{pos2, vec2, Align2, Color32, CornerRadius, Id, Rect, Sense, Stroke, Ui};

use crate::gpu::egui_pass::TextureRegistry;
use crate::lyrics;
use crate::media::{IDLE_ARTIST, IDLE_TITLE};
use crate::state::{format_media_time, AppState, PAD};
use crate::ui::notch::{accent_color, paint_artwork_thumb};
use crate::ui::theme::{
    font_medium, font_regular, with_alpha, BLUE, CARD_BG, PILL_BG, SECONDARY, TERTIARY, WHITE,
};
use crate::ui::widgets::{apple_slider, waveform_bars};
use crate::ui::UiActions;

/// Draws the Music + Lyrics tab inside `content_rect`.
pub(crate) fn draw_music_tab(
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

    let lt = (state.lyrics_t as f32).clamp(0.0, 1.0);
    let pad = PAD as f32;
    let art_sz = 72.0 - 28.0 * lt; // Glides 72×72 -> 44×44 as lyrics open
    let top_y = content_rect.top() + 10.0;
    let art_rect =
        Rect::from_min_size(pos2(content_rect.left() + pad, top_y), vec2(art_sz, art_sz));
    paint_artwork_thumb(ui, art_rect, if lt > 0.5 { 8 } else { 12 }, alpha, textures);

    // Track title & artist next to artwork
    let text_x = art_rect.right() + 12.0;
    let right_limit = content_rect.right() - pad - 56.0;
    let text_clip = Rect::from_min_max(
        pos2(text_x, top_y),
        pos2(right_limit.max(text_x + 40.0), top_y + art_sz),
    );
    let title = if state.media.title.is_empty() {
        IDLE_TITLE
    } else {
        state.media.title.as_str()
    };
    let artist = if state.media.artist.is_empty() {
        if state.media.title.is_empty() {
            IDLE_ARTIST
        } else {
            state.media.app.as_str()
        }
    } else {
        state.media.artist.as_str()
    };
    let text_painter = ui.painter().with_clip_rect(text_clip);
    let title_y = top_y + (if lt > 0.5 { 4.0 } else { 12.0 });
    text_painter.text(
        pos2(text_x, title_y),
        Align2::LEFT_TOP,
        title,
        font_medium(if lt > 0.5 { 13.5 } else { 15.0 }),
        with_alpha(WHITE, alpha),
    );
    text_painter.text(
        pos2(text_x, title_y + 20.0),
        Align2::LEFT_TOP,
        artist,
        font_regular(12.0),
        with_alpha(SECONDARY, alpha),
    );

    // Right-aligned live equalizer when playing
    if state.media.playing {
        let phase = state.clock_start.elapsed().as_secs_f64();
        waveform_bars(
            ui.painter(),
            content_rect.right() - pad - 20.0,
            top_y + 18.0,
            14.0,
            accent_color(state.album_tint, 1.0),
            alpha,
            1.0,
            phase,
        );
    }

    // Scrubber row
    let scrub_y = art_rect.bottom() + 14.0;
    let has_dur = state.media.duration > 0;
    let dur_f = state.media.duration.max(1) as f64;
    let frac = if has_dur {
        (state.play_pos / dur_f).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };
    let scrub_x0 = content_rect.left() + pad + 34.0;
    let scrub_x1 = content_rect.right() - pad - 34.0;
    ui.painter().text(
        pos2(content_rect.left() + pad, scrub_y),
        Align2::LEFT_CENTER,
        if has_dur {
            format_media_time(state.play_pos)
        } else {
            "0:00".into()
        },
        font_regular(10.5),
        with_alpha(TERTIARY, alpha),
    );
    ui.painter().text(
        pos2(content_rect.right() - pad, scrub_y),
        Align2::RIGHT_CENTER,
        if has_dur {
            format_media_time(dur_f)
        } else {
            "0:00".into()
        },
        font_regular(10.5),
        with_alpha(TERTIARY, alpha),
    );
    let scrub_hit = Rect::from_min_max(
        pos2(scrub_x0, scrub_y - 10.0),
        pos2(scrub_x1, scrub_y + 10.0),
    );
    let scrub_resp = ui.interact(
        scrub_hit,
        Id::unique("wisp_music_scrubber"),
        Sense::click_and_drag(),
    );
    apple_slider(
        ui.painter(),
        scrub_x0,
        scrub_x1,
        scrub_y,
        frac,
        if scrub_resp.hovered() || scrub_resp.dragged() {
            1.0
        } else {
            0.0
        },
        alpha,
    );
    if has_dur && (scrub_resp.clicked() || scrub_resp.dragged()) {
        if let Some(pos) = scrub_resp.interact_pointer_pos() {
            let new_frac = ((pos.x - scrub_x0) / (scrub_x1 - scrub_x0).max(1.0)).clamp(0.0, 1.0);
            let target_secs = (new_frac as f64 * dur_f).round() as i64;
            state.play_pos = target_secs as f64;
            actions.media_seek_secs = Some(target_secs);
            state.wake_motion();
        }
    }

    // Transport controls row + per-app volume + lyrics toggle
    let ctrl_y = scrub_y + 26.0;
    let center_x = content_rect.center().x;

    // Prev button
    let prev_rect = Rect::from_center_size(pos2(center_x - 48.0, ctrl_y), vec2(30.0, 28.0));
    let prev_resp = ui.interact(prev_rect, Id::unique("wisp_music_prev"), Sense::click());
    if prev_resp.hovered() {
        ui.painter().rect_filled(
            prev_rect,
            CornerRadius::same(14),
            with_alpha(WHITE, 0.10 * alpha),
        );
    }
    draw_prev_icon(ui, prev_rect.center(), alpha);
    if prev_resp.clicked() {
        actions.media_prev = true;
    }

    // Play / Pause circle button
    let play_rect = Rect::from_center_size(pos2(center_x, ctrl_y), vec2(34.0, 34.0));
    let play_resp = ui.interact(play_rect, Id::unique("wisp_music_play"), Sense::click());
    ui.painter().circle_filled(
        play_rect.center(),
        16.0,
        with_alpha(
            WHITE,
            (if play_resp.hovered() { 0.98 } else { 0.90 }) * alpha,
        ),
    );
    draw_play_pause_icon(ui, play_rect.center(), state.media.playing, alpha);
    if play_resp.clicked() {
        actions.media_play_pause = true;
    }

    // Next button
    let next_rect = Rect::from_center_size(pos2(center_x + 48.0, ctrl_y), vec2(30.0, 28.0));
    let next_resp = ui.interact(next_rect, Id::unique("wisp_music_next"), Sense::click());
    if next_resp.hovered() {
        ui.painter().rect_filled(
            next_rect,
            CornerRadius::same(14),
            with_alpha(WHITE, 0.10 * alpha),
        );
    }
    draw_next_icon(ui, next_rect.center(), alpha);
    if next_resp.clicked() {
        actions.media_next = true;
    }

    // Per-app volume slider (left side of transport row, only when player supports per-app volume)
    if state.vol_level >= 0.0 {
        let mute_rect = Rect::from_center_size(
            pos2(content_rect.left() + pad + 10.0, ctrl_y),
            vec2(22.0, 22.0),
        );
        let mute_resp = ui.interact(mute_rect, Id::unique("wisp_music_mute"), Sense::click());
        ui.painter().text(
            mute_rect.center(),
            Align2::CENTER_CENTER,
            if state.vol_muted || state.vol_level <= 0.005 {
                "×"
            } else {
                "♪"
            },
            font_medium(12.0),
            with_alpha(
                if mute_resp.hovered() {
                    WHITE
                } else {
                    SECONDARY
                },
                alpha,
            ),
        );
        if mute_resp.clicked() {
            state.vol_muted = !state.vol_muted;
            actions.toggle_mute = true;
        }
        let vx0 = mute_rect.right() + 6.0;
        let vx1 = (prev_rect.left() - 14.0).max(vx0 + 36.0);
        let vol_hit = Rect::from_min_max(pos2(vx0, ctrl_y - 10.0), pos2(vx1, ctrl_y + 10.0));
        let vol_resp = ui.interact(
            vol_hit,
            Id::unique("wisp_music_volume"),
            Sense::click_and_drag(),
        );
        let shown_vol = if state.vol_muted {
            0.0
        } else {
            state.vol_level
        };
        apple_slider(
            ui.painter(),
            vx0,
            vx1,
            ctrl_y,
            shown_vol,
            if vol_resp.hovered() || vol_resp.dragged() {
                1.0
            } else {
                0.0
            },
            alpha,
        );
        if vol_resp.clicked() || vol_resp.dragged() {
            if let Some(pos) = vol_resp.interact_pointer_pos() {
                let v = ((pos.x - vx0) / (vx1 - vx0).max(1.0)).clamp(0.0, 1.0);
                state.vol_level = v;
                state.vol_muted = false;
                actions.set_volume = Some(v);
            }
        }
    }

    // Lyrics toggle pill (right side of transport row)
    let lyr_rect = Rect::from_center_size(
        pos2(content_rect.right() - pad - 28.0, ctrl_y),
        vec2(54.0, 22.0),
    );
    let lyr_resp = ui.interact(
        lyr_rect,
        Id::unique("wisp_music_lyrics_btn"),
        Sense::click(),
    );
    let lyr_bg = if state.lyrics_on {
        with_alpha(WHITE, 0.22 * alpha)
    } else if lyr_resp.hovered() {
        with_alpha(PILL_BG, 0.95 * alpha)
    } else {
        with_alpha(PILL_BG, 0.65 * alpha)
    };
    ui.painter()
        .rect_filled(lyr_rect, CornerRadius::same(11), lyr_bg);
    ui.painter().text(
        lyr_rect.center(),
        Align2::CENTER_CENTER,
        "Lyrics",
        font_medium(11.0),
        with_alpha(if state.lyrics_on { WHITE } else { SECONDARY }, alpha),
    );
    if lyr_resp.clicked() {
        state.lyrics_on = !state.lyrics_on;
        state.lyric_manual = false;
        state.lyric_manual_at = None;
        state.wake_motion();
        actions.request_layout_region = true;
    }

    // Lyrics drawer below transport controls when `lyrics_t > 0.05`
    if lt > 0.05 {
        let drawer_top = ctrl_y + 22.0;
        let drawer_rect = Rect::from_min_max(
            pos2(content_rect.left() + pad, drawer_top),
            pos2(content_rect.right() - pad, content_rect.bottom() - 10.0),
        );
        if drawer_rect.height() > 20.0 {
            draw_lyrics_drawer(ui, state, drawer_rect, alpha * lt, actions);
        }
    }
}

fn draw_lyrics_drawer(
    ui: &mut Ui,
    state: &mut AppState,
    rect: Rect,
    alpha: f32,
    actions: &mut UiActions,
) {
    ui.painter().rect_filled(
        rect,
        CornerRadius::same(12),
        with_alpha(CARD_BG, 0.72 * alpha),
    );

    // Expire manual scroll after 6 s of inactivity
    if state.lyric_manual {
        if let Some(at) = state.lyric_manual_at {
            if at.elapsed() >= Duration::from_secs(6) {
                state.lyric_manual = false;
                state.lyric_manual_at = None;
                state.wake_motion();
            }
        }
    }

    // Vertical wheel scroll over the lyrics viewport enters manual scroll mode
    let hover_scroll = ui.rect_contains_pointer(rect);
    if hover_scroll {
        let dy = ui.input(|i| i.smooth_scroll_delta.y);
        if dy.abs() > 0.5 {
            let line_count = match &state.lyrics {
                lyrics::Status::Synced(l) => l.len(),
                lyrics::Status::Plain(l) => l.len(),
                _ => 0,
            };
            if line_count > 0 {
                let max_idx = (line_count.saturating_sub(1)) as f64;
                let cur = if state.lyric_scroll < 0.0 {
                    0.0
                } else {
                    state.lyric_scroll
                };
                state.lyric_scroll = (cur - (dy as f64 / 24.0)).clamp(0.0, max_idx);
                state.lyric_scroll_v = 0.0;
                state.lyric_manual = true;
                state.lyric_manual_at = Some(Instant::now());
                state.wake_motion();
            }
        }
    }

    let mut clicked_seek: Option<f64> = None;
    let mut clicked_follow = false;
    let mut clicked_retry = false;
    let active_idx = state.lyric_target().max(0.0) as usize;
    let lyric_scroll = state.lyric_scroll;
    let lyric_manual = state.lyric_manual;

    match &state.lyrics {
        lyrics::Status::Synced(lines) if !lines.is_empty() => {
            let scroll = if lyric_scroll < 0.0 {
                active_idx as f64
            } else {
                lyric_scroll
            };
            let row_h = 26.0f32;
            let center_y = rect.center().y;
            let clip_painter = ui.painter().with_clip_rect(rect.shrink(4.0));

            for (i, line) in lines.iter().enumerate() {
                let y = center_y + ((i as f64 - scroll) as f32) * row_h;
                if y < rect.top() - row_h || y > rect.bottom() + row_h {
                    continue;
                }
                let is_active = i == active_idx;
                let dist = ((i as f64 - scroll).abs() as f32).min(3.0);
                let row_alpha = (1.0 - dist * 0.24).clamp(0.25, 1.0) * alpha;
                let row_rect = Rect::from_center_size(
                    pos2(rect.center().x, y),
                    vec2(rect.width() - 16.0, row_h),
                );
                let resp = ui.interact(
                    row_rect.intersect(rect),
                    Id::unique(("wisp_lyric_line", i)),
                    Sense::click(),
                );
                if resp.hovered() {
                    clip_painter.rect_filled(
                        row_rect,
                        CornerRadius::same(6),
                        with_alpha(WHITE, 0.06 * alpha),
                    );
                }
                clip_painter.text(
                    row_rect.center(),
                    Align2::CENTER_CENTER,
                    &line.text,
                    if is_active {
                        font_medium(13.5)
                    } else {
                        font_regular(12.0)
                    },
                    with_alpha(if is_active { WHITE } else { SECONDARY }, row_alpha),
                );
                if resp.clicked() {
                    clicked_seek = Some(line.time);
                }
            }

            // Floating "Follow" pill when user scrolled manually
            if lyric_manual {
                let follow_rect = Rect::from_min_size(
                    pos2(rect.right() - 62.0, rect.bottom() - 28.0),
                    vec2(54.0, 20.0),
                );
                let follow_resp =
                    ui.interact(follow_rect, Id::unique("wisp_lyric_follow"), Sense::click());
                ui.painter().rect_filled(
                    follow_rect,
                    CornerRadius::same(10),
                    with_alpha(
                        BLUE,
                        (if follow_resp.hovered() { 0.95 } else { 0.85 }) * alpha,
                    ),
                );
                ui.painter().text(
                    follow_rect.center(),
                    Align2::CENTER_CENTER,
                    "Follow",
                    font_medium(10.5),
                    with_alpha(WHITE, alpha),
                );
                if follow_resp.clicked() {
                    clicked_follow = true;
                }
            }
        }
        lyrics::Status::Plain(lines) if !lines.is_empty() => {
            let scroll = lyric_scroll.max(0.0);
            let row_h = 22.0f32;
            let clip_painter = ui.painter().with_clip_rect(rect.shrink(6.0));
            for (i, text) in lines.iter().enumerate() {
                let y = rect.top() + 14.0 + ((i as f64 - scroll) as f32) * row_h;
                if y < rect.top() - row_h || y > rect.bottom() + row_h {
                    continue;
                }
                clip_painter.text(
                    pos2(rect.center().x, y),
                    Align2::CENTER_CENTER,
                    text,
                    font_regular(12.0),
                    with_alpha(SECONDARY, alpha),
                );
            }
        }
        lyrics::Status::Loading => {
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                "Searching lyrics…",
                font_regular(12.0),
                with_alpha(SECONDARY, alpha),
            );
        }
        lyrics::Status::Failed => {
            ui.painter().text(
                pos2(rect.center().x, rect.center().y - 12.0),
                Align2::CENTER_CENTER,
                "Couldn't load lyrics",
                font_regular(12.0),
                with_alpha(SECONDARY, alpha),
            );
            let retry_rect = Rect::from_center_size(
                pos2(rect.center().x, rect.center().y + 14.0),
                vec2(64.0, 22.0),
            );
            let retry_resp =
                ui.interact(retry_rect, Id::unique("wisp_lyric_retry"), Sense::click());
            ui.painter().rect_filled(
                retry_rect,
                CornerRadius::same(11),
                with_alpha(
                    PILL_BG,
                    (if retry_resp.hovered() { 1.0 } else { 0.8 }) * alpha,
                ),
            );
            ui.painter().text(
                retry_rect.center(),
                Align2::CENTER_CENTER,
                "Retry",
                font_medium(11.0),
                with_alpha(WHITE, alpha),
            );
            if retry_resp.clicked() {
                clicked_retry = true;
            }
        }
        _ => {
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                "No lyrics found",
                font_regular(12.0),
                with_alpha(TERTIARY, alpha),
            );
        }
    }

    if let Some(t) = clicked_seek {
        state.play_pos = t;
        state.lyric_manual = false;
        state.lyric_manual_at = None;
        actions.media_seek_secs = Some(t.round() as i64);
        state.wake_motion();
    } else if clicked_follow {
        state.lyric_manual = false;
        state.lyric_manual_at = None;
        state.wake_motion();
    } else if clicked_retry {
        state.lyrics = lyrics::Status::Loading;
        actions.retry_lyrics = true;
    }
}

fn draw_prev_icon(ui: &Ui, c: egui::Pos2, alpha: f32) {
    let col = with_alpha(WHITE, alpha);
    ui.painter().line_segment(
        [pos2(c.x - 5.5, c.y - 5.0), pos2(c.x - 5.5, c.y + 5.0)],
        Stroke::new(1.8, col),
    );
    ui.painter().add(egui::Shape::convex_polygon(
        vec![
            pos2(c.x - 4.0, c.y),
            pos2(c.x + 5.0, c.y - 5.2),
            pos2(c.x + 5.0, c.y + 5.2),
        ],
        col,
        Stroke::NONE,
    ));
}

fn draw_next_icon(ui: &Ui, c: egui::Pos2, alpha: f32) {
    let col = with_alpha(WHITE, alpha);
    ui.painter().line_segment(
        [pos2(c.x + 5.5, c.y - 5.0), pos2(c.x + 5.5, c.y + 5.0)],
        Stroke::new(1.8, col),
    );
    ui.painter().add(egui::Shape::convex_polygon(
        vec![
            pos2(c.x + 4.0, c.y),
            pos2(c.x - 5.0, c.y - 5.2),
            pos2(c.x - 5.0, c.y + 5.2),
        ],
        col,
        Stroke::NONE,
    ));
}

fn draw_play_pause_icon(ui: &Ui, c: egui::Pos2, playing: bool, alpha: f32) {
    let col = with_alpha(Color32::from_rgb(16, 16, 18), alpha);
    if playing {
        let l = Rect::from_center_size(pos2(c.x - 3.2, c.y), vec2(2.8, 10.5));
        let r = Rect::from_center_size(pos2(c.x + 3.2, c.y), vec2(2.8, 10.5));
        ui.painter().rect_filled(l, CornerRadius::same(1), col);
        ui.painter().rect_filled(r, CornerRadius::same(1), col);
    } else {
        ui.painter().add(egui::Shape::convex_polygon(
            vec![
                pos2(c.x - 3.5, c.y - 5.5),
                pos2(c.x + 5.5, c.y),
                pos2(c.x - 3.5, c.y + 5.5),
            ],
            col,
            Stroke::NONE,
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lyrics::Line;
    use crate::notify::Notice;
    use crate::settings::Settings;
    use crate::state::{EXP_H, HEADER_H, NOTIF_H, NOTIF_W, NP_LYRICS_H, NP_W, POMO_W};
    use crate::ui::{notif::draw_notif_tab, pomo::draw_pomo_tab};
    use egui::{Event, Modifiers, PointerButton, RawInput};

    fn run_frame(ctx: &egui::Context, events: Vec<Event>, f: impl FnMut(&mut Ui)) {
        let mut raw = RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(736.0, 380.0))),
            time: Some(0.5),
            events,
            ..Default::default()
        };
        let mut out = ctx.run_ui(raw.take(), f);
        out.textures_delta.clear();
    }

    #[test]
    fn music_pomo_notif_tabs_render_cleanly_across_all_states() {
        let ctx = egui::Context::default();
        ctx.set_fonts(crate::gpu::egui_pass::load_wisp_fonts());
        let textures = TextureRegistry::default();
        let mut state = AppState::new(Settings::default(), 1.0, true);
        state.expanded = true;
        state.progress = 1.0;

        // 1. Music: idle -> playing -> synced lyrics + manual scroll -> plain -> failed retry
        let music_rect = Rect::from_min_size(
            pos2(100.0, HEADER_H as f32),
            vec2(NP_W as f32, (EXP_H - HEADER_H) as f32),
        );
        let mut actions = UiActions::default();
        run_frame(&ctx, vec![], |ui| {
            draw_music_tab(ui, &mut state, music_rect, 1.0, &textures, &mut actions);
        });

        state.media.playing = true;
        state.media.title = "Amazing Grace".into();
        state.media.artist = "Public Domain".into();
        state.media.duration = 180;
        state.play_pos = 42.0;
        state.vol_level = 0.7;
        state.lyrics_on = true;
        state.lyrics_t = 1.0;
        state.lyric_manual = true;
        state.lyric_manual_at = Some(Instant::now());
        state.lyrics = lyrics::Status::Synced(vec![
            Line {
                time: 0.0,
                text: "Amazing grace".into(),
            },
            Line {
                time: 30.0,
                text: "How sweet the sound".into(),
            },
        ]);
        let lyrics_rect = Rect::from_min_size(
            pos2(100.0, HEADER_H as f32),
            vec2(NP_W as f32, (NP_LYRICS_H - HEADER_H) as f32),
        );
        run_frame(&ctx, vec![], |ui| {
            draw_music_tab(ui, &mut state, lyrics_rect, 1.0, &textures, &mut actions);
        });

        state.lyrics = lyrics::Status::Plain(vec!["Line 1".into(), "Line 2".into()]);
        run_frame(&ctx, vec![], |ui| {
            draw_music_tab(ui, &mut state, lyrics_rect, 1.0, &textures, &mut actions);
        });

        state.lyrics = lyrics::Status::Failed;
        run_frame(&ctx, vec![], |ui| {
            draw_music_tab(ui, &mut state, lyrics_rect, 1.0, &textures, &mut actions);
        });

        // 2. Pomodoro: idle + running + stepper click
        let pomo_rect = Rect::from_min_size(
            pos2(100.0, HEADER_H as f32),
            vec2(POMO_W as f32, (EXP_H - HEADER_H) as f32),
        );
        run_frame(&ctx, vec![], |ui| {
            draw_pomo_tab(ui, &mut state, pomo_rect, 1.0, &mut actions);
        });
        // Click Start button to verify state mutation
        let start_pos = pos2(pomo_rect.right() - 102.0, pomo_rect.bottom() - 28.0);
        run_frame(
            &ctx,
            vec![
                Event::PointerMoved(start_pos),
                Event::PointerButton {
                    pos: start_pos,
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                },
            ],
            |ui| {
                draw_pomo_tab(ui, &mut state, pomo_rect, 1.0, &mut actions);
            },
        );
        run_frame(
            &ctx,
            vec![Event::PointerButton {
                pos: start_pos,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            }],
            |ui| {
                draw_pomo_tab(ui, &mut state, pomo_rect, 1.0, &mut actions);
            },
        );
        assert!(
            state.pomo.running,
            "clicking Start must toggle Pomodoro running"
        );

        // 3. Notifications: empty -> 5 notices -> dismiss
        let notif_rect = Rect::from_min_size(
            pos2(100.0, HEADER_H as f32),
            vec2(NOTIF_W as f32, (NOTIF_H - HEADER_H) as f32),
        );
        run_frame(&ctx, vec![], |ui| {
            draw_notif_tab(ui, &mut state, notif_rect, 1.0, &textures, &mut actions);
        });
        for i in 0..5 {
            state.notif_history.push(Notice {
                aumid: format!("App.{i}"),
                app: format!("App {i}"),
                title: format!("Message {i}"),
                body: "Body preview".into(),
                icon: None,
                picture: false,
                circle: false,
                arrival: 1000 + i as i64,
            });
        }
        run_frame(&ctx, vec![], |ui| {
            draw_notif_tab(ui, &mut state, notif_rect, 1.0, &textures, &mut actions);
        });
    }
}
