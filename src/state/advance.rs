//! Frame-tick spring integration (`advance`), per-page animation drivers, and notice queue updates.

use crate::*;

impl State {
    pub(crate) fn advance(&mut self, dt: f64) -> bool {
        self.advance_with_clock(dt, dt)
    }
    /// Advances visual springs by `dt` (clamped for smooth motion wakes) while advancing the live
    /// playback clock `play_pos` by true wall-clock `clock_dt` so `PACE_AMBIENT` (33 ms) and
    /// `PACE_IDLE` (100 ms) ticks never slow down song progress or synced lyrics.
    pub(crate) fn advance_with_clock(&mut self, dt: f64, clock_dt: f64) -> bool {
        let geom_target = if self.expanded { 1. } else { 0. };
        let geom_animating = if self.progress == geom_target && self.velocity == 0. {
            false
        } else if self.reduced_motion {
            self.progress = geom_target;
            self.velocity = 0.;
            true
        } else {
            let omega = 22.;
            let displacement = self.progress - geom_target;
            let c = self.velocity + omega * displacement;
            let decay = (-omega * dt).exp();
            self.progress = (geom_target + (displacement + c * dt) * decay).clamp(0., 1.);
            self.velocity = (self.velocity - omega * c * dt) * decay;
            if (self.progress - geom_target).abs() < 0.0001 && self.velocity.abs() < 0.002 {
                self.progress = geom_target;
                self.velocity = 0.;
            }
            true
        };
        let play_target = if self.media.playing { 1. } else { 0. };
        let play_animating = if self.play_progress == play_target && self.play_velocity == 0. {
            false
        } else if self.reduced_motion {
            self.play_progress = play_target;
            self.play_velocity = 0.;
            true
        } else {
            let omega = 22.;
            let displacement = self.play_progress - play_target;
            let c = self.play_velocity + omega * displacement;
            let decay = (-omega * dt).exp();
            self.play_progress = (play_target + (displacement + c * dt) * decay).clamp(0., 1.);
            self.play_velocity = (self.play_velocity - omega * c * dt) * decay;
            if (self.play_progress - play_target).abs() < 0.0001 && self.play_velocity.abs() < 0.002
            {
                self.play_progress = play_target;
                self.play_velocity = 0.;
            }
            true
        };
        if self.active_tab != self.tab_to {
            if self.active_tab == self.tab_from && self.tab_t < 1. {
                // Reversing mid-switch keeps the current position and momentum.
                self.tab_from = self.tab_to;
                self.tab_t = (1. - self.tab_t).clamp(0., 1.);
                self.tab_vel = -self.tab_vel;
            } else {
                if self.tab_t < 0.5 {
                    self.tab_to = self.tab_from;
                }
                self.tab_from = self.tab_to;
                self.tab_t = 0.;
                self.tab_vel = 0.;
            }
            self.tab_to = self.active_tab;
            if self.active_tab == TAB_NOTIF {
                self.notif_enter_t = 0.;
                self.notif_enter_v = 0.;
            }
        }
        let hidden = !self.expanded && self.progress == 0.;
        let tab_animating = if self.reduced_motion || hidden {
            let moving = self.tab_t != 1. || self.tab_vel != 0.;
            self.tab_t = 1.;
            self.tab_vel = 0.;
            moving
        } else {
            spring(&mut self.tab_t, &mut self.tab_vel, 1., 19., 0.86, dt)
        };
        let width_target = page_w(self.active_tab);
        let width_animating = if self.reduced_motion || hidden {
            let moving = self.panel_w != width_target || self.panel_vel != 0.;
            self.panel_w = width_target;
            self.panel_vel = 0.;
            moving
        } else {
            spring(
                &mut self.panel_w,
                &mut self.panel_vel,
                width_target,
                19.,
                0.78,
                dt,
            )
        };
        let height_target = self.page_h(self.active_tab);
        let height_animating = if self.reduced_motion || hidden {
            let moving = self.panel_h != height_target || self.panel_hv != 0.;
            self.panel_h = height_target;
            self.panel_hv = 0.;
            moving
        } else {
            spring(
                &mut self.panel_h,
                &mut self.panel_hv,
                height_target,
                19.,
                0.78,
                dt,
            )
        };
        let lyrics_target = if self.lyrics_on { 1. } else { 0. };
        let lyrics_animating = if self.reduced_motion || hidden {
            let moving = self.lyrics_t != lyrics_target || self.lyrics_tv != 0.;
            self.lyrics_t = lyrics_target;
            self.lyrics_tv = 0.;
            moving
        } else {
            spring(
                &mut self.lyrics_t,
                &mut self.lyrics_tv,
                lyrics_target,
                19.,
                0.9,
                dt,
            )
        };
        if self.media.playing {
            self.play_pos += clock_dt.max(0.0);
            if self.media.duration > 0 {
                self.play_pos = self.play_pos.min(self.media.duration as f64);
            }
        }
        // Lyrics glide to the sung line on a soft spring, like Apple Music.
        // lyric_scroll always tracks the sung line (for collapsed lyrics & active emphasis);
        // lyric_view_scroll tracks the expanded viewport (manual target while browsing, then back to line_target).
        let line_target = self.lyric_target();
        let has_scrollable_lyrics = matches!(
            &self.lyrics,
            lyrics::Status::Synced(lines) if lines.len() > 1
        ) || matches!(
            &self.lyrics,
            lyrics::Status::Plain(lines) if lines.len() > 1
        );
        if !self.expanded || !self.lyrics_on || !has_scrollable_lyrics {
            self.lyric_manual_until = None;
        } else if let Some(until) = self.lyric_manual_until {
            if std::time::Instant::now() >= until {
                self.lyric_manual_until = None;
            }
        }
        let scroll_animating = if self.reduced_motion {
            let moving = self.lyric_scroll != line_target;
            self.lyric_scroll = line_target;
            self.lyric_vel = 0.;
            moving
        } else {
            spring(
                &mut self.lyric_scroll,
                &mut self.lyric_vel,
                line_target,
                11.,
                0.92,
                dt,
            )
        };
        let view_target = if self.lyric_manual_until.is_some() {
            self.lyric_manual_target
        } else {
            line_target
        };
        let view_scroll_animating = if self.reduced_motion {
            let moving = self.lyric_view_scroll != view_target || self.lyric_view_vel != 0.;
            self.lyric_view_scroll = view_target;
            self.lyric_view_vel = 0.;
            moving
        } else {
            spring(
                &mut self.lyric_view_scroll,
                &mut self.lyric_view_vel,
                view_target,
                if self.lyric_manual_until.is_some() {
                    18.
                } else {
                    11.
                },
                0.92,
                dt,
            )
        };
        let follow_target = if self.lyric_manual_until.is_some() && self.lyrics_t > 0.5 {
            1.
        } else {
            0.
        };
        let follow_animating = if self.reduced_motion {
            let moving = self.lyric_follow_t != follow_target || self.lyric_follow_tv != 0.;
            self.lyric_follow_t = follow_target;
            self.lyric_follow_tv = 0.;
            moving
        } else {
            spring(
                &mut self.lyric_follow_t,
                &mut self.lyric_follow_tv,
                follow_target,
                22.,
                0.86,
                dt,
            )
        };
        if self.dragging_input().is_some()
            && (self.dragging_input() != self.active_input() || !self.expanded)
        {
            unsafe {
                ReleaseCapture();
            }
            self.end_input_drag();
        }
        if self.active_tab != TAB_TODO || !self.expanded {
            if self.todo_editor.dragging {
                unsafe {
                    ReleaseCapture();
                }
            }
            self.todo_editor.end_interaction();
            self.todo_editing = false;
        }
        if self.active_tab != TAB_CAL || !self.expanded {
            self.input_editors[0].end_interaction();
            self.cal_editing = false;
        }
        if self.active_tab != TAB_QUICK || !self.expanded {
            self.input_editors[1..]
                .iter_mut()
                .for_each(todo_input::Editor::end_interaction);
            self.quick_editing = false;
            self.quick_add_mode = false;
            self.quick_add_t = 0.;
            self.quick_add_tv = 0.;
        }
        let timer_target = if self.pomo.active() { 1. } else { 0. };
        let timer_animating = if self.reduced_motion {
            let moving = self.timer_t != timer_target || self.timer_vel != 0.;
            self.timer_t = timer_target;
            self.timer_vel = 0.;
            moving
        } else {
            spring(
                &mut self.timer_t,
                &mut self.timer_vel,
                timer_target,
                22.,
                1.,
                dt,
            )
        };
        if !self.is_island() || !self.pomo.active() || !self.media.playing {
            self.island_center_override = island::IslandCenterOverride::Auto;
        }
        let island_goal = if self.is_island() { 1. } else { 0. };
        let island_animating = spring_to(
            &mut self.island_t,
            &mut self.island_v,
            island_goal,
            16.,
            0.68,
            self.reduced_motion,
            dt,
        );
        let slots = self.island_slots();
        let pomo_center_active = if self.is_island() {
            slots.center_pomo
        } else {
            self.pomo.active()
        };
        let pomo_center_goal = if pomo_center_active { 1. } else { 0. };
        let pomo_center_animating = spring_to(
            &mut self.pomo_center_t,
            &mut self.pomo_center_v,
            pomo_center_goal,
            20.,
            0.86,
            self.reduced_motion,
            dt,
        );
        let bubble_count = slots.bubble_count();
        let notif_bubble = slots.bubble_kinds().any(|k| k == island::BubbleKind::Notif);
        let active = self.collapsed_lyrics_active();
        let clyric_target = if active { 1. } else { 0. };
        let lyric_cap = island::effective_lyric_cap(
            self.is_island(),
            bubble_count,
            notif_bubble,
            NOTIF_W,
            MAX_LYRIC_W,
        );
        let lyric_w_target = if active {
            self.lyric_w_target.min(lyric_cap)
        } else {
            COL_W
        };
        let clyric_animating = if self.reduced_motion {
            let moving = self.clyric_t != clyric_target || self.lyric_w != lyric_w_target;
            self.clyric_t = clyric_target;
            self.clyric_tv = 0.;
            self.lyric_w = lyric_w_target;
            self.lyric_wv = 0.;
            moving
        } else {
            let a = spring(
                &mut self.clyric_t,
                &mut self.clyric_tv,
                clyric_target,
                19.,
                0.9,
                dt,
            );
            let b = spring(
                &mut self.lyric_w,
                &mut self.lyric_wv,
                lyric_w_target,
                16.,
                0.8,
                dt,
            );
            a || b
        };
        // Settings switches glide to their values.
        let mut settings_animating = false;
        for (k, &(_, item)) in SETTING_ROWS.iter().enumerate() {
            let target = if self.setting_on(item) { 1. } else { 0. };
            if self.reduced_motion {
                settings_animating |= self.switch_t[k] != target;
                self.switch_t[k] = target;
                self.switch_v[k] = 0.;
            } else {
                settings_animating |= spring(
                    &mut self.switch_t[k],
                    &mut self.switch_v[k],
                    target,
                    24.,
                    0.82,
                    dt,
                );
            }
        }
        // Calendar agenda: the composer unfolds, and a newly picked date's events fade in.
        let date = (
            self.calendar.selected_year,
            self.calendar.selected_month,
            self.calendar.selected_day,
        );
        if date != self.agenda_key {
            self.agenda_key = date;
            self.agenda_t = 0.;
            self.agenda_v = 0.;
        }
        let compose_target = if self.cal_editing { 1. } else { 0. };
        let agenda_animating = if self.reduced_motion {
            let moving = self.compose_t != compose_target || self.agenda_t != 1.;
            (self.compose_t, self.compose_v) = (compose_target, 0.);
            (self.agenda_t, self.agenda_v) = (1., 0.);
            moving
        } else {
            let a = spring(
                &mut self.compose_t,
                &mut self.compose_v,
                compose_target,
                22.,
                0.86,
                dt,
            );
            let b = spring(&mut self.agenda_t, &mut self.agenda_v, 1., 14., 1., dt);
            a || b
        };
        // Minimal mode: the closed notch shrinks to a sliver at the top edge while it would cover a window.
        let mini_target = if self.covered && !self.expanded {
            1.
        } else {
            0.
        };
        let mini_animating = if self.reduced_motion {
            let moving = self.mini_t != mini_target || self.mini_v != 0.;
            self.mini_t = mini_target;
            self.mini_v = 0.;
            moving
        } else {
            spring(
                &mut self.mini_t,
                &mut self.mini_v,
                mini_target,
                19.,
                0.86,
                dt,
            )
        };
        // The notification pill pops open with a slight overshoot, like the Dynamic Island.
        let notice_target = if self.notice_until.is_some() { 1. } else { 0. };
        let notice_animating = if self.reduced_motion {
            let moving = self.notice_t != notice_target || self.notice_v != 0.;
            self.notice_t = notice_target;
            self.notice_v = 0.;
            moving
        } else {
            spring(
                &mut self.notice_t,
                &mut self.notice_v,
                notice_target,
                17.,
                0.72,
                dt,
            )
        };
        // Notification Center card entrance, smooth scrolling, dismiss cascade, and bell badge animations.
        let notif_enter_target = if self.expanded && self.active_tab == TAB_NOTIF {
            1.
        } else {
            0.
        };
        let notif_enter_animating = if self.reduced_motion {
            let moving = self.notif_enter_t != notif_enter_target || self.notif_enter_v != 0.;
            self.notif_enter_t = notif_enter_target;
            self.notif_enter_v = 0.;
            moving
        } else {
            spring(
                &mut self.notif_enter_t,
                &mut self.notif_enter_v,
                notif_enter_target,
                20.,
                0.82,
                dt,
            )
        };
        let notif_scroll_animating = if self.reduced_motion {
            let moving =
                self.notif_scroll_pos != self.notif_scroll as f64 || self.notif_scroll_vel != 0.;
            self.notif_scroll_pos = self.notif_scroll as f64;
            self.notif_scroll_vel = 0.;
            moving
        } else {
            spring(
                &mut self.notif_scroll_pos,
                &mut self.notif_scroll_vel,
                self.notif_scroll as f64,
                22.,
                0.86,
                dt,
            )
        };
        let notif_shift_animating = if self.reduced_motion {
            let moving = self.notif_shift_y != 0. || self.notif_shift_v != 0.;
            self.notif_shift_y = 0.;
            self.notif_shift_v = 0.;
            moving
        } else {
            spring(
                &mut self.notif_shift_y,
                &mut self.notif_shift_v,
                0.,
                22.,
                0.85,
                dt,
            )
        };
        let mut dismissing_animating = false;
        for d in &mut self.dismissing_notifs {
            if self.reduced_motion {
                d.progress = 1.0;
                dismissing_animating = true;
            } else {
                dismissing_animating |=
                    spring(&mut d.progress, &mut d.velocity, 1.0, 22., 0.82, dt);
            }
        }
        self.dismissing_notifs.retain(|d| d.progress < 0.98);
        let notif_bell_animating = if self.reduced_motion {
            let moving = self.notif_bell_bounce != 0. || self.notif_bell_bounce_v != 0.;
            self.notif_bell_bounce = 0.;
            self.notif_bell_bounce_v = 0.;
            moving
        } else {
            spring(
                &mut self.notif_bell_bounce,
                &mut self.notif_bell_bounce_v,
                0.,
                18.,
                0.72,
                dt,
            )
        };
        let badge_target = if self.notif_unread && !self.notif_history.is_empty() {
            1.
        } else {
            0.
        };
        let notif_badge_animating = if self.reduced_motion {
            let moving = self.notif_badge_t != badge_target || self.notif_badge_v != 0.;
            self.notif_badge_t = badge_target;
            self.notif_badge_v = 0.;
            moving
        } else {
            spring(
                &mut self.notif_badge_t,
                &mut self.notif_badge_v,
                badge_target,
                22.,
                0.75,
                dt,
            )
        };
        let quick_drag_scrolled = self.advance_quick_drag_scroll(dt);
        self.clamp_quick_scroll(false);
        let quick_scroll_animating = if self.reduced_motion {
            let moving =
                self.quick_scroll_pos != self.quick_scroll as f64 || self.quick_scroll_vel != 0.;
            self.quick_scroll_pos = self.quick_scroll as f64;
            self.quick_scroll_vel = 0.;
            moving
        } else {
            spring(
                &mut self.quick_scroll_pos,
                &mut self.quick_scroll_vel,
                self.quick_scroll as f64,
                22.,
                0.86,
                dt,
            )
        };
        let settings_win_animating = self.settings_win.advance(
            self.updater.auto,
            self.settings.notch_style,
            self.settings.bg_style,
            self.settings.bg_opacity,
            self.settings.bg_pos,
            self.reduced_motion,
            dt,
        );
        self.settings_win_moving = settings_animating || settings_win_animating;
        let quick_add_target = if self.quick_add_mode { 1. } else { 0. };
        let quick_add_animating = if self.reduced_motion {
            let moving = self.quick_add_t != quick_add_target || self.quick_add_tv != 0.;
            self.quick_add_t = quick_add_target;
            self.quick_add_tv = 0.;
            moving
        } else {
            spring(
                &mut self.quick_add_t,
                &mut self.quick_add_tv,
                quick_add_target,
                22.,
                0.86,
                dt,
            )
        };
        if !self.quick_add_mode
            && self.quick_add_t <= 0.001
            && (!self.quick_name_input.is_empty()
                || !self.quick_cmd_input.is_empty()
                || self.quick_add_field != 0)
        {
            self.clear_quick_add_inputs();
        }
        let quick_animating = self.advance_quick_motion(dt);
        let header_hover_animating = self.advance_header_hover(dt);
        let pomo_animating = self.advance_pomo_anim(dt);
        let music_animating = self.advance_music_anim(dt);
        let cal_animating = self.advance_cal_anim(dt);
        let todo_animating = self.advance_todo_anim(dt);
        let shelf_animating = self.advance_shelf_anim(dt);
        let quick_ui_animating = self.advance_quick_anim(dt);
        let notif_ui_animating = self.advance_notif_anim(dt);
        let br_target = if slots.right != island::BubbleKind::None {
            if slots.left == island::BubbleKind::None && self.bubble_l_kind == slots.right {
                // Promoting from left to right: clear left icon immediately so two identical
                // bubbles never appear concurrently while the left circle retracts.
                self.bubble_l_kind = island::BubbleKind::None;
            }
            self.bubble_r_kind = slots.right;
            1.
        } else {
            0.
        };
        let bl_target = if slots.left != island::BubbleKind::None {
            self.bubble_l_kind = slots.left;
            1.
        } else {
            0.
        };
        let mut bubble_animating = spring_to(
            &mut self.bubble_r_t,
            &mut self.bubble_r_v,
            br_target,
            18.,
            0.85,
            self.reduced_motion,
            dt,
        );
        bubble_animating |= spring_to(
            &mut self.bubble_l_t,
            &mut self.bubble_l_v,
            bl_target,
            18.,
            0.85,
            self.reduced_motion,
            dt,
        );
        if self.bubble_r_t < 0.005 && slots.right == island::BubbleKind::None {
            self.bubble_r_kind = island::BubbleKind::None;
        }
        if self.bubble_l_t < 0.005 && slots.left == island::BubbleKind::None {
            self.bubble_l_kind = island::BubbleKind::None;
        }
        let mut bubble_hover_animating = spring_to(
            &mut self.bubble_r_hover,
            &mut self.bubble_r_hover_v,
            if self.bubble_hovered == 1 && self.bubble_r_t > 0.2 {
                1.
            } else {
                0.
            },
            24.,
            0.9,
            self.reduced_motion,
            dt,
        );
        bubble_hover_animating |= spring_to(
            &mut self.bubble_l_hover,
            &mut self.bubble_l_hover_v,
            if self.bubble_hovered == -1 && self.bubble_l_t > 0.2 {
                1.
            } else {
                0.
            },
            24.,
            0.9,
            self.reduced_motion,
            dt,
        );
        self.ui_animating = pomo_animating
            || music_animating
            || cal_animating
            || todo_animating
            || shelf_animating
            || quick_ui_animating
            || notif_ui_animating
            || bubble_hover_animating;
        geom_animating
            || play_animating
            || tab_animating
            || width_animating
            || timer_animating
            || height_animating
            || lyrics_animating
            || scroll_animating
            || view_scroll_animating
            || follow_animating
            || clyric_animating
            || notice_animating
            || mini_animating
            || island_animating
            || pomo_center_animating
            || bubble_animating
            || settings_animating
            || settings_win_animating
            || agenda_animating
            || notif_enter_animating
            || notif_scroll_animating
            || notif_shift_animating
            || dismissing_animating
            || notif_bell_animating
            || notif_badge_animating
            || quick_drag_scrolled
            || quick_scroll_animating
            || quick_add_animating
            || quick_animating
            || header_hover_animating
            || self.ui_animating
    }
    pub(crate) fn advance_pomo_anim(&mut self, dt: f64) -> bool {
        let rm = self.reduced_motion;
        let on_pomo = self.expanded && self.active_tab == TAB_POMO;
        let phase_idx = tasks::Phase::ALL
            .iter()
            .position(|&p| p == self.pomo.phase)
            .unwrap_or(0);
        let (can_less, can_more) = self.pomo.can_adjust();
        let can_step = [can_less, can_more];
        let mut m = false;
        m |= spring_to(
            &mut self.pomo_anim.seg_pos,
            &mut self.pomo_anim.seg_vel,
            phase_idx as f64,
            26.,
            0.82,
            rm,
            dt,
        );
        m |= spring_to(
            &mut self.pomo_anim.color_t,
            &mut self.pomo_anim.color_v,
            if phase_idx == 0 { 0. } else { 1. },
            18.,
            0.90,
            rm,
            dt,
        );
        m |= spring_to(
            &mut self.pomo_anim.step_t,
            &mut self.pomo_anim.step_v,
            if self.pomo.active() { 0. } else { 1. },
            22.,
            0.86,
            rm,
            dt,
        );
        m |= spring_to(
            &mut self.pomo_anim.run_t,
            &mut self.pomo_anim.run_v,
            if self.pomo.running { 1. } else { 0. },
            22.,
            0.86,
            rm,
            dt,
        );
        for i in 0..3 {
            let target = if on_pomo && phase_idx != i && self.hover == 4000 + i as i32 {
                1.
            } else {
                0.
            };
            m |= spring_to(
                &mut self.pomo_anim.seg_hover[i],
                &mut self.pomo_anim.seg_hover_v[i],
                target,
                26.,
                0.86,
                rm,
                dt,
            );
        }
        for i in 0..2 {
            let active = on_pomo && !self.pomo.active() && can_step[i];
            let ht = if active && self.hover == 4020 + i as i32 {
                1.
            } else {
                0.
            };
            let pt = if active && self.pressed == 4020 + i as i32 {
                1.
            } else {
                0.
            };
            m |= spring_to(
                &mut self.pomo_anim.step_hover[i],
                &mut self.pomo_anim.step_hover_v[i],
                ht,
                26.,
                0.86,
                rm,
                dt,
            );
            m |= spring_to(
                &mut self.pomo_anim.step_press[i],
                &mut self.pomo_anim.step_press_v[i],
                pt,
                28.,
                0.86,
                rm,
                dt,
            );
        }
        m |= spring_to(
            &mut self.pomo_anim.reset_hover,
            &mut self.pomo_anim.reset_hover_v,
            if on_pomo && (self.hover == 4010 || self.pressed == 4010) {
                1.
            } else {
                0.
            },
            24.,
            0.86,
            rm,
            dt,
        );
        m |= spring_to(
            &mut self.pomo_anim.start_hover,
            &mut self.pomo_anim.start_hover_v,
            if on_pomo && (self.hover == 4011 || self.pressed == 4011) {
                1.
            } else {
                0.
            },
            24.,
            0.86,
            rm,
            dt,
        );
        m
    }
    pub(crate) fn advance_music_anim(&mut self, dt: f64) -> bool {
        let rm = self.reduced_motion;
        let on_music = self.expanded && self.active_tab == TAB_MUSIC;
        let hits = [0, 1, 2, 5, 6];
        let mut m = false;
        for (i, &code) in hits.iter().enumerate() {
            let ht = if on_music && self.hover == code {
                1.
            } else {
                0.
            };
            let pt = if on_music && self.pressed == code {
                1.
            } else {
                0.
            };
            m |= spring_to(
                &mut self.music_anim.btn_hover[i],
                &mut self.music_anim.btn_hover_v[i],
                ht,
                28.,
                0.82,
                rm,
                dt,
            );
            m |= spring_to(
                &mut self.music_anim.btn_press[i],
                &mut self.music_anim.btn_press_v[i],
                pt,
                30.,
                0.84,
                rm,
                dt,
            );
        }
        m |= spring_to(
            &mut self.music_anim.lyrics_btn_t,
            &mut self.music_anim.lyrics_btn_v,
            if self.lyrics_on { 1. } else { 0. },
            24.,
            0.84,
            rm,
            dt,
        );
        if self.vol_level >= 0. {
            self.music_anim.vol_display_level = self.vol_level;
            self.music_anim.vol_display_muted = self.vol_muted;
        }
        let vol_vis_target = if self.vol_level >= 0. { 1. } else { 0. };
        if self.reveal() < 0.05 {
            // Snap before the Music page starts revealing so cached volume opens in lockstep
            // with transport controls instead of lagging behind them.
            self.music_anim.vol_vis_t = vol_vis_target;
            self.music_anim.vol_vis_v = 0.;
        } else {
            m |= spring_to(
                &mut self.music_anim.vol_vis_t,
                &mut self.music_anim.vol_vis_v,
                vol_vis_target,
                22.,
                0.88,
                rm,
                dt,
            );
        }
        m |= spring_to(
            &mut self.music_anim.vol_th_t,
            &mut self.music_anim.vol_th_v,
            if on_music && (self.hover == 7 || self.vol_drag) {
                1.
            } else {
                0.
            },
            26.,
            0.84,
            rm,
            dt,
        );
        m |= spring_to(
            &mut self.music_anim.seek_th_t,
            &mut self.music_anim.seek_th_v,
            if on_music && self.hover == 8 { 1. } else { 0. },
            26.,
            0.84,
            rm,
            dt,
        );
        m |= spring_to(
            &mut self.music_anim.follow_hover,
            &mut self.music_anim.follow_hover_v,
            if on_music && self.hover == 9 { 1. } else { 0. },
            26.,
            0.86,
            rm,
            dt,
        );
        m
    }
    pub(crate) fn advance_cal_anim(&mut self, dt: f64) -> bool {
        let rm = self.reduced_motion;
        let on_cal = self.expanded && self.active_tab == TAB_CAL;
        let cur = (self.calendar.view_year, self.calendar.view_month);
        let mut m = false;
        if cur != self.cal_anim.view_key {
            let old_ym = self.cal_anim.view_key.0 * 12 + self.cal_anim.view_key.1 as i32;
            let new_ym = cur.0 * 12 + cur.1 as i32;
            self.cal_anim.month_dir = if new_ym >= old_ym { 1. } else { -1. };
            self.cal_anim.from_month = self.cal_anim.view_key;
            self.cal_anim.view_key = cur;
            self.cal_anim.month_t = if rm { 1. } else { 0. };
            self.cal_anim.month_v = 0.;
            self.cal_anim.day_hover.reset();
            m = true;
        }
        m |= spring_to(
            &mut self.cal_anim.month_t,
            &mut self.cal_anim.month_v,
            1.,
            20.,
            0.86,
            rm,
            dt,
        );
        let nav_codes = [5001, 5002, 5003];
        for (i, &code) in nav_codes.iter().enumerate() {
            m |= spring_to(
                &mut self.cal_anim.nav_hover[i],
                &mut self.cal_anim.nav_hover_v[i],
                if on_cal && self.hover == code { 1. } else { 0. },
                26.,
                0.86,
                rm,
                dt,
            );
        }
        let col = 26.;
        let gx = CAL_W - 24. - col * 7.;
        let days = tasks::days_in_month(cur.0, cur.1) as i32;
        let first = tasks::first_weekday_of_month(cur.0, cur.1) as i32;
        let day_rect = |day: i32| -> Option<(f64, f64, f64, f64)> {
            if !(1..=days).contains(&day) {
                return None;
            }
            let cell = first + day - 1;
            let (c, r) = ((cell % 7) as f64, (cell / 7) as f64);
            Some((gx + c * col + col / 2. - 10., 84. + r * 22., 20., 20.))
        };
        if !self.expanded && self.progress < 0.01 {
            m |= self.cal_anim.day_hover.reset();
            m |= self.cal_anim.row_hover.reset();
        } else if self.cal_anim.month_t < 0.95 {
            m |= self.cal_anim.day_hover.reset();
        } else {
            let day_target = if on_cal && (5101..=5131).contains(&self.hover) {
                let d = self.hover - 5100;
                day_rect(d).map(|(x, y, w, h)| (d, x, y, w, h))
            } else {
                None
            };
            let day_anchor = if self.cal_anim.day_hover.last >= 1 {
                day_rect(self.cal_anim.day_hover.last)
            } else {
                None
            };
            m |= self
                .cal_anim
                .day_hover
                .advance(day_target, day_anchor, rm, dt);
        }

        // Left-pane agenda scroll, row hover, input hover, and composer buttons.
        let c = self.compose_t.clamp(0., 1.);
        let (closed_y, open_y) = (AGENDA_FIELD_Y + AGENDA_FIELD_H + 8., AGENDA_BTN_Y + 34.);
        let list_y = closed_y + (open_y - closed_y) * c;
        let rows = self.agenda_rows().1;
        let sched_len = self.calendar.selected_schedule_count();
        let max_scroll = sched_len.saturating_sub(rows);
        self.cal_scroll = self.cal_scroll.min(max_scroll);
        m |= spring_to(
            &mut self.cal_anim.scroll_pos,
            &mut self.cal_anim.scroll_vel,
            self.cal_scroll as f64,
            22.,
            0.86,
            rm,
            dt,
        );
        let row_rect = |idx: i32| -> Option<(f64, f64, f64, f64)> {
            if idx < 0 || idx as usize >= sched_len {
                return None;
            }
            let ry = list_y + (idx as f64 - self.cal_anim.scroll_pos) * AGENDA_ROW_H;
            if ry + AGENDA_ROW_H <= list_y || ry >= CAL_H - 6. {
                return None;
            }
            Some((AGENDA_X, ry, AGENDA_W, AGENDA_ROW_H - 2.))
        };
        let prev_row = self.cal_anim.row_hover.last;
        if self.expanded || self.progress >= 0.01 {
            let hovered_idx = if on_cal && (5200..5400).contains(&self.hover) {
                Some((self.hover - 5200) % 100)
            } else {
                None
            };
            let row_target =
                hovered_idx.and_then(|idx| row_rect(idx).map(|(x, y, w, h)| (idx, x, y, w, h)));
            let row_anchor = row_rect(self.cal_anim.row_hover.last);
            m |= self
                .cal_anim
                .row_hover
                .advance(row_target, row_anchor, rm, dt);
        }
        if self.cal_anim.row_hover.last != prev_row
            && !(on_cal && (5300..5400).contains(&self.hover))
        {
            self.cal_anim.del_hover_t = 0.;
            self.cal_anim.del_hover_v = 0.;
        }
        m |= spring_to(
            &mut self.cal_anim.del_hover_t,
            &mut self.cal_anim.del_hover_v,
            if on_cal && (5300..5400).contains(&self.hover) {
                1.
            } else {
                0.
            },
            26.,
            0.86,
            rm,
            dt,
        );
        m |= spring_to(
            &mut self.cal_anim.input_hover,
            &mut self.cal_anim.input_hover_v,
            if on_cal && !self.cal_editing && self.hover == 5000 {
                1.
            } else {
                0.
            },
            26.,
            0.86,
            rm,
            dt,
        );
        let comp_codes = [5004, 5005, 5006, 5007, 5008];
        for (i, &code) in comp_codes.iter().enumerate() {
            m |= spring_to(
                &mut self.cal_anim.btn_hover[i],
                &mut self.cal_anim.btn_hover_v[i],
                if on_cal && self.cal_editing && self.hover == code {
                    1.
                } else {
                    0.
                },
                26.,
                0.86,
                rm,
                dt,
            );
        }
        m
    }
    pub(crate) fn advance_todo_anim(&mut self, dt: f64) -> bool {
        let rm = self.reduced_motion;
        let on_todo = self.expanded && self.active_tab == TAB_TODO;
        let n = self.todos.len();
        self.todo_scroll = self.todo_scroll.min(n.saturating_sub(TODO_ROWS));
        let mut m = false;
        m |= spring_to(
            &mut self.todo_anim.scroll_pos,
            &mut self.todo_anim.scroll_vel,
            self.todo_scroll as f64,
            22.,
            0.86,
            rm,
            dt,
        );
        m |= spring_to(
            &mut self.todo_anim.focus_t,
            &mut self.todo_anim.focus_v,
            if self.todo_editing { 1. } else { 0. },
            22.,
            0.86,
            rm,
            dt,
        );
        m |= spring_to(
            &mut self.todo_anim.input_hover,
            &mut self.todo_anim.input_hover_v,
            if on_todo && !self.todo_editing && self.hover == 1000 {
                1.
            } else {
                0.
            },
            26.,
            0.86,
            rm,
            dt,
        );
        if self.todo_anim.checks.len() != n {
            self.todo_anim.checks = self
                .todos
                .iter()
                .map(|t| (if t.done { 1. } else { 0. }, 0.))
                .collect();
        } else {
            for (i, todo) in self.todos.iter().enumerate() {
                let target = if todo.done { 1. } else { 0. };
                let (ref mut pos, ref mut vel) = self.todo_anim.checks[i];
                m |= spring_to(pos, vel, target, 24., 0.82, rm, dt);
            }
        }
        let sp = self.todo_anim.scroll_pos;
        let row_rect = |idx: i32| -> Option<(f64, f64, f64, f64)> {
            if idx < 0 || idx as usize >= n {
                return None;
            }
            let y = ROW_Y0 + (idx as f64 - sp) * ROW_H;
            if y + ROW_H <= ROW_Y0 || y >= ROW_Y0 + TODO_ROWS as f64 * ROW_H {
                return None;
            }
            Some((18., y, TODO_W - 36., ROW_H))
        };
        let prev_row = self.todo_anim.row_hover.last;
        if !self.expanded && self.progress < 0.01 {
            m |= self.todo_anim.row_hover.reset();
        } else {
            let hovered = if on_todo && (2000..4000).contains(&self.hover) {
                Some((self.hover - 2000) % 1000)
            } else {
                None
            };
            let target =
                hovered.and_then(|idx| row_rect(idx).map(|(x, y, w, h)| (idx, x, y, w, h)));
            let anchor = row_rect(self.todo_anim.row_hover.last);
            m |= self.todo_anim.row_hover.advance(target, anchor, rm, dt);
        }
        if self.todo_anim.row_hover.last != prev_row
            && !(on_todo && (3000..4000).contains(&self.hover))
        {
            self.todo_anim.del_hover_t = 0.;
            self.todo_anim.del_hover_v = 0.;
        }
        m |= spring_to(
            &mut self.todo_anim.del_hover_t,
            &mut self.todo_anim.del_hover_v,
            if on_todo && (3000..4000).contains(&self.hover) {
                1.
            } else {
                0.
            },
            26.,
            0.86,
            rm,
            dt,
        );
        m
    }
    pub(crate) fn advance_shelf_anim(&mut self, dt: f64) -> bool {
        let rm = self.reduced_motion;
        let on_shelf = self.expanded && self.active_tab == TAB_SHELF;
        let count = self.current_items().len();
        let total_w = count as f64 * CARD_W + (count.saturating_sub(1)) as f64 * CARD_GAP;
        let max_scroll = (total_w - (EXP_W - 48.)).max(0.);
        self.shelf_scroll = self.shelf_scroll.clamp(0., max_scroll);
        let mut m = false;
        if count <= 4 {
            if self.shelf_anim.scroll_pos != 0. || self.shelf_anim.scroll_vel != 0. {
                self.shelf_anim.scroll_pos = 0.;
                self.shelf_anim.scroll_vel = 0.;
                m = true;
            }
        } else {
            m |= spring_to(
                &mut self.shelf_anim.scroll_pos,
                &mut self.shelf_anim.scroll_vel,
                self.shelf_scroll,
                22.,
                0.86,
                rm,
                dt,
            );
        }
        if self.active_folder != self.shelf_anim.folder_key {
            self.shelf_anim.folder_key = self.active_folder;
            self.shelf_anim.folder_t = if rm { 1. } else { 0. };
            self.shelf_anim.folder_v = 0.;
            self.shelf_anim.card_hover.reset();
            m = true;
        }
        m |= spring_to(
            &mut self.shelf_anim.folder_t,
            &mut self.shelf_anim.folder_v,
            1.,
            22.,
            0.86,
            rm,
            dt,
        );
        m |= spring_to(
            &mut self.shelf_anim.breadcrumb_hover,
            &mut self.shelf_anim.breadcrumb_hover_v,
            if on_shelf
                && self.active_folder.is_some()
                && (self.breadcrumb_hover || self.pressed == 120)
            {
                1.
            } else {
                0.
            },
            26.,
            0.86,
            rm,
            dt,
        );
        m |= spring_to(
            &mut self.shelf_anim.drop_hover,
            &mut self.shelf_anim.drop_hover_v,
            if on_shelf && count == 0 && self.add_button_hover {
                1.
            } else {
                0.
            },
            24.,
            0.86,
            rm,
            dt,
        );
        let start_x = if count <= 4 {
            (EXP_W - total_w) / 2.
        } else {
            24. - self.shelf_anim.scroll_pos
        };
        let card_rect = |idx: i32| -> Option<(f64, f64, f64, f64)> {
            if idx < 0 || idx as usize >= count {
                return None;
            }
            let x = start_x + idx as f64 * (CARD_W + CARD_GAP);
            if x + CARD_W <= 0. || x >= EXP_W {
                return None;
            }
            Some((x, CARD_Y, CARD_W, CARD_H))
        };
        let prev_card = self.shelf_anim.card_hover.last;
        if (!self.expanded && self.progress < 0.01) || self.is_dragging || count == 0 {
            m |= self.shelf_anim.card_hover.reset();
        } else {
            let hovered = if on_shelf && self.shelf_remove_hover >= 0 {
                Some(self.shelf_remove_hover)
            } else if on_shelf && self.shelf_hover >= 0 {
                Some(self.shelf_hover)
            } else {
                None
            };
            let target =
                hovered.and_then(|idx| card_rect(idx).map(|(x, y, w, h)| (idx, x, y, w, h)));
            let anchor = card_rect(self.shelf_anim.card_hover.last);
            m |= self.shelf_anim.card_hover.advance(target, anchor, rm, dt);
        }
        if self.shelf_anim.card_hover.last != prev_card
            && !(on_shelf && !self.is_dragging && self.shelf_remove_hover >= 0)
        {
            self.shelf_anim.rem_hover_t = 0.;
            self.shelf_anim.rem_hover_v = 0.;
        }
        m |= spring_to(
            &mut self.shelf_anim.rem_hover_t,
            &mut self.shelf_anim.rem_hover_v,
            if on_shelf && !self.is_dragging && self.shelf_remove_hover >= 0 {
                1.
            } else {
                0.
            },
            26.,
            0.86,
            rm,
            dt,
        );
        m
    }
    pub(crate) fn advance_quick_anim(&mut self, dt: f64) -> bool {
        let rm = self.reduced_motion;
        let on_quick = self.expanded && self.active_tab == TAB_QUICK;
        let mut m = false;
        m |= spring_to(
            &mut self.quick_anim.focus_t,
            &mut self.quick_anim.focus_v,
            if self.quick_editing { 1. } else { 0. },
            22.,
            0.86,
            rm,
            dt,
        );
        m |= spring_to(
            &mut self.quick_anim.search_hover,
            &mut self.quick_anim.search_hover_v,
            if on_quick && !self.quick_editing && self.hover == 6000 {
                1.
            } else {
                0.
            },
            26.,
            0.86,
            rm,
            dt,
        );
        m |= spring_to(
            &mut self.quick_anim.clr_hover,
            &mut self.quick_anim.clr_hover_v,
            if on_quick && !self.quick_input.is_empty() && self.hover == 6001 {
                1.
            } else {
                0.
            },
            26.,
            0.86,
            rm,
            dt,
        );
        m |= spring_to(
            &mut self.quick_anim.run_hover,
            &mut self.quick_anim.run_hover_v,
            if on_quick && self.hover == 6099 {
                1.
            } else {
                0.
            },
            26.,
            0.86,
            rm,
            dt,
        );
        m |= spring_to(
            &mut self.quick_anim.add_hover,
            &mut self.quick_anim.add_hover_v,
            if on_quick && self.hover == 6002 {
                1.
            } else {
                0.
            },
            26.,
            0.86,
            rm,
            dt,
        );
        m |= spring_to(
            &mut self.quick_anim.form_field_t,
            &mut self.quick_anim.form_field_v,
            if self.quick_add_field == 1 { 1. } else { 0. },
            24.,
            0.84,
            rm,
            dt,
        );
        for (i, &code) in [6010, 6011].iter().enumerate() {
            m |= spring_to(
                &mut self.quick_anim.form_field_hover[i],
                &mut self.quick_anim.form_field_hover_v[i],
                if on_quick
                    && self.quick_add_mode
                    && self.quick_add_field != i
                    && self.hover == code
                {
                    1.
                } else {
                    0.
                },
                26.,
                0.86,
                rm,
                dt,
            );
        }
        for (i, &code) in [6014, 6013, 6012].iter().enumerate() {
            m |= spring_to(
                &mut self.quick_anim.form_btn_hover[i],
                &mut self.quick_anim.form_btn_hover_v[i],
                if on_quick && self.quick_add_mode && self.hover == code {
                    1.
                } else {
                    0.
                },
                26.,
                0.86,
                rm,
                dt,
            );
        }
        let drag_busy = self.quick_drag.is_some_and(|d| d.active) || self.quick_settling.is_some();
        let prev_card = self.quick_anim.card_hover.last;
        if (!self.expanded && self.progress < 0.01) || self.quick_add_mode || drag_busy {
            m |= self.quick_anim.card_hover.reset();
        } else {
            let filtered_len =
                tasks::filter_quick_items_count(&self.quick_items, &self.quick_input);
            let scroll_offset_y = self.quick_scroll_pos * QUICK_ROW_STEP;
            let unfiltered = self.quick_input.trim().is_empty();
            let card_rect = |idx: i32| -> Option<(f64, f64, f64, f64)> {
                if idx < 0 || idx as usize >= filtered_len {
                    return None;
                }
                let i = idx as usize;
                let (cx, gy) = if unfiltered && i < self.quick_motion.len() {
                    (self.quick_motion[i].x, self.quick_motion[i].y)
                } else {
                    quick_card_pos(i)
                };
                let cy = gy - scroll_offset_y;
                if cy + QUICK_CARD_H <= QUICK_Y0 - 8. || cy >= QUICK_H {
                    return None;
                }
                Some((cx, cy, QUICK_CARD_W, QUICK_CARD_H))
            };
            let hovered = if on_quick && (8000..9000).contains(&self.hover) {
                Some(self.hover - 8000)
            } else if on_quick && (7000..8000).contains(&self.hover) {
                Some(self.hover - 7000)
            } else {
                None
            };
            let target =
                hovered.and_then(|idx| card_rect(idx).map(|(x, y, w, h)| (idx, x, y, w, h)));
            let anchor = card_rect(self.quick_anim.card_hover.last);
            m |= self.quick_anim.card_hover.advance(target, anchor, rm, dt);
        }
        if self.quick_anim.card_hover.last != prev_card
            && !(on_quick && !drag_busy && (7000..8000).contains(&self.hover))
        {
            self.quick_anim.del_hover_t = 0.;
            self.quick_anim.del_hover_v = 0.;
        }
        m |= spring_to(
            &mut self.quick_anim.del_hover_t,
            &mut self.quick_anim.del_hover_v,
            if on_quick && !drag_busy && (7000..8000).contains(&self.hover) {
                1.
            } else {
                0.
            },
            26.,
            0.86,
            rm,
            dt,
        );
        m
    }
    pub(crate) fn advance_notif_anim(&mut self, dt: f64) -> bool {
        let rm = self.reduced_motion;
        let on_notif = self.expanded && self.active_tab == TAB_NOTIF;
        let n = self.notif_history.len();
        if self.notif_anim.card_reveal.len() != n {
            self.notif_anim.card_reveal.resize(n, (0., 0.));
        }
        let mut m = false;
        let card_rect = |idx: i32| -> Option<(f64, f64, f64, f64)> {
            if idx < 0 || idx as usize >= n {
                return None;
            }
            let shift_y = if idx as usize >= self.notif_shift_idx {
                self.notif_shift_y
            } else {
                0.
            };
            let y = NOTIF_Y0
                + (idx as f64 - self.notif_scroll_pos) * (NOTIF_CARD_H + NOTIF_CARD_GAP)
                + shift_y;
            if y + NOTIF_CARD_H <= NOTIF_Y0 - 10. || y >= NOTIF_H {
                return None;
            }
            Some((20., y, NOTIF_W - 40., NOTIF_CARD_H))
        };
        if !self.expanded && self.progress < 0.01 {
            m |= self.notif_anim.reset_interaction();
        } else {
            let hovered = if on_notif && (6000..7000).contains(&self.hover) {
                Some(self.hover - 6000)
            } else if on_notif && (7000..8000).contains(&self.hover) {
                Some(self.hover - 7000)
            } else {
                None
            };
            let target =
                hovered.and_then(|idx| card_rect(idx).map(|(x, y, w, h)| (idx, x, y, w, h)));
            let anchor = card_rect(self.notif_anim.card_hover.last);
            m |= self.notif_anim.card_hover.advance(target, anchor, rm, dt);
            for (idx, (pos, vel)) in self.notif_anim.card_reveal.iter_mut().enumerate() {
                let reveal_target = if hovered == Some(idx as i32)
                    || (on_notif && self.pressed == 7000 + idx as i32)
                {
                    1.
                } else {
                    0.
                };
                if *pos != reveal_target || *vel != 0. {
                    m |= spring_to(pos, vel, reveal_target, 24., 0.90, rm, dt);
                }
            }
        }
        let pressing_card =
            on_notif && (6000..7000).contains(&self.pressed) && self.hover == self.pressed;
        if pressing_card {
            self.notif_anim.press_idx = self.pressed - 6000;
        }
        m |= spring_to(
            &mut self.notif_anim.press_t,
            &mut self.notif_anim.press_v,
            if pressing_card { 1. } else { 0. },
            28.,
            0.86,
            rm,
            dt,
        );
        if !pressing_card && self.notif_anim.press_t <= 0.001 && self.notif_anim.press_v == 0. {
            self.notif_anim.press_idx = -1;
        }
        let active_del = if on_notif && (7000..8000).contains(&self.hover) {
            Some(self.hover - 7000)
        } else if on_notif && (7000..8000).contains(&self.pressed) {
            Some(self.pressed - 7000)
        } else {
            None
        };
        if let Some(idx) = active_del {
            if self.notif_anim.del_idx != idx {
                self.notif_anim.del_idx = idx;
            }
        }
        m |= spring_to(
            &mut self.notif_anim.del_hover_t,
            &mut self.notif_anim.del_hover_v,
            if active_del.is_some() { 1. } else { 0. },
            26.,
            0.86,
            rm,
            dt,
        );
        if active_del.is_none()
            && self.notif_anim.del_hover_t <= 0.001
            && self.notif_anim.del_hover_v == 0.
        {
            self.notif_anim.del_idx = -1;
        }
        m
    }
    pub(crate) fn reset_quick_drag_scroll(&mut self) {
        self.quick_drag_scroll_dir = 0;
        self.quick_drag_scroll_t = 0.;
    }
    pub(crate) fn advance_quick_drag_scroll(&mut self, dt: f64) -> bool {
        if self.active_tab != TAB_QUICK
            || !self.expanded
            || self.quick_add_mode
            || !self.quick_input.trim().is_empty()
        {
            self.reset_quick_drag_scroll();
            return false;
        }
        let Some(drag) = self.quick_drag.filter(|d| d.active) else {
            self.reset_quick_drag_scroll();
            return false;
        };
        let max_scroll = quick_max_scroll(self.quick_items.len());
        if max_scroll == 0 {
            self.reset_quick_drag_scroll();
            return false;
        }
        let (px, py) = self.quick_pointer;
        let (_, by) = quick_card_pos(drag.idx);
        let raw_card_top = (by - drag.start_scroll_y) + (py - drag.sy);
        let raw_card_bot = raw_card_top + QUICK_CARD_H;
        let Some((dir, interval)) = quick_drag_scroll_zone(px, py, raw_card_top, raw_card_bot)
        else {
            self.reset_quick_drag_scroll();
            return false;
        };
        let can_step =
            (dir < 0 && self.quick_scroll > 0) || (dir > 0 && self.quick_scroll < max_scroll);
        if !can_step {
            self.reset_quick_drag_scroll();
            return false;
        }
        if self.quick_drag_scroll_dir != dir {
            self.quick_drag_scroll_dir = dir;
            self.quick_drag_scroll_t = QUICK_DRAG_SCROLL_DELAY;
            return false;
        }
        self.quick_drag_scroll_t = (self.quick_drag_scroll_t - dt).min(interval);
        if self.quick_drag_scroll_t <= 0. {
            self.quick_scroll = if dir > 0 {
                (self.quick_scroll + 1).min(max_scroll)
            } else {
                self.quick_scroll.saturating_sub(1)
            };
            self.quick_drag_hover =
                quick_drag_drop_target(px, py, self.quick_scroll * 2, self.quick_items.len());
            let still_can =
                (dir < 0 && self.quick_scroll > 0) || (dir > 0 && self.quick_scroll < max_scroll);
            if still_can {
                self.quick_drag_scroll_t = interval;
            } else {
                self.reset_quick_drag_scroll();
            }
            return true;
        }
        false
    }
    pub(crate) fn clamp_quick_scroll(&mut self, snap: bool) {
        let filtered_len = tasks::filter_quick_items_count(&self.quick_items, &self.quick_input);
        self.quick_scroll = self.quick_scroll.min(quick_max_scroll(filtered_len));
        if snap {
            self.quick_scroll_pos = self.quick_scroll as f64;
            self.quick_scroll_vel = 0.;
        }
    }
    pub(crate) fn sync_quick_motion(&mut self, snap: bool) {
        let len = self.quick_items.len();
        if snap || self.quick_motion.len() != len {
            self.quick_motion = (0..len)
                .map(|i| {
                    let (x, y) = quick_card_pos(i);
                    QuickCardMotion {
                        x,
                        y,
                        vx: 0.,
                        vy: 0.,
                    }
                })
                .collect();
        }
    }
    pub(crate) fn advance_quick_motion(&mut self, dt: f64) -> bool {
        if self.active_tab != TAB_QUICK || !self.expanded || !self.quick_input.trim().is_empty() {
            if self.quick_drag.take().is_some() {
                unsafe {
                    ReleaseCapture();
                }
            }
            self.quick_drag_hover = None;
            self.quick_settling = None;
            self.quick_drag_lift = 0.;
            self.quick_drag_lift_v = 0.;
            self.reset_quick_drag_scroll();
            self.sync_quick_motion(true);
            return false;
        }
        self.sync_quick_motion(false);
        let active_drag = self.quick_drag.filter(|d| d.active);
        let lift_target = if active_drag.is_some() { 1. } else { 0. };
        let lift_moving = if self.reduced_motion {
            let m = self.quick_drag_lift != lift_target || self.quick_drag_lift_v != 0.;
            self.quick_drag_lift = lift_target;
            self.quick_drag_lift_v = 0.;
            m
        } else {
            spring(
                &mut self.quick_drag_lift,
                &mut self.quick_drag_lift_v,
                lift_target,
                24.,
                0.85,
                dt,
            )
        };
        let mut cards_moving = false;
        for i in 0..self.quick_motion.len() {
            let (tx, ty, omega, zeta) = if let Some(drag) = active_drag {
                if i == drag.idx {
                    let (bx, by) = quick_card_pos(drag.idx);
                    let screen_y = ((by - drag.start_scroll_y) + (self.quick_pointer.1 - drag.sy))
                        .clamp(QUICK_Y0 - 8., QUICK_H - QUICK_CARD_H - 2.);
                    (
                        bx + (self.quick_pointer.0 - drag.sx),
                        screen_y + self.quick_scroll_pos * QUICK_ROW_STEP,
                        30.,
                        0.90,
                    )
                } else {
                    let slot = quick_preview_slot(i, drag.idx, self.quick_drag_hover);
                    let (bx, by) = quick_card_pos(slot);
                    (bx, by, 24., 0.85)
                }
            } else {
                let (bx, by) = quick_card_pos(i);
                (bx, by, 24., 0.85)
            };
            let m = &mut self.quick_motion[i];
            if self.reduced_motion {
                cards_moving |= m.x != tx || m.y != ty || m.vx != 0. || m.vy != 0.;
                m.x = tx;
                m.y = ty;
                m.vx = 0.;
                m.vy = 0.;
            } else {
                let mx = spring(&mut m.x, &mut m.vx, tx, omega, zeta, dt);
                let my = spring(&mut m.y, &mut m.vy, ty, omega, zeta, dt);
                cards_moving |= mx || my;
            }
        }
        if active_drag.is_none() && !cards_moving {
            self.quick_settling = None;
        }
        lift_moving || cards_moving
    }
    /// Pulls new notifications, starts the next one when the notch is free, and retires finished ones.
    pub(crate) unsafe fn update_notices(&mut self, hwnd: Hwnd, now: std::time::Instant) {
        let hist_event = self.notify_history_rx.as_ref().map(|rx| rx.try_recv());
        match hist_event {
            Some(Ok(history)) => {
                self.notify_history_rx = None;
                if self.settings.notifications && !history.is_empty() {
                    self.notif_history.extend(history);
                    if self.notif_history.len() > 50 {
                        self.notif_history.truncate(50);
                    }
                    if self.fullscreen_mode != FullscreenMode::Exclusive
                        && self.expanded
                        && self.active_tab == TAB_NOTIF
                    {
                        InvalidateRect(hwnd, std::ptr::null(), 0);
                    }
                }
            }
            Some(Err(std::sync::mpsc::TryRecvError::Disconnected)) => {
                self.notify_history_rx = None;
            }
            _ => {}
        }
        if let Some(rx) = &self.notify_rx {
            let mut received = false;
            for notice in rx.try_iter() {
                if !self.settings.notifications {
                    continue;
                }
                received = true;
                self.notif_history.insert(0, notice.clone());
                if self.notif_history.len() > 50 {
                    self.notif_history.pop();
                }
                self.notif_anim.card_reveal.insert(0, (0., 0.));
                if self.notif_anim.card_reveal.len() > 50 {
                    self.notif_anim.card_reveal.pop();
                }
                if should_mark_notif_unread(self.expanded, self.active_tab) {
                    self.notif_unread = true;
                    self.notif_bell_bounce = 1.0;
                } else {
                    self.notif_shift_y = -(NOTIF_CARD_H + NOTIF_CARD_GAP);
                    self.notif_shift_v = 0.0;
                    self.notif_shift_idx = 1;
                }
                if self.fullscreen_mode != FullscreenMode::Exclusive {
                    self.notices.push_back(notice);
                    if self.notices.len() > 4 {
                        self.notices.pop_front();
                    }
                }
            }
            if received && self.fullscreen_mode != FullscreenMode::Exclusive {
                InvalidateRect(hwnd, std::ptr::null(), 0);
            }
        }
        if self.fullscreen_mode == FullscreenMode::Exclusive {
            return;
        }
        if let Some(until) = self.notice_until {
            if self.expanded || (now >= until && !self.notice_hover) {
                self.notice_until = None;
                InvalidateRect(hwnd, std::ptr::null(), 0);
            }
        }
        if self.notice.is_some()
            && self.notice_until.is_none()
            && self.notice_t.abs() < 0.02
            && self.notice_v.abs() < 0.1
        {
            self.notice = None;
            self.notice_t = 0.;
            self.notice_v = 0.;
            if let Some(r) = self.renderer.as_mut() {
                r.set_icon(None);
            }
            self.layout(hwnd);
        }
        if self.notice.is_none() && !self.expanded && self.progress < 0.01 {
            if let Some(notice) = self.notices.pop_front() {
                if let Some(r) = self.renderer.as_mut() {
                    r.set_icon(notice.icon.as_deref());
                }
                // Shorter when more are waiting, so a burst does not queue up for long.
                let secs = if self.notices.is_empty() { 5. } else { 3. };
                self.notice = Some(notice);
                self.notice_until = Some(now + std::time::Duration::from_secs_f64(secs));
                InvalidateRect(hwnd, std::ptr::null(), 0);
            }
        }
    }
}
