//! Collapsed Classic Notch, Floating Island pill + click-only side bubbles, notification toast,
//! and Minimal mode sliver — rendered in `egui` inside the fixed `CANVAS_W × CANVAS_H` canvas.
#![allow(dead_code)]

use std::time::{Duration, Instant};

use egui::{pos2, vec2, Align2, Color32, CornerRadius, Id, Image, Rect, Sense, Ui};

use crate::gpu::egui_pass::TextureRegistry;
use crate::island::{BubbleKind, IslandCenterOverride};
use crate::lyrics;
use crate::state::{
    format_clock_str, format_mmss, AppState, CANVAS_W, COL_H, TAB_MUSIC, TAB_NOTIF, TAB_POMO,
};
use crate::ui::theme::{
    font_medium, font_regular, from_rgb_u32, with_alpha, GREEN, ORANGE, RED, SECONDARY, TERTIARY,
    WHITE,
};
use crate::ui::widgets::{bell_icon, progress_ring, waveform_bars};
use crate::ui::UiActions;

/// Draws collapsed Notch / Floating Island contents, click-only side bubbles,
/// notification toast pill, and Minimal mode sliver.
pub(crate) fn draw_collapsed(
    ui: &mut Ui,
    state: &mut AppState,
    textures: &TextureRegistry,
    actions: &mut UiActions,
) {
    let geom = state.island_geometry();
    let origin_x = ((CANVAS_W - geom.total_w) * 0.5) as f32;
    let top_y = state.top_y_now() as f32;
    let main_rect = Rect::from_min_size(
        pos2(origin_x + geom.main_x as f32, top_y),
        vec2(geom.main_w as f32, state.panel_h_now() as f32),
    );
    let collapsed_alpha = (1.0 - (state.progress * 2.4).clamp(0.0, 1.0)) as f32;

    // 1. Minimal mode sliver indicator (fades in when `mini_t > 0.02` and collapsed).
    let mini_a = (state.mini_t as f32 * collapsed_alpha).clamp(0.0, 1.0);
    if mini_a > 0.02 {
        let dot_color = if state.media.playing {
            accent_color(state.album_tint, mini_a)
        } else if state.pomo.active() {
            with_alpha(ORANGE, mini_a)
        } else {
            with_alpha(WHITE, mini_a * 0.45)
        };
        let bar = Rect::from_center_size(main_rect.center(), vec2(26.0, 2.5));
        ui.painter()
            .rect_filled(bar, CornerRadius::same(2), dot_color);
    }

    // 2. Notification toast pill (collapsed toast overrides standard collapsed layout).
    let notice_a = (state.notice_t as f32 * collapsed_alpha).clamp(0.0, 1.0);
    if notice_a > 0.02 {
        if let Some(notice) = state.notice.clone() {
            draw_notice_toast(ui, main_rect, &notice, notice_a, textures, state, actions);
        }
    }

    // 3. Standard collapsed pill contents (Clock / Music / Collapsed Lyrics / Pomodoro).
    let base_a = (state.collapsed_fade() as f32 * collapsed_alpha).clamp(0.0, 1.0);
    if base_a > 0.02 {
        let slots = state.island_slots();
        let center_pomo = if state.is_island() {
            slots.center_pomo
        } else {
            state.pomo.active() && !state.collapsed_lyrics_active()
        };
        let pomo_a = (state.center_timer_t() as f32 * base_a).clamp(0.0, 1.0);
        let clyric_a = (state.clyric_t as f32 * base_a).clamp(0.0, 1.0);
        let play_a = (state.play_progress as f32 * base_a).clamp(0.0, 1.0);

        if center_pomo || pomo_a > 0.5 {
            draw_collapsed_pomo(ui, main_rect, state, pomo_a.max(base_a * 0.8));
        } else if clyric_a > 0.15 {
            draw_collapsed_lyrics(ui, main_rect, state, textures, clyric_a);
        } else if play_a > 0.15 {
            draw_collapsed_music(ui, main_rect, state, textures, play_a);
        } else {
            draw_collapsed_clock(ui, main_rect, state, base_a);
        }

        // Click on main collapsed pill expands the notch.
        let main_resp = ui.interact(main_rect, Id::unique("wisp_collapsed_main"), Sense::click());
        if main_resp.clicked() {
            state.expanded = true;
            state.island_hover_suppress_until = None;
            state.wake_motion();
            actions.request_layout_region = true;
        }
    }

    // 4. Floating Island click-only side bubbles (Left + Right).
    if collapsed_alpha > 0.02 && (state.is_island() || state.island_t > 0.01) {
        let slots = state.island_slots();
        let mut hovered_dir: i8 = 0;

        if let Some(circle) = geom.left {
            let kind = if slots.left != BubbleKind::None {
                slots.left
            } else {
                state.bubble_l_kind
            };
            let alpha = (state.bubble_l_t as f32 * collapsed_alpha).clamp(0.0, 1.0);
            if alpha > 0.02 && kind != BubbleKind::None {
                let (clicked, hovered) = draw_side_bubble(
                    ui,
                    Id::unique("wisp_island_bubble_left"),
                    pos2(origin_x + circle.cx as f32, top_y + circle.cy as f32),
                    circle.r as f32,
                    kind,
                    alpha,
                    state.bubble_l_hover as f32,
                    state,
                    textures,
                );
                if hovered {
                    hovered_dir = -1;
                }
                if clicked {
                    handle_bubble_click(state, kind, actions);
                }
            }
        }

        if let Some(circle) = geom.right {
            let kind = if slots.right != BubbleKind::None {
                slots.right
            } else {
                state.bubble_r_kind
            };
            let alpha = (state.bubble_r_t as f32 * collapsed_alpha).clamp(0.0, 1.0);
            if alpha > 0.02 && kind != BubbleKind::None {
                let (clicked, hovered) = draw_side_bubble(
                    ui,
                    Id::unique("wisp_island_bubble_right"),
                    pos2(origin_x + circle.cx as f32, top_y + circle.cy as f32),
                    circle.r as f32,
                    kind,
                    alpha,
                    state.bubble_r_hover as f32,
                    state,
                    textures,
                );
                if hovered {
                    hovered_dir = 1;
                }
                if clicked {
                    handle_bubble_click(state, kind, actions);
                }
            }
        }

        state.bubble_hovered = hovered_dir;
    } else {
        state.bubble_hovered = 0;
    }
}

fn draw_collapsed_clock(ui: &Ui, rect: Rect, state: &AppState, alpha: f32) {
    let clock = format_clock_str(state.settings.clock_24h);
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        clock,
        font_medium(13.0),
        with_alpha(WHITE, alpha * 0.92),
    );
}

fn draw_collapsed_music(
    ui: &Ui,
    rect: Rect,
    state: &AppState,
    textures: &TextureRegistry,
    alpha: f32,
) {
    let cy = rect.center().y;
    let art_rect = Rect::from_min_size(pos2(rect.left() + 10.0, cy - 11.0), vec2(22.0, 22.0));
    paint_artwork_thumb(ui, art_rect, 6, alpha, textures);

    // Subtle track title in the center if wide enough.
    if rect.width() > 160.0 {
        let title_rect = Rect::from_min_max(
            pos2(art_rect.right() + 8.0, rect.top()),
            pos2(rect.right() - 34.0, rect.bottom()),
        );
        let painter = ui.painter().with_clip_rect(title_rect);
        let label = if state.media.title.is_empty() {
            "Now Playing"
        } else {
            &state.media.title
        };
        painter.text(
            pos2(title_rect.left(), cy),
            Align2::LEFT_CENTER,
            label,
            font_medium(12.0),
            with_alpha(WHITE, alpha * 0.92),
        );
    }

    let phase = state.clock_start.elapsed().as_secs_f64();
    let eq_color = accent_color(state.album_tint, 1.0);
    waveform_bars(
        ui.painter(),
        rect.right() - 28.0,
        cy,
        13.0,
        eq_color,
        alpha,
        1.0,
        phase,
    );
}

fn draw_collapsed_lyrics(
    ui: &Ui,
    rect: Rect,
    state: &mut AppState,
    textures: &TextureRegistry,
    alpha: f32,
) {
    let cy = rect.center().y;
    let art_rect = Rect::from_min_size(pos2(rect.left() + 10.0, cy - 11.0), vec2(22.0, 22.0));
    paint_artwork_thumb(ui, art_rect, 6, alpha, textures);

    let active_line = match &state.lyrics {
        lyrics::Status::Synced(lines) => {
            let idx = (state.lyric_target().max(0.0) as usize).min(lines.len().saturating_sub(1));
            lines.get(idx).map(|l| l.text.as_str()).unwrap_or("")
        }
        lyrics::Status::Loading => "Loading lyrics…",
        _ => state.media.title.as_str(),
    };

    // Measure text width via `egui` galley to drive `state.lyric_w_target` smoothly.
    let galley = ui.painter().layout_no_wrap(
        active_line.to_string(),
        font_medium(12.5),
        with_alpha(WHITE, alpha * 0.95),
    );
    let desired_w =
        (galley.size().x as f64 + 78.0).clamp(crate::state::COL_W, crate::state::MAX_LYRIC_W);
    state.lyric_w_target = desired_w;

    let clip = Rect::from_min_max(
        pos2(art_rect.right() + 8.0, rect.top()),
        pos2(rect.right() - 34.0, rect.bottom()),
    );
    let painter = ui.painter().with_clip_rect(clip);
    let text_x = if galley.size().x <= clip.width() {
        clip.center().x - galley.size().x * 0.5
    } else {
        clip.left()
    };
    painter.galley(
        pos2(text_x, cy - galley.size().y * 0.5),
        galley,
        Color32::WHITE,
    );

    let phase = state.clock_start.elapsed().as_secs_f64();
    waveform_bars(
        ui.painter(),
        rect.right() - 28.0,
        cy,
        13.0,
        accent_color(state.album_tint, 1.0),
        alpha,
        1.0,
        phase,
    );
}

fn draw_collapsed_pomo(ui: &Ui, rect: Rect, state: &AppState, alpha: f32) {
    let now = Instant::now();
    let cy = rect.center().y;
    let frac = state.pomo.fraction(now) as f32;
    let ring_color = if state.pomo.running {
        ORANGE
    } else {
        SECONDARY
    };
    progress_ring(
        ui.painter(),
        pos2(rect.left() + 19.0, cy),
        8.5,
        2.2,
        frac,
        ring_color,
        alpha,
    );

    let rem = format_mmss(state.pomo.remaining(now));
    ui.painter().text(
        pos2(rect.left() + 36.0, cy),
        Align2::LEFT_CENTER,
        state.pomo.phase.label(),
        font_regular(12.0),
        with_alpha(SECONDARY, alpha),
    );
    ui.painter().text(
        pos2(rect.right() - 12.0, cy),
        Align2::RIGHT_CENTER,
        rem,
        font_medium(13.0),
        with_alpha(WHITE, alpha),
    );
}

fn draw_notice_toast(
    ui: &mut Ui,
    rect: Rect,
    notice: &crate::notify::Notice,
    alpha: f32,
    textures: &TextureRegistry,
    state: &mut AppState,
    actions: &mut UiActions,
) {
    let icon_rect = Rect::from_min_size(
        pos2(rect.left() + 14.0, rect.center().y - 18.0),
        vec2(36.0, 36.0),
    );
    let key = format!("{}#{}", notice.aumid, notice.arrival);
    if let Some(tid) = textures.notice_icon_id(&key) {
        let cr = if notice.circle { 18 } else { 9 };
        Image::from_texture((tid, icon_rect.size()))
            .corner_radius(CornerRadius::same(cr))
            .tint(with_alpha(Color32::WHITE, alpha))
            .paint_at(ui, icon_rect);
    } else {
        ui.painter().rect_filled(
            icon_rect,
            CornerRadius::same(10),
            with_alpha(Color32::from_rgb(44, 44, 48), alpha),
        );
        bell_icon(ui.painter(), icon_rect.center(), 16.0, WHITE, alpha, false);
    }

    let text_x = icon_rect.right() + 10.0;
    let text_clip = Rect::from_min_max(
        pos2(text_x, rect.top() + 8.0),
        pos2(rect.right() - 14.0, rect.bottom() - 8.0),
    );
    let painter = ui.painter().with_clip_rect(text_clip);
    painter.text(
        pos2(text_x, rect.top() + 14.0),
        Align2::LEFT_TOP,
        &notice.app,
        font_medium(11.0),
        with_alpha(TERTIARY, alpha),
    );
    painter.text(
        pos2(text_x, rect.top() + 29.0),
        Align2::LEFT_TOP,
        &notice.title,
        font_medium(13.0),
        with_alpha(WHITE, alpha),
    );
    if !notice.body.is_empty() {
        painter.text(
            pos2(text_x, rect.top() + 47.0),
            Align2::LEFT_TOP,
            &notice.body,
            font_regular(12.0),
            with_alpha(SECONDARY, alpha),
        );
    }

    let resp = ui.interact(rect, Id::unique("wisp_notice_toast"), Sense::click());
    if resp.clicked() {
        if !notice.aumid.is_empty() {
            actions.open_notice_aumid = Some(notice.aumid.clone());
        }
        state.notice_until = None;
        state.wake_motion();
        actions.request_layout_region = true;
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_side_bubble(
    ui: &mut Ui,
    id: Id,
    center: egui::Pos2,
    radius: f32,
    kind: BubbleKind,
    alpha: f32,
    hover_t: f32,
    state: &AppState,
    textures: &TextureRegistry,
) -> (bool, bool) {
    let hit = Rect::from_center_size(center, vec2(radius * 2.0, radius * 2.0));
    let resp = ui.interact(hit, id, Sense::click());

    // Subtle hover highlight ring inside the bubble.
    if hover_t > 0.01 {
        ui.painter().circle_filled(
            center,
            radius - 1.0,
            with_alpha(WHITE, 0.08 * hover_t * alpha),
        );
    }

    match kind {
        BubbleKind::Music => {
            let art_r = (radius - 4.0).max(8.0);
            let art_rect = Rect::from_center_size(center, vec2(art_r * 2.0, art_r * 2.0));
            if let Some(tid) = textures.artwork_id() {
                Image::from_texture((tid, art_rect.size()))
                    .corner_radius(CornerRadius::same(art_r.round() as u8))
                    .tint(with_alpha(Color32::WHITE, alpha))
                    .paint_at(ui, art_rect);
            } else {
                let phase = state.clock_start.elapsed().as_secs_f64();
                waveform_bars(
                    ui.painter(),
                    center.x - 8.5,
                    center.y,
                    12.0,
                    accent_color(state.album_tint, 1.0),
                    alpha,
                    1.0,
                    phase,
                );
            }
        }
        BubbleKind::Pomo => {
            let frac = state.pomo.fraction(Instant::now()) as f32;
            let color = if state.pomo.running { ORANGE } else { GREEN };
            progress_ring(ui.painter(), center, radius - 6.0, 2.3, frac, color, alpha);
            let rem_mins = (state.pomo.remaining(Instant::now()) / 60.0).ceil() as u32;
            ui.painter().text(
                center,
                Align2::CENTER_CENTER,
                format!("{rem_mins}"),
                font_medium(10.0),
                with_alpha(WHITE, alpha),
            );
        }
        BubbleKind::Notif => {
            bell_icon(
                ui.painter(),
                center,
                15.0,
                WHITE,
                alpha,
                state.notif_unread && !state.notif_history.is_empty(),
            );
        }
        BubbleKind::None => {}
    }

    (resp.clicked(), resp.hovered())
}

fn handle_bubble_click(state: &mut AppState, kind: BubbleKind, actions: &mut UiActions) {
    match kind {
        BubbleKind::Pomo => {
            // In-place swap: promote Pomodoro into the center pill without expanding!
            state.island_center_override = IslandCenterOverride::PreferPomo;
            state.expanded = false;
            state.island_hover_suppress_until = Some(Instant::now() + Duration::from_millis(450));
            state.wake_motion();
            actions.request_layout_region = true;
        }
        BubbleKind::Music => {
            if state.pomo.active() && state.media.playing {
                // Swap back to Music/Lyrics in the center pill without expanding!
                state.island_center_override = IslandCenterOverride::PreferMusic;
                state.expanded = false;
                state.island_hover_suppress_until =
                    Some(Instant::now() + Duration::from_millis(450));
            } else {
                state.active_tab = TAB_MUSIC;
                state.expanded = true;
            }
            state.wake_motion();
            actions.request_layout_region = true;
        }
        BubbleKind::Notif => {
            state.active_tab = TAB_NOTIF;
            state.notif_unread = false;
            state.expanded = true;
            state.island_hover_suppress_until = None;
            state.wake_motion();
            actions.request_layout_region = true;
        }
        BubbleKind::None => {}
    }
}

pub(crate) fn paint_artwork_thumb(
    ui: &Ui,
    rect: Rect,
    radius: u8,
    alpha: f32,
    textures: &TextureRegistry,
) {
    if let Some(tid) = textures.artwork_id() {
        Image::from_texture((tid, rect.size()))
            .corner_radius(CornerRadius::same(radius))
            .tint(with_alpha(Color32::WHITE, alpha))
            .paint_at(ui, rect);
    } else {
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(radius),
            with_alpha(Color32::from_rgb(44, 44, 48), alpha),
        );
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            "♪",
            font_medium((rect.height() * 0.45).clamp(11.0, 26.0)),
            with_alpha(SECONDARY, alpha),
        );
    }
}

pub(crate) fn accent_color(rgb: (u32, u32, u32), alpha: f32) -> Color32 {
    let packed = ((rgb.0.min(255)) << 16) | ((rgb.1.min(255)) << 8) | rgb.2.min(255);
    from_rgb_u32(packed, alpha)
}

#[allow(dead_code)]
fn _keep_imports() {
    let _ = (CANVAS_W, COL_H, RED, TAB_POMO);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lyrics::Line;
    use crate::settings::Settings;
    use egui::{Event, Modifiers, PointerButton, RawInput};

    #[test]
    fn collapsed_island_bubble_click_swaps_lyrics_and_pomo_in_place() {
        let mut s = Settings::default();
        s.notch_style = 1; // Floating Island
        s.collapsed_lyrics = true;
        let mut state = AppState::new(s, 1.0, true);
        state.island_t = 1.0;
        state.media.playing = true;
        state.lyrics_on = true;
        state.lyrics = lyrics::Status::Synced(vec![Line {
            time: 0.0,
            text: "Amazing Grace".into(),
        }]);
        state.play_pos = 1.0;
        state.pomo.toggle(Instant::now());
        // Advance springs so right Pomo bubble settles open
        for _ in 0..80 {
            state.advance(1.0 / 60.0);
        }

        let geom = state.island_geometry();
        let origin_x = ((CANVAS_W - geom.total_w) * 0.5) as f32;
        let right = geom
            .right
            .expect("Pomo bubble must appear on right when Lyrics take center");
        let click_pos = pos2(
            origin_x + right.cx as f32,
            state.top_y_now() as f32 + right.cy as f32,
        );

        let ctx = egui::Context::default();
        ctx.set_fonts(crate::gpu::egui_pass::load_wisp_fonts());
        let textures = TextureRegistry::default();
        let mut actions = UiActions::default();

        // Warm-up frame so egui registers widget hit rects before the click
        let mut raw_warm = RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(736.0, 380.0))),
            time: Some(0.05),
            ..Default::default()
        };
        let mut out = ctx.run_ui(raw_warm.take(), |ui| {
            draw_collapsed(ui, &mut state, &textures, &mut actions);
        });
        out.textures_delta.clear();

        // Frame 1: pointer down
        let mut raw_down = RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(736.0, 380.0))),
            time: Some(0.1),
            events: vec![
                Event::PointerMoved(click_pos),
                Event::PointerButton {
                    pos: click_pos,
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                },
            ],
            ..Default::default()
        };
        let mut out = ctx.run_ui(raw_down.take(), |ui| {
            draw_collapsed(ui, &mut state, &textures, &mut actions);
        });
        out.textures_delta.clear();

        // Frame 2: pointer release -> click!
        let mut raw_up = RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(736.0, 380.0))),
            time: Some(0.15),
            events: vec![Event::PointerButton {
                pos: click_pos,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            }],
            ..Default::default()
        };
        let mut out = ctx.run_ui(raw_up.take(), |ui| {
            draw_collapsed(ui, &mut state, &textures, &mut actions);
        });
        out.textures_delta.clear();

        assert_eq!(
            state.island_center_override,
            IslandCenterOverride::PreferPomo
        );
        assert!(!state.expanded);
        assert!(state.island_hover_suppress_until.is_some());
        assert!(actions.request_layout_region);
    }
}
