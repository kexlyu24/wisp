//! To-do, shared text input, Quick Access, Calendar, and Pomodoro state interactions.

use crate::*;

impl State {
    /// To-do targets: 1000 input field, 2000+i row, 3000+i row delete, -1 none.
    pub(crate) fn todo_hit(&self, x: f64, y: f64) -> i32 {
        if !(24. ..TODO_W - 24.).contains(&x) {
            return -1;
        }
        if (44. ..74.).contains(&y) {
            return 1000;
        }
        if y < ROW_Y0 {
            return -1;
        }
        let k = ((y - ROW_Y0) / ROW_H).floor() as usize;
        let i = self.todo_scroll + k;
        if k >= TODO_ROWS || i >= self.todos.len() {
            return -1;
        }
        if (388. ..412.).contains(&x) {
            3000 + i as i32
        } else {
            2000 + i as i32
        }
    }
    pub(crate) fn save_todos(&self) {
        if !self.smoke {
            tasks::save_todos(&self.todos);
        }
    }
    pub(crate) fn clamp_todo_scroll(&mut self) {
        self.todo_scroll = self
            .todo_scroll
            .min(self.todos.len().saturating_sub(TODO_ROWS));
    }
    pub(crate) fn push_input(&mut self, ch: char) {
        self.todo_editor
            .replace(&mut self.todo_input, ch.encode_utf8(&mut [0; 4]));
    }
    pub(crate) fn commit_todo(&mut self) {
        let text = self.todo_input.trim().to_string();
        if text.is_empty() {
            return;
        }
        self.todos.push(tasks::Todo { text, done: false });
        self.todo_input.clear();
        self.todo_editor = Default::default();
        self.todo_scroll = self.todos.len().saturating_sub(TODO_ROWS);
        self.save_todos();
    }
    pub(crate) fn active_input(&self) -> Option<usize> {
        match self.active_tab {
            TAB_TODO if self.todo_editing => Some(0),
            TAB_CAL if self.cal_editing => Some(1),
            TAB_QUICK if self.quick_editing => Some(2),
            TAB_QUICK if self.quick_add_mode => Some(3 + self.quick_add_field),
            _ => None,
        }
    }
    pub(crate) fn input_mut(&mut self, id: usize) -> (&mut String, &mut todo_input::Editor) {
        match id {
            0 => (&mut self.todo_input, &mut self.todo_editor),
            1 => (&mut self.cal_input, &mut self.input_editors[0]),
            2 => (&mut self.quick_input, &mut self.input_editors[1]),
            3 => (&mut self.quick_name_input, &mut self.input_editors[2]),
            4 => (&mut self.quick_cmd_input, &mut self.input_editors[3]),
            _ => unreachable!(),
        }
    }
    pub(crate) fn input_geometry(id: usize) -> (usize, f64, f64) {
        match id {
            0 => (1, 52., TODO_W - 88.),
            1 => (1, AGENDA_X + 28., AGENDA_W - 36.),
            2 => (1, 54., QUICK_W - 174.),
            _ => (2, 46., QUICK_W - 92.),
        }
    }
    pub(crate) unsafe fn input_pointer(&mut self, id: usize, x: f64, extend: bool) {
        let (font, left, width) = Self::input_geometry(id);
        let (text, editor) = self.input_mut(id);
        let (text, caret) = (text.clone(), editor.caret);
        let caret_x = text_width(self.dc, self, font, &text[..caret]);
        let total = text_width(self.dc, self, font, &text);
        let scroll = self.input_mut(id).1.viewport(caret_x, total, width - 3.);
        let pos = todo_input::Editor::hit(&text, x - left + scroll, |prefix| {
            text_width(self.dc, self, font, prefix)
        });
        let (text, editor) = self.input_mut(id);
        editor.move_to(text, pos, extend);
    }
    pub(crate) fn end_input_drag(&mut self) {
        self.todo_editor.end_interaction();
        for editor in &mut self.input_editors {
            editor.end_interaction();
        }
    }
    pub(crate) fn dragging_input(&self) -> Option<usize> {
        if self.todo_editor.dragging {
            Some(0)
        } else {
            self.input_editors
                .iter()
                .position(|e| e.dragging)
                .map(|i| i + 1)
        }
    }
    pub(crate) unsafe fn todo_click(&mut self, hwnd: Hwnd, hit: i32) {
        self.todo_editor.end_interaction();
        match hit {
            1000 => {
                self.todo_editing = true;
                SetForegroundWindow(hwnd);
                SetFocus(hwnd);
            }
            2000..=2999 => {
                let i = (hit - 2000) as usize;
                if let Some(t) = self.todos.get_mut(i) {
                    t.done = !t.done;
                }
                self.todo_editing = false;
                self.save_todos();
            }
            3000..=3999 => {
                let i = (hit - 3000) as usize;
                if i < self.todos.len() {
                    self.todos.remove(i);
                    if i < self.todo_anim.checks.len() {
                        self.todo_anim.checks.remove(i);
                    }
                }
                self.clamp_todo_scroll();
                self.hover = -1;
                self.todo_anim.row_hover.reset();
                self.todo_anim.del_hover_t = 0.;
                self.todo_anim.del_hover_v = 0.;
                self.todo_editing = false;
                self.save_todos();
            }
            _ => {
                self.todo_editing = false;
            }
        }
    }
    /// Quick Access targets: 6000 search field, 6001 clear search, 6002 add button,
    /// 6010 name field, 6011 command field, 6012 save, 6013 cancel, 6014 browse,
    /// 6099 run typed command, 7000+i delete shortcut, 8000+i launch shortcut.
    pub(crate) fn quick_hit(&self, x: f64, y: f64) -> i32 {
        if !(40. ..QUICK_H).contains(&y) {
            return -1;
        }
        let sw = QUICK_W - 48. - 72.;
        if (44. ..76.).contains(&y) {
            let bx = QUICK_W - 24. - 64.;
            if (bx..bx + 64.).contains(&x) {
                return 6002;
            }
            if !self.quick_input.is_empty() && (24. + sw - 24. ..24. + sw - 4.).contains(&x) {
                return 6001;
            }
            if (24. ..24. + sw).contains(&x) {
                return 6000;
            }
        }
        if self.quick_add_mode {
            if (120. ..150.).contains(&y) && (36. ..QUICK_W - 36.).contains(&x) {
                return 6010;
            }
            if (156. ..186.).contains(&y) && (36. ..QUICK_W - 36.).contains(&x) {
                return 6011;
            }
            if (196. ..226.).contains(&y) {
                if (QUICK_BROWSE_X..QUICK_BROWSE_X + QUICK_BROWSE_W).contains(&x) {
                    return 6014;
                }
                if (QUICK_W - 176. ..QUICK_W - 112.).contains(&x) {
                    return 6013;
                }
                if (QUICK_W - 104. ..QUICK_W - 36.).contains(&x) {
                    return 6012;
                }
            }
            return -1;
        }
        let filtered = tasks::filter_quick_items(&self.quick_items, &self.quick_input);
        if filtered.is_empty() {
            if !self.quick_input.trim().is_empty()
                && (140. ..178.).contains(&y)
                && (44. ..QUICK_W - 44.).contains(&x)
            {
                return 6099;
            }
            return -1;
        }
        let start_idx = self.quick_scroll.min(quick_max_scroll(filtered.len())) * 2;
        for k in 0..6 {
            let item_idx = start_idx + k;
            if item_idx >= filtered.len() {
                break;
            }
            let (cx, cy) = quick_card_pos(k);
            if (cx..cx + QUICK_CARD_W).contains(&x) && (cy..cy + QUICK_CARD_H).contains(&y) {
                if (cx + QUICK_CARD_W - 28. ..cx + QUICK_CARD_W - 6.).contains(&x)
                    && (cy + 8. ..cy + 34.).contains(&y)
                {
                    return 7000 + item_idx as i32;
                }
                return 8000 + item_idx as i32;
            }
        }
        -1
    }
    pub(crate) fn clear_quick_add_inputs(&mut self) {
        self.quick_name_input.clear();
        self.input_editors[2] = todo_input::Editor::with_limit(80);
        self.quick_cmd_input.clear();
        self.input_editors[3] = todo_input::Editor::with_limit(QUICK_CMD_LIMIT);
        self.quick_add_field = 0;
    }
    pub(crate) fn apply_quick_browse_path(&mut self, path: &str) {
        let trimmed = path.trim();
        if !trimmed
            .chars()
            .any(|c| !c.is_control() && c != '\u{2028}' && c != '\u{2029}')
        {
            return;
        }
        self.quick_cmd_input.clear();
        self.input_editors[3] = todo_input::Editor::with_limit(QUICK_CMD_LIMIT);
        self.input_editors[3].replace(&mut self.quick_cmd_input, trimmed);
        if self.quick_name_input.trim().is_empty() {
            if let Some(stem) = std::path::Path::new(trimmed)
                .file_stem()
                .and_then(|s| s.to_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                self.quick_name_input.clear();
                self.input_editors[2] = todo_input::Editor::with_limit(80);
                self.input_editors[2].replace(&mut self.quick_name_input, stem);
            }
        }
    }
    pub(crate) fn commit_quick_item(&mut self) {
        let cmd = self.quick_cmd_input.trim().to_string();
        let name = self.quick_name_input.trim().to_string();
        if cmd.is_empty() && name.is_empty() {
            self.quick_add_mode = false;
            return;
        }
        let final_name = if name.is_empty() { cmd.clone() } else { name };
        let final_cmd = if cmd.is_empty() {
            final_name.clone()
        } else {
            cmd
        };
        self.quick_items.push(tasks::QuickItem {
            name: final_name,
            command: final_cmd,
        });
        if !self.smoke {
            tasks::save_quick_items(&self.quick_items);
        }
        self.input_editors[2..]
            .iter_mut()
            .for_each(todo_input::Editor::end_interaction);
        self.quick_add_mode = false;
    }
    pub(crate) unsafe fn quick_click(&mut self, hwnd: Hwnd, hit: i32) {
        self.end_input_drag();
        match hit {
            6000 => {
                self.quick_editing = true;
                self.quick_add_mode = false;
                SetForegroundWindow(hwnd);
                SetFocus(hwnd);
            }
            6001 => {
                self.quick_input.clear();
                self.input_editors[1] = todo_input::Editor::with_limit(80);
                self.quick_scroll = 0;
                self.quick_scroll_pos = 0.;
                self.quick_scroll_vel = 0.;
            }
            6002 => {
                self.quick_add_mode = !self.quick_add_mode;
                self.quick_editing = false;
                if self.quick_add_mode {
                    self.clear_quick_add_inputs();
                    SetForegroundWindow(hwnd);
                    SetFocus(hwnd);
                } else {
                    self.input_editors[2..]
                        .iter_mut()
                        .for_each(todo_input::Editor::end_interaction);
                }
            }
            6010 => {
                self.quick_add_field = 0;
                SetForegroundWindow(hwnd);
                SetFocus(hwnd);
            }
            6011 => {
                self.quick_add_field = 1;
                SetForegroundWindow(hwnd);
                SetFocus(hwnd);
            }
            6012 => {
                self.commit_quick_item();
            }
            6013 => {
                self.quick_add_mode = false;
                self.input_editors[2..]
                    .iter_mut()
                    .for_each(todo_input::Editor::end_interaction);
            }
            6014 => {
                if !self.modal_dialog_open && !self.smoke && self.quick_add_mode {
                    PostMessageW(hwnd, WM_QUICK_BROWSE, 0, 0);
                }
            }
            6099 => {
                let cmd = self.quick_input.trim().to_string();
                if !cmd.is_empty() {
                    launch_app(&cmd);
                    self.expanded = false;
                    self.layout(hwnd);
                }
            }
            h if (7000..8000).contains(&h) => {
                let idx = (h - 7000) as usize;
                let filtered = tasks::filter_quick_items(&self.quick_items, &self.quick_input);
                if idx < filtered.len() {
                    let target_name = filtered[idx].name.clone();
                    let target_cmd = filtered[idx].command.clone();
                    if let Some(pos) = self
                        .quick_items
                        .iter()
                        .position(|it| it.name == target_name && it.command == target_cmd)
                    {
                        self.quick_items.remove(pos);
                        self.clamp_quick_scroll(false);
                        self.sync_quick_motion(true);
                        self.hover = -1;
                        self.quick_anim.card_hover.reset();
                        self.quick_anim.del_hover_t = 0.;
                        self.quick_anim.del_hover_v = 0.;
                        if !self.smoke {
                            tasks::save_quick_items(&self.quick_items);
                        }
                    }
                }
            }
            h if h >= 8000 => {
                let idx = (h - 8000) as usize;
                let filtered = tasks::filter_quick_items(&self.quick_items, &self.quick_input);
                if idx < filtered.len() {
                    let cmd = filtered[idx].command.clone();
                    launch_app(&cmd);
                    self.expanded = false;
                    self.layout(hwnd);
                }
            }
            _ => {}
        }
    }
    /// Calendar hit targets: 5000 add input, 5001 prev month, 5002 next month, 5003 today, 5100+day cell, 5200+i row select/edit, 5300+i row delete, -1 none.
    /// First list row's y and how many rows fit: the composer pushes the list down.
    pub(crate) fn agenda_rows(&self) -> (f64, usize) {
        if self.cal_editing {
            (AGENDA_BTN_Y + 34., 2)
        } else {
            (AGENDA_FIELD_Y + AGENDA_FIELD_H + 8., 5)
        }
    }
    /// Agenda codes: 5000 field, 5004/5005 time −/+, 5006 all day, 5007 Cancel, 5008 Add/Save,
    /// 5200+i edit row i, 5300+i delete it. Month grid: 5001/5002 month −/+, 5003 Today, 5100+day.
    pub(crate) fn cal_hit(&self, x: f64, y: f64) -> i32 {
        if !(16. ..CAL_W - 16.).contains(&x) {
            return -1;
        }
        if x <= AGENDA_X + AGENDA_W + 4. {
            let inside = |x0: f64, w: f64, y0: f64, h: f64| {
                (x0..x0 + w).contains(&x) && (y0..y0 + h).contains(&y)
            };
            if inside(AGENDA_X, AGENDA_W, AGENDA_FIELD_Y, AGENDA_FIELD_H) {
                return 5000;
            }
            if self.cal_editing {
                if inside(AGENDA_X + 38., 26., AGENDA_TIME_Y, 24.) {
                    return 5004;
                }
                if inside(AGENDA_X + 118., 26., AGENDA_TIME_Y, 24.) {
                    return 5005;
                }
                if inside(AGENDA_X + 150., 46., AGENDA_TIME_Y, 24.) {
                    return 5006;
                }
                if inside(AGENDA_X, 94., AGENDA_BTN_Y, 26.) {
                    return 5007;
                }
                if inside(AGENDA_X + 102., 94., AGENDA_BTN_Y, 26.) {
                    return 5008;
                }
            }
            let (list_y, rows) = self.agenda_rows();
            if y >= list_y {
                let row = ((y - list_y) / AGENDA_ROW_H).floor() as usize;
                let idx = self.cal_scroll + row;
                if row < rows && idx < self.calendar.selected_schedule_count() {
                    return if x >= AGENDA_X + AGENDA_W - 24. {
                        5300 + idx as i32
                    } else {
                        5200 + idx as i32
                    };
                }
            }
            return -1;
        }
        if (40. ..64.).contains(&y) {
            if (230. ..258.).contains(&x) {
                return 5001;
            }
            if (388. ..416.).contains(&x) {
                return 5002;
            }
        }
        if (224. ..248.).contains(&y) && (348. ..416.).contains(&x) {
            return 5003;
        }
        let col = 26.;
        let gx = CAL_W - 24. - col * 7.;
        if (gx..gx + col * 7.).contains(&x) && (82. ..218.).contains(&y) {
            let c = ((x - gx) / col).floor() as i32;
            let r = ((y - 82.) / 22.).floor() as i32;
            if (0..7).contains(&c) && (0..6).contains(&r) {
                let first = tasks::first_weekday_of_month(
                    self.calendar.view_year,
                    self.calendar.view_month,
                ) as i32;
                let days =
                    tasks::days_in_month(self.calendar.view_year, self.calendar.view_month) as i32;
                let cell = r * 7 + c;
                let day = cell - first + 1;
                if day >= 1 && day <= days {
                    return 5100 + day;
                }
            }
        }
        -1
    }
    /// Opens the composer for a new event: next full hour today, 09:00 on other days.
    pub(crate) unsafe fn start_new_event(&mut self, hwnd: Hwnd) {
        if !self.cal_editing || self.cal_editing_id.is_some() {
            self.cal_input.clear();
            self.input_editors[0] = todo_input::Editor::with_limit(100);
            self.cal_editing_id = None;
            self.cal_end.clear();
            let mut now = Time::default();
            GetLocalTime(&mut now);
            let today = self.calendar.selected_year == now.year as i32
                && self.calendar.selected_month == now.month as u32
                && self.calendar.selected_day == now.day as u32;
            self.cal_time = Some(if today {
                ((now.hour as u32 + 1) * 60).min(23 * 60)
            } else {
                9 * 60
            });
        }
        self.cal_editing = true;
        SetForegroundWindow(hwnd);
        SetFocus(hwnd);
    }
    pub(crate) fn close_composer(&mut self) {
        self.cal_editing = false;
        self.cal_editing_id = None;
        self.cal_input.clear();
        self.input_editors[0] = todo_input::Editor::with_limit(100);
        self.cal_end.clear();
    }
    /// Moves the picked time by `steps` × 15 minutes, wrapping around midnight.
    pub(crate) fn step_cal_time(&mut self, steps: i32) {
        let day = 24 * 60;
        let now = self.cal_time.unwrap_or(9 * 60) as i32;
        let snapped = now - now.rem_euclid(AGENDA_STEP as i32);
        let base = if steps > 0 || snapped == now {
            snapped
        } else {
            snapped + AGENDA_STEP as i32
        };
        self.cal_time = Some((base + steps * AGENDA_STEP as i32).rem_euclid(day) as u32);
    }
    /// Saves the composer. A time typed before the title (`9:30 Standup`) wins over the picker.
    pub(crate) fn commit_cal_schedule(&mut self) {
        let (typed_start, typed_end, title) = tasks::split_leading_time(&self.cal_input);
        if title.trim().is_empty() {
            return;
        }
        let start = typed_start.or(self.cal_time);
        let st = start.map(tasks::format_time).unwrap_or_default();
        let et = match (typed_end, start) {
            (Some(end), _) => tasks::format_time(end),
            (None, Some(_)) => self.cal_end.clone(),
            (None, None) => String::new(),
        };
        if let Some(id) = self.cal_editing_id {
            self.calendar.edit_schedule(id, &st, &et, &title, "");
        } else {
            self.calendar.add_schedule(&st, &et, &title, "");
        }
        self.close_composer();
    }
    pub(crate) unsafe fn cal_click(&mut self, hwnd: Hwnd, hit: i32) {
        match hit {
            5000 => self.start_new_event(hwnd),
            5001 => self.calendar.prev_month(),
            5002 => self.calendar.next_month(),
            5003 => {
                let mut now = Time::default();
                GetLocalTime(&mut now);
                self.calendar.view_year = now.year as i32;
                self.calendar.view_month = now.month as u32;
                self.calendar
                    .select_date(now.year as i32, now.month as u32, now.day as u32);
                self.cal_scroll = 0;
            }
            5004 | 5005 => self.step_cal_time(if hit == 5004 { -1 } else { 1 }),
            5006 => {
                self.cal_time = match self.cal_time {
                    Some(_) => None,
                    None => Some(9 * 60),
                }
            }
            5007 => self.close_composer(),
            5008 => self.commit_cal_schedule(),
            // Picking a date keeps an open composer: the event goes to the new date.
            5101..=5131 => {
                let day = (hit - 5100) as u32;
                self.calendar
                    .select_date(self.calendar.view_year, self.calendar.view_month, day);
                self.cal_scroll = 0;
            }
            5200..=5299 => {
                let idx = (hit - 5200) as usize;
                let items = self.calendar.selected_schedules();
                if let Some(item) = items.get(idx) {
                    let (id, title, end) = (item.id, item.title.clone(), item.end_time.clone());
                    let time = tasks::parse_time(&item.start_time);
                    self.cal_editing_id = Some(id);
                    self.cal_input = title;
                    self.input_editors[0] = todo_input::Editor::with_limit(100);
                    self.input_editors[0].move_to(&self.cal_input, self.cal_input.len(), false);
                    self.cal_time = time;
                    self.cal_end = end;
                    self.cal_editing = true;
                    SetForegroundWindow(hwnd);
                    SetFocus(hwnd);
                }
            }
            5300..=5399 => {
                let idx = (hit - 5300) as usize;
                let items = self.calendar.selected_schedules();
                if let Some(item) = items.get(idx) {
                    let id = item.id;
                    if self.cal_editing_id == Some(id) {
                        self.close_composer();
                    }
                    self.calendar.delete_schedule(id);
                    self.hover = -1;
                    self.cal_anim.row_hover.reset();
                    self.cal_anim.del_hover_t = 0.;
                    self.cal_anim.del_hover_v = 0.;
                }
            }
            _ => {}
        }
    }
    pub(crate) fn pomo_click(&mut self, hit: i32) {
        match hit {
            4000..=4002 => self.pomo.select(tasks::Phase::ALL[(hit - 4000) as usize]),
            4010 => self.pomo.reset(),
            4011 => self.pomo.toggle(std::time::Instant::now()),
            4020 | 4021 => {
                if self.pomo.adjust(if hit == 4020 { -1 } else { 1 }) {
                    self.settings.pomo_minutes = self.pomo.all_minutes();
                    if !self.smoke {
                        self.settings.save();
                    }
                }
            }
            _ => {}
        }
    }
}
