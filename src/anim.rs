//! Spring integration and per-page animation state structs.

/// Damped spring (zeta < 1 gives Apple's slight settle) integrated in small fixed substeps.
pub(crate) fn spring(
    pos: &mut f64,
    vel: &mut f64,
    target: f64,
    omega: f64,
    zeta: f64,
    dt: f64,
) -> bool {
    if *pos == target && *vel == 0. {
        return false;
    }
    let dt = dt.min(0.1);
    let steps = ((dt / 0.002).ceil() as usize).max(1);
    let h = dt / steps as f64;
    for _ in 0..steps {
        *vel += (-omega * omega * (*pos - target) - 2. * zeta * omega * *vel) * h;
        *pos += *vel * h;
    }
    if (*pos - target).abs() < 0.0005 && vel.abs() < 0.005 {
        *pos = target;
        *vel = 0.;
    }
    true
}
pub(crate) fn spring_to(
    pos: &mut f64,
    vel: &mut f64,
    target: f64,
    omega: f64,
    zeta: f64,
    reduced_motion: bool,
    dt: f64,
) -> bool {
    if reduced_motion {
        let moving = *pos != target || *vel != 0.;
        *pos = target;
        *vel = 0.;
        moving
    } else {
        spring(pos, vel, target, omega, zeta, dt)
    }
}
/// Reusable gliding/fading hover highlight shared across notch lists, grids, and Settings.
#[derive(Clone, Copy, Debug)]
pub(crate) struct HoverBox {
    pub last: i32,
    pub x: f64,
    pub vx: f64,
    pub y: f64,
    pub vy: f64,
    pub w: f64,
    pub vw: f64,
    pub h: f64,
    pub vh: f64,
    pub a: f64,
    pub va: f64,
}
impl Default for HoverBox {
    fn default() -> Self {
        Self {
            last: -1,
            x: 0.,
            vx: 0.,
            y: 0.,
            vy: 0.,
            w: 0.,
            vw: 0.,
            h: 0.,
            vh: 0.,
            a: 0.,
            va: 0.,
        }
    }
}
impl HoverBox {
    pub fn reset(&mut self) -> bool {
        let had = self.a != 0. || self.va != 0. || self.last != -1;
        *self = Self::default();
        had
    }
    pub fn advance(
        &mut self,
        target: Option<(i32, f64, f64, f64, f64)>,
        anchor: Option<(f64, f64, f64, f64)>,
        reduced_motion: bool,
        dt: f64,
    ) -> bool {
        let mut moving = false;
        let alpha_target = if let Some((id, tx, ty, tw, th)) = target {
            let fresh = self.a < 0.02 || self.w <= 0. || self.h <= 0.;
            if reduced_motion || fresh {
                moving |= self.x != tx
                    || self.y != ty
                    || self.w != tw
                    || self.h != th
                    || self.vx != 0.
                    || self.vy != 0.
                    || self.vw != 0.
                    || self.vh != 0.;
                self.x = tx;
                self.vx = 0.;
                self.y = ty;
                self.vy = 0.;
                self.w = tw;
                self.vw = 0.;
                self.h = th;
                self.vh = 0.;
            } else {
                moving |= spring(&mut self.x, &mut self.vx, tx, 28., 0.86, dt);
                moving |= spring(&mut self.y, &mut self.vy, ty, 28., 0.86, dt);
                moving |= spring(&mut self.w, &mut self.vw, tw, 28., 0.86, dt);
                moving |= spring(&mut self.h, &mut self.vh, th, 28., 0.86, dt);
            }
            self.last = id;
            1.
        } else {
            if self.a > 0.001 {
                if let Some((ax, ay, aw, ah)) = anchor {
                    moving |=
                        spring_to(&mut self.x, &mut self.vx, ax, 28., 0.86, reduced_motion, dt);
                    moving |=
                        spring_to(&mut self.y, &mut self.vy, ay, 28., 0.86, reduced_motion, dt);
                    moving |=
                        spring_to(&mut self.w, &mut self.vw, aw, 28., 0.86, reduced_motion, dt);
                    moving |=
                        spring_to(&mut self.h, &mut self.vh, ah, 28., 0.86, reduced_motion, dt);
                }
            }
            0.
        };
        moving |= spring_to(
            &mut self.a,
            &mut self.va,
            alpha_target,
            24.,
            1.,
            reduced_motion,
            dt,
        );
        if target.is_none() && self.a <= 0.001 && self.va == 0. {
            self.last = -1;
            self.vx = 0.;
            self.vy = 0.;
            self.vw = 0.;
            self.vh = 0.;
        }
        moving
    }
}
/// Spring state for Pomodoro controls (segmented picker, phase color, stepper, Reset/Start).
pub(crate) struct PomoAnim {
    pub(crate) seg_pos: f64,
    pub(crate) seg_vel: f64,
    pub(crate) seg_hover: [f64; 3],
    pub(crate) seg_hover_v: [f64; 3],
    pub(crate) color_t: f64,
    pub(crate) color_v: f64,
    pub(crate) step_t: f64,
    pub(crate) step_v: f64,
    pub(crate) step_hover: [f64; 2],
    pub(crate) step_hover_v: [f64; 2],
    pub(crate) step_press: [f64; 2],
    pub(crate) step_press_v: [f64; 2],
    pub(crate) reset_hover: f64,
    pub(crate) reset_hover_v: f64,
    pub(crate) start_hover: f64,
    pub(crate) start_hover_v: f64,
    pub(crate) run_t: f64,
    pub(crate) run_v: f64,
}
impl Default for PomoAnim {
    fn default() -> Self {
        Self {
            seg_pos: 0.,
            seg_vel: 0.,
            seg_hover: [0.; 3],
            seg_hover_v: [0.; 3],
            color_t: 0.,
            color_v: 0.,
            step_t: 1.,
            step_v: 0.,
            step_hover: [0.; 2],
            step_hover_v: [0.; 2],
            step_press: [0.; 2],
            step_press_v: [0.; 2],
            reset_hover: 0.,
            reset_hover_v: 0.,
            start_hover: 0.,
            start_hover_v: 0.,
            run_t: 0.,
            run_v: 0.,
        }
    }
}
/// Spring state for Now Playing bottom controls (transport, Lyrics toggle, speaker, sliders, Follow).
#[derive(Default)]
pub(crate) struct MusicAnim {
    pub(crate) btn_hover: [f64; 5],
    pub(crate) btn_hover_v: [f64; 5],
    pub(crate) btn_press: [f64; 5],
    pub(crate) btn_press_v: [f64; 5],
    pub(crate) lyrics_btn_t: f64,
    pub(crate) lyrics_btn_v: f64,
    pub(crate) vol_vis_t: f64,
    pub(crate) vol_vis_v: f64,
    pub(crate) vol_display_level: f32,
    pub(crate) vol_display_muted: bool,
    pub(crate) vol_th_t: f64,
    pub(crate) vol_th_v: f64,
    pub(crate) seek_th_t: f64,
    pub(crate) seek_th_v: f64,
    pub(crate) follow_hover: f64,
    pub(crate) follow_hover_v: f64,
}
/// Non-overlapping directional crossfade for Calendar month transitions (`dir`: +1 next, -1 prev).
pub(crate) fn cal_month_mix(t: f64, dir: f64) -> (f64, f64, f64, f64) {
    let t = t.clamp(0., 1.);
    let out_o = (1. - t / 0.42).clamp(0., 1.);
    let out_dx = -dir * 22. * t;
    let in_o = ((t - 0.24) / 0.76).clamp(0., 1.);
    let in_dx = dir * 22. * (1. - t);
    (out_o, out_dx, in_o, in_dx)
}
/// Spring state for Calendar month slide transitions, right-pane hovers, and left-pane agenda motion.
pub(crate) struct CalAnim {
    pub(crate) view_key: (i32, u32),
    pub(crate) from_month: (i32, u32),
    pub(crate) month_t: f64,
    pub(crate) month_v: f64,
    pub(crate) month_dir: f64,
    pub(crate) nav_hover: [f64; 3],
    pub(crate) nav_hover_v: [f64; 3],
    pub(crate) day_hover: HoverBox,
    pub(crate) scroll_pos: f64,
    pub(crate) scroll_vel: f64,
    pub(crate) row_hover: HoverBox,
    pub(crate) del_hover_t: f64,
    pub(crate) del_hover_v: f64,
    pub(crate) input_hover: f64,
    pub(crate) input_hover_v: f64,
    pub(crate) btn_hover: [f64; 5],
    pub(crate) btn_hover_v: [f64; 5],
}
impl CalAnim {
    pub(crate) fn new(year: i32, month: u32) -> Self {
        Self {
            view_key: (year, month),
            from_month: (year, month),
            month_t: 1.,
            month_v: 0.,
            month_dir: 1.,
            nav_hover: [0.; 3],
            nav_hover_v: [0.; 3],
            day_hover: HoverBox::default(),
            scroll_pos: 0.,
            scroll_vel: 0.,
            row_hover: HoverBox::default(),
            del_hover_t: 0.,
            del_hover_v: 0.,
            input_hover: 0.,
            input_hover_v: 0.,
            btn_hover: [0.; 5],
            btn_hover_v: [0.; 5],
        }
    }
}
/// Spring state for To-do scrolling, focus ring, gliding row hover, and checkbox toggles.
#[derive(Default)]
pub(crate) struct TodoAnim {
    pub(crate) scroll_pos: f64,
    pub(crate) scroll_vel: f64,
    pub(crate) focus_t: f64,
    pub(crate) focus_v: f64,
    pub(crate) input_hover: f64,
    pub(crate) input_hover_v: f64,
    pub(crate) row_hover: HoverBox,
    pub(crate) del_hover_t: f64,
    pub(crate) del_hover_v: f64,
    pub(crate) checks: Vec<(f64, f64)>,
}
/// Spring state for File Shelf horizontal scrolling, folder transitions, card hover, and drop zone.
pub(crate) struct ShelfAnim {
    pub(crate) scroll_pos: f64,
    pub(crate) scroll_vel: f64,
    pub(crate) folder_key: Option<usize>,
    pub(crate) folder_t: f64,
    pub(crate) folder_v: f64,
    pub(crate) breadcrumb_hover: f64,
    pub(crate) breadcrumb_hover_v: f64,
    pub(crate) card_hover: HoverBox,
    pub(crate) rem_hover_t: f64,
    pub(crate) rem_hover_v: f64,
    pub(crate) drop_hover: f64,
    pub(crate) drop_hover_v: f64,
}
impl Default for ShelfAnim {
    fn default() -> Self {
        Self {
            scroll_pos: 0.,
            scroll_vel: 0.,
            folder_key: None,
            folder_t: 1.,
            folder_v: 0.,
            breadcrumb_hover: 0.,
            breadcrumb_hover_v: 0.,
            card_hover: HoverBox::default(),
            rem_hover_t: 0.,
            rem_hover_v: 0.,
            drop_hover: 0.,
            drop_hover_v: 0.,
        }
    }
}
/// Spring state for Quick Access search/form focus rings, button hovers, and card hover highlight.
#[derive(Default)]
pub(crate) struct QuickAnim {
    pub(crate) focus_t: f64,
    pub(crate) focus_v: f64,
    pub(crate) search_hover: f64,
    pub(crate) search_hover_v: f64,
    pub(crate) clr_hover: f64,
    pub(crate) clr_hover_v: f64,
    pub(crate) run_hover: f64,
    pub(crate) run_hover_v: f64,
    pub(crate) add_hover: f64,
    pub(crate) add_hover_v: f64,
    pub(crate) form_field_t: f64,
    pub(crate) form_field_v: f64,
    pub(crate) form_field_hover: [f64; 2],
    pub(crate) form_field_hover_v: [f64; 2],
    pub(crate) form_btn_hover: [f64; 3],
    pub(crate) form_btn_hover_v: [f64; 3],
    pub(crate) card_hover: HoverBox,
    pub(crate) del_hover_t: f64,
    pub(crate) del_hover_v: f64,
}
/// Spring state for Notification Center card hover/press, per-card close reveal, and close button tint.
pub(crate) struct NotifAnim {
    pub(crate) card_hover: HoverBox,
    pub(crate) card_reveal: Vec<(f64, f64)>,
    pub(crate) press_idx: i32,
    pub(crate) press_t: f64,
    pub(crate) press_v: f64,
    pub(crate) del_idx: i32,
    pub(crate) del_hover_t: f64,
    pub(crate) del_hover_v: f64,
}
impl Default for NotifAnim {
    fn default() -> Self {
        Self {
            card_hover: HoverBox::default(),
            card_reveal: Vec::new(),
            press_idx: -1,
            press_t: 0.,
            press_v: 0.,
            del_idx: -1,
            del_hover_t: 0.,
            del_hover_v: 0.,
        }
    }
}
impl NotifAnim {
    pub(crate) fn card_reveal_t(&self, idx: usize) -> f64 {
        self.card_reveal
            .get(idx)
            .map_or(0., |&(pos, _)| pos.clamp(0., 1.))
    }
    pub(crate) fn reset_interaction(&mut self) -> bool {
        let had_reveal = self.card_reveal.iter().any(|&(p, v)| p != 0. || v != 0.);
        for slot in &mut self.card_reveal {
            *slot = (0., 0.);
        }
        let had = self.card_hover.reset()
            || had_reveal
            || self.press_t != 0.
            || self.press_v != 0.
            || self.press_idx != -1
            || self.del_hover_t != 0.
            || self.del_hover_v != 0.
            || self.del_idx != -1;
        self.press_idx = -1;
        self.press_t = 0.;
        self.press_v = 0.;
        self.del_idx = -1;
        self.del_hover_t = 0.;
        self.del_hover_v = 0.;
        had
    }
}
