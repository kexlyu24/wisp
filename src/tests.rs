//! Crate-level unit tests for Wisp state, layout, backdrop, drag-drop, and helpers.

use super::*;

#[test]
fn test_file_data_object_carries_paths() {
    unsafe {
        OleInitialize(null_mut());
    }
    // The shell hands back long names, while TEMP can be a short 8.3 path (RUNNER~1 on CI),
    // so start from the long form.
    let temp = std::fs::canonicalize(std::env::temp_dir()).unwrap();
    let temp = temp.to_string_lossy();
    let dir = std::path::PathBuf::from(temp.trim_start_matches(r"\\?\")).join("wisp-dragout-test");
    let sub = dir.join("sub");
    std::fs::create_dir_all(&sub).unwrap();
    let a = dir.join("a.txt");
    let b = sub.join("b.txt");
    std::fs::write(&a, "a").unwrap();
    std::fs::write(&b, "b").unwrap();
    let paths = vec![
        a.to_string_lossy().to_string(),
        b.to_string_lossy().to_string(),
    ];
    let data = unsafe { file_data_object(&paths) };
    assert!(!data.is_null(), "SHCreateDataObject failed");
    let got = unsafe { extract_hdrop_paths(data as *mut IDataObject) };
    unsafe {
        ((*(*(data as *mut IDataObject)).lp_vtbl).release)(data);
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(got, paths);
}

#[test]
fn test_cover_step_does_not_ping_pong() {
    let (mut pending, mut count) = (false, 0u8);
    // Content seen twice shrinks it (well after start-up).
    assert!(!cover_step(false, &mut pending, &mut count, 10., true));
    assert!(cover_step(false, &mut pending, &mut count, 10., true));
    // Clear checks only grow it back after eight in a row, and not within 3 s of the last switch.
    let mut covered = true;
    for i in 0..7 {
        covered = cover_step(covered, &mut pending, &mut count, 5. + i as f64, false);
        assert!(covered, "grew back after {} clear checks", i + 1);
    }
    assert!(
        cover_step(true, &mut pending, &mut count, 1., false),
        "cooldown ignored"
    );
    assert!(!cover_step(true, &mut pending, &mut count, 3.5, false));
    // Alternating observations never switch it.
    let (mut pending, mut count, mut covered) = (true, 2u8, true);
    for i in 0..40 {
        covered = cover_step(covered, &mut pending, &mut count, 10., i % 2 == 0);
        assert!(covered);
    }
}

#[test]
fn test_flat_detection() {
    let bar = vec![0xf0f0f0u32; 1000];
    assert!(is_flat(&bar));
    // Antialiasing noise and a faint gradient still count as empty.
    let noisy: Vec<u32> = (0..1000)
        .map(|i| if i % 50 == 0 { 0xe8e8e8 } else { 0xf2f2f2 })
        .collect();
    assert!(is_flat(&noisy));
    // Tab text or icons: a few percent of clearly different pixels.
    let tabs: Vec<u32> = (0..1000)
        .map(|i| if i % 20 < 2 { 0x202020 } else { 0xf0f0f0 })
        .collect();
    assert!(!is_flat(&tabs));
    // One side a tab, the other the empty strip: two different flat colors.
    let split: Vec<u32> = (0..1000)
        .map(|i| if i < 500 { 0x3c3c3c } else { 0xdedede })
        .collect();
    assert!(!is_flat(&split));
}

#[test]
fn test_font_installed_detects_substitution() {
    unsafe {
        assert!(font_installed("Segoe UI"));
        assert!(!font_installed("Definitely Not A Real Font 7f3a"));
    }
}

#[test]
fn test_bundled_inter_loads() {
    unsafe {
        let face = font_faces();
        if !font_installed("SF Pro Display") {
            assert_eq!((face(400), face(500)), ("Inter", "Inter Medium"));
        }
        // Either way the bundled files register privately and resolve by name.
        assert!(font_installed("Inter") && font_installed("Inter Medium"));
    }
}

#[test]
fn test_shelf_round_trip() {
    let items = vec![
        create_shelf_item("C:\\a\\one.txt"),
        create_folder_item(vec![
            create_shelf_item("C:\\b\\two.png"),
            create_shelf_item("D:\\three.zip"),
        ]),
    ];
    let parsed = parse_shelf(&serialize_shelf(&items));
    assert_eq!(
        parsed,
        vec![
            vec!["C:\\a\\one.txt".to_string()],
            vec!["C:\\b\\two.png".to_string(), "D:\\three.zip".to_string()]
        ]
    );
    assert!(parse_shelf("X\tC:\\x\nF\t\nG\n").is_empty());
}

#[test]
fn test_com_struct_layouts() {
    assert_eq!(std::mem::size_of::<PointL>(), 8);
    assert_eq!(std::mem::size_of::<Guid>(), 16);
    assert_eq!(std::mem::size_of::<FormatEtc>(), 32);
    assert_eq!(std::mem::size_of::<StgMedium>(), 24);
    assert_eq!(std::mem::size_of::<DropTarget>(), 16);
}

#[test]
fn test_guid_values() {
    assert_eq!(IID_IUNKNOWN.data1, 0);
    assert_eq!(IID_IUNKNOWN.data4, [0xc0, 0, 0, 0, 0, 0, 0, 0x46]);
    assert_eq!(IID_IDROPTARGET.data1, 0x00000122);
    assert_eq!(IID_IDROPTARGET.data4, [0xc0, 0, 0, 0, 0, 0, 0, 0x46]);
}

#[test]
fn test_drop_target_query_interface() {
    let mut target = DropTarget {
        lp_vtbl: &DROP_TARGET_VTBL,
        hwnd: null_mut(),
    };
    let mut ppv = null_mut();
    unsafe {
        let hr = dt_query_interface(&mut target, &IID_IDROPTARGET, &mut ppv);
        assert_eq!(hr, 0);
        assert_eq!(ppv, &mut target as *mut DropTarget as *mut c_void);

        ppv = null_mut();
        let hr2 = dt_query_interface(&mut target, &IID_IUNKNOWN, &mut ppv);
        assert_eq!(hr2, 0);
        assert_eq!(ppv, &mut target as *mut DropTarget as *mut c_void);

        ppv = null_mut();
        let bad_guid = Guid {
            data1: 1,
            data2: 2,
            data3: 3,
            data4: [0; 8],
        };
        let hr3 = dt_query_interface(&mut target, &bad_guid, &mut ppv);
        assert_ne!(hr3, 0);
        assert!(ppv.is_null());
    }
}

#[test]
fn test_drop_target_ref_counting() {
    let mut target = DropTarget {
        lp_vtbl: &DROP_TARGET_VTBL,
        hwnd: null_mut(),
    };
    unsafe {
        assert_eq!(dt_add_ref(&mut target), 1);
        assert_eq!(dt_release(&mut target), 1);
    }
}

#[test]
fn todo_selection_replaces_unicode_in_middle() {
    let mut s = create_test_state();
    s.todo_input = "a😀éz".into();
    s.todo_editor.move_to(&s.todo_input, 1, false);
    s.todo_editor.move_to(&s.todo_input, 7, true);
    s.push_input('中');
    assert_eq!(s.todo_input, "a中z");
    assert_eq!(s.todo_editor.caret, 4);
}

#[test]
fn todo_window_messages_preserve_enter_escape_and_focus_lifecycle() {
    unsafe {
        // Hidden, isolated window: no clipboard, input injection or app startup.
        let class: Vec<u16> = "STATIC".encode_utf16().chain(Some(0)).collect();
        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            class.as_ptr(),
            0,
            0,
            0,
            100,
            100,
            null_mut(),
            null_mut(),
            GetModuleHandleW(std::ptr::null()),
            null_mut(),
        );
        assert!(!hwnd.is_null());
        let mut s = create_test_state();
        s.smoke = true;
        s.active_tab = TAB_TODO;
        s.todo_editing = true;
        SetWindowLongPtrW(hwnd, -21, &mut s as *mut State as isize);
        procedure(hwnd, 0x102, 'a' as usize, 0);
        procedure(hwnd, 0x102, 0xd83d, 0);
        procedure(hwnd, 0x102, 0xde00, 0);
        procedure(hwnd, 0x100, 0x24, 0);
        procedure(hwnd, 0x102, 'b' as usize, 0);
        assert_eq!(s.todo_input, "ba😀");
        procedure(hwnd, 0x100, 0x2e, 0);
        assert_eq!(s.todo_input, "b😀");
        procedure(hwnd, 0x102, 13, 0);
        assert_eq!(s.todos[0].text, "b😀");
        assert!(s.todo_editing);
        assert!(s.todo_input.is_empty());
        procedure(hwnd, 0x102, 'z' as usize, 0);
        procedure(hwnd, 0x100, 27, 0);
        assert!(!s.todo_editing);
        assert_eq!(s.todo_input, "z");
        s.todo_editing = true;
        procedure(hwnd, 0x0008, 0, 0);
        assert!(!s.todo_editing);
        assert_eq!(s.todo_input, "z");
        s.todo_editing = true;
        s.active_tab = TAB_CAL;
        procedure(hwnd, 0x102, 'x' as usize, 0);
        assert_eq!(s.todo_input, "z");
        SetWindowLongPtrW(hwnd, -21, 0);
        DestroyWindow(hwnd);
    }
}

#[test]
fn other_input_editors_preserve_limits_and_independent_selections() {
    let mut s = create_test_state();
    for id in 1..=4 {
        let (text, editor) = s.input_mut(id);
        editor.replace(text, "a😀éz");
        editor.move_to(text, 1, false);
        editor.move_to(text, 7, true);
        editor.replace(text, "中");
        assert_eq!(text, "a中z");
        editor.move_to(text, 0, false);
        editor.move_to(text, text.len(), true);
        editor.replace(text, &"x".repeat(600));
        let expected = match id {
            1 => 100,
            4 => QUICK_CMD_LIMIT,
            _ => 80,
        };
        assert_eq!(text.len(), expected);
    }
    assert!(s.todo_input.is_empty());
}

#[test]
fn updater_settings_targets_stay_inside_the_updates_page() {
    let ctx = settings_win::HitContext {
        section: settings_win::SettingsSection::Updates,
        has_custom_image: false,
        bg_style: 3,
        update_action_enabled: true,
        update_downloading: false,
        has_minimal_hotkey: true,
        recording_hotkey: false,
    };
    assert_eq!(
        settings_win::hit_test(ctx, 350., settings_win::UPD_CARD_Y + 26.),
        settings_win::HIT_UPD_AUTO
    );
    assert_eq!(
        settings_win::hit_test(
            ctx,
            settings_win::UPD_ACTION_X + 60.,
            settings_win::UPD_ACTION_Y + 15.
        ),
        settings_win::HIT_UPD_ACTION
    );
    assert_eq!(
        settings_win::hit_test(ctx, settings_win::SET_WIN_W + 10., 75.),
        settings_win::HIT_NONE
    );
    let lines = update_note_lines("one two\nthree");
    assert_eq!(lines, vec!["one two", "three"]);
}

#[test]
fn shelf_alert_yes_button_fits_inside_shelf() {
    let mut s = create_test_state();
    s.active_tab = TAB_SHELF;
    let (x, y, w, h) = shelf_alert_button(&s);
    assert!(x >= 0. && y >= 0.);
    assert!(x + w <= page_w(TAB_SHELF));
    assert!(y + h <= s.page_h(TAB_SHELF));
    assert!(s.shelf_alert.is_none());
}

#[test]
fn quick_icon_target_preserves_quoted_paths_and_strips_arguments() {
    assert_eq!(
        quick_icon_target("\"C:\\Program Files\\App\\app.exe\" --flag"),
        "C:\\Program Files\\App\\app.exe"
    );
    assert_eq!(quick_icon_target("notepad.exe example.txt"), "notepad.exe");
    assert_eq!(quick_icon_target("ms-settings:"), "ms-settings:");
}

#[test]
fn quick_icon_resize_normalizes_straight_premul_and_legacy_alpha() {
    let straight = vec![0x80_FF_00_00u32; 4 * 4];
    let out = premul_bgra_resize(&straight, 4, 4, 2);
    assert_eq!(out.len(), 4);
    let p = out[0];
    assert_eq!(p >> 24, 0x80);
    assert!(((p >> 16) & 255) >= 0x7F && ((p >> 16) & 255) <= 0x81);
    assert_eq!((p >> 8) & 255, 0);
    assert_eq!(p & 255, 0);

    let legacy = vec![0x00_20_40_60u32; 4 * 4];
    let out_legacy = premul_bgra_resize(&legacy, 4, 4, 2);
    assert_eq!(out_legacy[0] >> 24, 255);
    assert_eq!((out_legacy[0] >> 16) & 255, 0x20);

    let premul = vec![0x80_40_20_10u32; 4 * 4];
    let out_premul = premul_bgra_resize(&premul, 4, 4, 2);
    let pm = out_premul[0];
    let a = pm >> 24;
    assert!((pm >> 16 & 255) <= a && (pm >> 8 & 255) <= a && (pm & 255) <= a);
}

#[test]
fn quick_preview_slot_shifts_neighbors_around_drag() {
    assert_eq!(quick_preview_slot(1, 0, Some(3)), 0);
    assert_eq!(quick_preview_slot(2, 0, Some(3)), 1);
    assert_eq!(quick_preview_slot(3, 0, Some(3)), 2);
    assert_eq!(quick_preview_slot(4, 0, Some(3)), 4);
    assert_eq!(quick_preview_slot(0, 3, Some(1)), 0);
    assert_eq!(quick_preview_slot(1, 3, Some(1)), 2);
    assert_eq!(quick_preview_slot(2, 3, Some(1)), 3);
    assert_eq!(quick_preview_slot(2, 0, None), 2);
}

#[test]
fn quick_drop_target_picks_nearest_slot_inside_grid_and_none_outside() {
    let (x1, y1) = quick_card_pos(1);
    assert_eq!(quick_drop_target(x1 + 20., y1 + 20., 0, 6), Some(1));
    assert!(quick_drop_target(24. + QUICK_CARD_W + 6., 86. + 20., 0, 6).is_some());
    assert_eq!(quick_drop_target(100., 50., 0, 6), None);
    assert_eq!(quick_drop_target(100., QUICK_H + 10., 0, 6), None);
    // With only 2 items on row 0, empty space in lower rows must return None.
    assert_eq!(quick_drop_target(100., 220., 0, 2), None);
}

#[test]
fn quick_icon_resize_avoids_alpha_squared_edge_halo() {
    // Left half opaque white, right half transparent black -> 4x4 down to 2x2 or 1x1.
    let mut img = vec![0u32; 4 * 4];
    for y in 0..4 {
        img[y * 4] = 0xFF_FF_FF_FF;
        img[y * 4 + 1] = 0xFF_FF_FF_FF;
    }
    let out = premul_bgra_resize(&img, 4, 4, 1);
    let p = out[0];
    let a = p >> 24;
    let r = (p >> 16) & 255;
    // Premultiplied white at ~50% alpha must have R == A (within 2), not ~A/2 (alpha^2 darkening).
    assert!(a >= 110 && a <= 145, "unexpected alpha {a}");
    assert!(r.abs_diff(a) <= 2, "alpha^2 dark edge halo: r={r}, a={a}");
}

#[test]
fn quick_drag_spring_animates_and_respects_reduced_motion() {
    let mut s = create_test_state();
    s.active_tab = TAB_QUICK;
    s.tab_to = TAB_QUICK;
    s.panel_w = QUICK_W;
    s.panel_h = QUICK_H;
    s.sync_quick_motion(true);
    let (x0, y0) = quick_card_pos(0);
    let (x1, y1) = quick_card_pos(1);
    s.quick_drag = Some(QuickDrag {
        idx: 0,
        sx: x0 + 20.,
        sy: y0 + 20.,
        start_scroll_y: 0.,
        active: true,
    });
    s.quick_pointer = (x1 + 20., y1 + 20.);
    s.quick_drag_hover = Some(1);

    assert!(s.advance(0.016));
    assert!(s.quick_motion[0].x > x0);
    assert!(s.quick_motion[1].x < x1);
    assert!(s.quick_drag_lift > 0.);

    s.reduced_motion = true;
    s.advance(0.016);
    assert!((s.quick_motion[1].x - x0).abs() < 0.01);
    assert_eq!(s.quick_drag_lift, 1.);
}

#[test]
fn quick_scroll_spring_animates_clamps_and_respects_reduced_motion() {
    assert_eq!(quick_max_scroll(0), 0);
    assert_eq!(quick_max_scroll(6), 0);
    assert_eq!(quick_max_scroll(7), 1);
    assert_eq!(quick_max_scroll(8), 1);
    assert_eq!(quick_max_scroll(9), 2);
    assert_eq!(quick_max_scroll(10), 2);

    let mut s = create_test_state();
    s.active_tab = TAB_QUICK;
    s.tab_to = TAB_QUICK;
    s.panel_w = QUICK_W;
    s.panel_h = QUICK_H;
    while s.quick_items.len() < 10 {
        s.quick_items.push(tasks::QuickItem {
            name: format!("App {}", s.quick_items.len()),
            command: "notepad".into(),
        });
    }

    s.quick_scroll = 2;
    s.quick_scroll_pos = 0.;
    s.quick_scroll_vel = 0.;
    assert!(s.advance(0.016));
    assert!(s.quick_scroll_pos > 0. && s.quick_scroll_pos < 2.);

    // Clamping when list shrinks
    s.quick_items.truncate(7);
    s.clamp_quick_scroll(false);
    assert_eq!(s.quick_scroll, 1);

    // Reduced motion snaps immediately
    s.reduced_motion = true;
    s.quick_scroll_pos = 0.;
    s.advance(0.016);
    assert_eq!(s.quick_scroll_pos, 1.);
    assert_eq!(s.quick_scroll_vel, 0.);
}

pub(crate) fn create_test_state() -> State {
    State {
        expanded: true,
        progress: 1.,
        velocity: 0.,
        play_progress: 0.,
        play_velocity: 0.,
        reduced_motion: false,
        scale: 1.0,
        fonts: [null_mut(); 8],
        ticks: 0,
        smoke: false,
        verified: false,
        smoke_shelf_verified: false,
        smoke_drag_verified: false,
        drop_target: null_mut(),
        media: media::Media::default(),
        receiver: std::sync::mpsc::channel().1,
        hover: -1,
        pressed: -1,
        clock: std::time::Instant::now(),
        last_frame: std::time::Instant::now(),
        dc: null_mut(),
        bitmap: null_mut(),
        original: null_mut(),
        pixels: null_mut(),
        stride: 720,
        text_buffer: std::cell::RefCell::new(Vec::new()),
        text_cache: Default::default(),
        icon_cache: Default::default(),
        renderer: None,
        running: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
        pace: std::sync::Arc::new(std::sync::atomic::AtomicU8::new(PACE_MOTION)),
        wake: std::sync::Arc::new(WakeEvent::null()),
        menu_active: false,
        modal_dialog_open: false,
        last_minute: 0,
        last_caret_phase: -1,
        shelf_items: Vec::new(),
        active_tab: TAB_SHELF,
        tab_from: TAB_SHELF,
        tab_to: TAB_SHELF,
        tab_t: 1.,
        tab_vel: 0.,
        panel_w: EXP_W,
        panel_vel: 0.,
        wheel_acc: 0.,
        todos: Vec::new(),
        todo_input: String::new(),
        todo_editor: Default::default(),
        input_editors: [100, 80, 80, QUICK_CMD_LIMIT].map(todo_input::Editor::with_limit),
        todo_editing: false,
        todo_scroll: 0,
        quick_items: tasks::default_quick_items(),
        quick_input: String::new(),
        quick_editing: false,
        quick_scroll: 0,
        quick_scroll_pos: 0.,
        quick_scroll_vel: 0.,
        quick_drag: None,
        quick_pointer: (0., 0.),
        quick_drag_hover: None,
        quick_settling: None,
        quick_drag_lift: 0.,
        quick_drag_lift_v: 0.,
        quick_drag_scroll_dir: 0,
        quick_drag_scroll_t: 0.,
        quick_motion: Vec::new(),
        quick_add_mode: false,
        quick_add_t: 0.,
        quick_add_tv: 0.,
        quick_name_input: String::new(),
        quick_cmd_input: String::new(),
        quick_add_field: 0,
        calendar: tasks::CalendarState::new(2026, 11, 1, Vec::new()),
        cal_input: String::new(),
        cal_editing: false,
        cal_editing_id: None,
        cal_time: Some(9 * 60),
        cal_end: String::new(),
        compose_t: 0.,
        compose_v: 0.,
        agenda_t: 1.,
        agenda_v: 0.,
        agenda_key: (0, 0, 0),
        cal_scroll: 0,
        pomo: tasks::Pomodoro::new(),
        pomo_anim: PomoAnim::default(),
        music_anim: MusicAnim::default(),
        cal_anim: CalAnim::new(2026, 11),
        todo_anim: TodoAnim::default(),
        shelf_anim: ShelfAnim::default(),
        quick_anim: QuickAnim::default(),
        notif_anim: NotifAnim::default(),
        ui_animating: false,
        timer_t: 0.,
        timer_vel: 0.,
        alert_until: None,
        last_pomo_sec: 0,
        lyrics_tx: None,
        lyrics_rx: None,
        lyrics_key: String::new(),
        lyrics: lyrics::Status::NotFound,
        lyrics_on: false,
        lyrics_t: 0.,
        lyrics_tv: 0.,
        lyric_scroll: -1.,
        lyric_vel: 0.,
        lyric_view_scroll: -1.,
        lyric_view_vel: 0.,
        lyric_manual_until: None,
        lyric_manual_target: 0.,
        lyric_follow_t: 0.,
        lyric_follow_tv: 0.,
        lyric_heights: std::cell::RefCell::new(Vec::new()),
        lyric_tops: std::cell::RefCell::new(Vec::new()),
        lyric_hits: std::cell::RefCell::new(Vec::new()),
        play_pos: 0.,
        panel_h: EXP_H,
        panel_hv: 0.,
        volume: volume::Volume::none(),
        vol_level: -1.,
        vol_muted: false,
        vol_drag: false,
        vol_checked: None,
        vol_refreshed: None,
        clyric_t: 0.,
        clyric_tv: 0.,
        lyric_w: COL_W,
        lyric_wv: 0.,
        lyric_w_target: COL_W,
        clyric_key: (-2, false),
        last_sample: -1.,
        dragging_out: false,
        shelf_saved: String::new(),
        shelf_dirty: false,
        shelf_load_rx: None,
        tray: None,
        shelf_scroll: 0.,
        shelf_hover: -1,
        shelf_remove_hover: -1,
        tab_hover: -1,
        header_hover_last: -1,
        header_hover_clear_tab: usize::MAX,
        header_hover_panel_w: 0.,
        header_hover_x: 0.,
        header_hover_vx: 0.,
        header_hover_w: 0.,
        header_hover_vw: 0.,
        header_hover_a: 0.,
        header_hover_va: 0.,
        header_item_t: [0.; HEADER_HOVER_SLOTS],
        header_item_v: [0.; HEADER_HOVER_SLOTS],
        header_hover_moving: false,
        add_button_hover: false,
        active_folder: None,
        breadcrumb_hover: false,
        drag_source: None,
        drag_start_pos: (0., 0.),
        drag_current_pos: (0., 0.),
        is_dragging: false,
        drag_target: None,
        ole_drag_target: None,
        notify_rx: None,
        notify_history_rx: None,
        notify_stop: None,
        notices: std::collections::VecDeque::new(),
        notice: None,
        notice_until: None,
        notice_t: 0.,
        notice_v: 0.,
        notice_hover: false,
        notif_history: Vec::new(),
        notif_scroll: 0,
        notif_scroll_pos: 0.,
        notif_scroll_vel: 0.,
        notif_unread: false,
        notif_enter_t: 0.,
        notif_enter_v: 0.,
        notif_shift_y: 0.,
        notif_shift_v: 0.,
        notif_shift_idx: 0,
        dismissing_notifs: Vec::new(),
        notif_bell_bounce: 0.,
        notif_bell_bounce_v: 0.,
        notif_badge_t: 0.,
        notif_badge_v: 0.,
        autostart: false,
        switch_t: [0.; 8],
        switch_v: [0.; 8],
        mini_t: 0.,
        mini_v: 0.,
        covered: false,
        cover_pending: false,
        cover_count: 0,
        cover_immediate: false,
        cover_checked: None,
        cover_switched: std::time::Instant::now(),
        cover_w: 0.,
        cover_worker: None,
        cover_in_flight: false,
        cover_gen: 0,
        fullscreen_mode: FullscreenMode::None,
        fullscreen_checked: None,
        topmost_blocked_by: null_mut(),
        minimal_hotkey_registered: None,
        minimal_hotkey_conflict: false,
        settings: settings::Settings::default(),
        main_hwnd: null_mut(),
        settings_win: settings_win::SettingsWindow::new(),
        settings_win_moving: false,
        updater: updater::Updater::default(),
        web_drop_rx: None,
        web_drop_status: String::new(),
        shelf_alert: None,
        quick_icons: QuickIconCache::disabled(),
        bg_custom_exists: false,
        bg_custom_base: None,
        bg_custom_pixels: None,
        bg_custom_worker: None,
        bg_custom_gen: 0,
        backdrop: Default::default(),
        backdrop_busy: Default::default(),
        backdrop_ready: Default::default(),
        backdrop_worker: None,
        backdrop_has_frame: false,
        backdrop_capture_h: 0,
        backdrop_seen: Default::default(),
        backdrop_params_dirty: false,
        backdrop_at: None,
        backdrop_active_until: None,
        was_motion: false,
        bubble_r_t: 0.,
        bubble_r_v: 0.,
        bubble_r_kind: island::BubbleKind::None,
        bubble_r_hover: 0.,
        bubble_r_hover_v: 0.,
        bubble_l_t: 0.,
        bubble_l_v: 0.,
        bubble_l_kind: island::BubbleKind::None,
        bubble_l_hover: 0.,
        bubble_l_hover_v: 0.,
        bubble_hovered: 0,
        island_top_bridge_hold: false,
        island_t: 0.,
        island_v: 0.,
        island_center_override: island::IslandCenterOverride::Auto,
        pomo_center_t: 0.,
        pomo_center_v: 0.,
        island_hover_suppress_until: None,
    }
}

#[test]
fn test_folder_grouping_and_ungrouping() {
    let f1 = create_shelf_item("test_a.txt");
    let f2 = create_shelf_item("test_b.png");
    let f3 = create_shelf_item("test_c.rs");

    let items = vec![f1, f2, f3];
    let mut state = create_test_state();
    state.shelf_items = items;

    // Merge file 1 into file 0 -> creates folder with 2 items
    state.merge_items(1, 0);
    assert_eq!(state.shelf_items.len(), 2);
    assert!(state.shelf_items[0].is_group());
    assert_eq!(state.shelf_items[0].name, "Folder");
    assert_eq!(state.shelf_items[0].size_str, "2 items");
    assert_eq!(state.shelf_items[0].children.len(), 2);
    assert_eq!(classify_file(&state.shelf_items[0]), FileKind::Folder);
    assert_eq!(state.total_items(), 3);

    // Merge 3rd file into existing folder -> folder now has 3 items
    state.merge_items(1, 0);
    assert_eq!(state.shelf_items.len(), 1);
    assert!(state.shelf_items[0].is_group());
    assert_eq!(state.shelf_items[0].children.len(), 3);
    assert_eq!(state.shelf_items[0].size_str, "3 items");

    // Enter folder view
    state.active_folder = Some(0);
    assert_eq!(state.current_items().len(), 3);

    // Remove 1 child from folder -> 2 items remain, stays in folder view
    state.remove_folder_child(0, 0);
    assert_eq!(state.shelf_items[0].children.len(), 2);
    assert_eq!(state.shelf_items[0].size_str, "2 items");
    assert_eq!(state.active_folder, Some(0));

    // Remove 1 more child -> 1 item remains -> ungroups cleanly!
    state.remove_folder_child(0, 0);
    assert_eq!(state.shelf_items.len(), 1);
    assert!(!state.shelf_items[0].is_group());
    assert_eq!(state.active_folder, None);
    assert_eq!(state.shelf_items[0].name, "test_c.rs");

    // Remove final item
    state.shelf_items.clear();
    assert_eq!(state.total_items(), 0);
}

#[test]
fn test_appearance_settings_and_hit_testing() {
    let mut state = create_test_state();
    state.smoke = true;

    // Sidebar Appearance & Quit targets
    let main_ctx = settings_win::HitContext {
        section: settings_win::SettingsSection::Notch,
        has_custom_image: false,
        bg_style: state.settings.bg_style,
        update_action_enabled: true,
        update_downloading: false,
        has_minimal_hotkey: true,
        recording_hotkey: false,
    };
    assert_eq!(
        settings_win::hit_test(
            main_ctx,
            80.,
            settings_win::NAV_Y0 + 2. * settings_win::NAV_STEP + 16.
        ),
        settings_win::HIT_NAV_BASE + 2
    );
    assert_eq!(
        settings_win::hit_test(main_ctx, 80., 390.),
        settings_win::HIT_QUIT
    );
    assert_eq!(
        settings_win::hit_test(main_ctx, -10., 10.),
        settings_win::HIT_NONE
    );

    // Appearance section hit tests & blur mapping
    let bg_ctx = settings_win::HitContext {
        section: settings_win::SettingsSection::Appearance,
        has_custom_image: false,
        bg_style: 4,
        update_action_enabled: true,
        update_downloading: false,
        has_minimal_hotkey: true,
        recording_hotkey: false,
    };
    let layout = settings_win::appearance_layout(false, 4);
    assert_eq!(settings_win::blur_from_x(settings_win::BLUR_TRACK_X0, 4), 0);
    assert_eq!(
        settings_win::blur_from_x(settings_win::BLUR_TRACK_X1, 4),
        30
    );
    assert_eq!(
        settings_win::blur_from_x(
            (settings_win::BLUR_TRACK_X0 + settings_win::BLUR_TRACK_X1) * 0.5,
            4
        ),
        15
    );
    for glass_style in 0..=2 {
        assert_eq!(
            settings_win::blur_from_x(settings_win::BLUR_TRACK_X0, glass_style),
            1
        );
        assert_eq!(
            settings_win::blur_from_x(settings_win::BLUR_TRACK_X1, glass_style),
            30
        );
    }
    for i in 0..4 {
        let r = settings_win::opacity_pill_rect(layout.opacity_row_y, i);
        assert_eq!(
            settings_win::hit_test(bg_ctx, r.0 + r.2 * 0.5, r.1 + r.3 * 0.5),
            settings_win::HIT_BG_OPACITY_BASE + i as i32
        );
    }
}

#[test]
fn test_frost_blurs_and_tints() {
    let (w, h) = (64, 32);
    // A white square in the middle of black.
    let src: Vec<u32> = (0..w * h)
        .map(|i| {
            if (24..40).contains(&(i % w)) && (8..24).contains(&(i / w)) {
                0xffffff
            } else {
                0
            }
        })
        .collect();
    let sharp = frost(&src, w, h, 0, (0, 0, 0), 0);
    let soft = frost(&src, w, h, 16, (0, 0, 0), 0);
    assert!(soft.iter().all(|p| p >> 24 == 255));
    // Blur spreads light into the black around the square and softens its inside.
    assert_eq!(sharp[16 * w + 20] & 255, 0);
    assert!(soft[16 * w + 20] & 255 > 20);
    assert!(soft[16 * w + 32] & 255 < 255);
    // Full tint covers the capture.
    assert!(frost(&src, w, h, 16, (10, 20, 30), 255)
        .iter()
        .all(|&p| p == 0xff0a141e));
}

#[test]
fn liquid_glass_diffuses_the_middle_and_keeps_the_rim_clearer() {
    // A white square in the middle of black. Odd sizes must not read past the capture.
    let (w, h) = (161, 81);
    let src: Vec<u32> = (0..w * h)
        .map(|i| {
            if (60..100).contains(&(i % w)) && (20..60).contains(&(i / w)) {
                0xffffff
            } else {
                0
            }
        })
        .collect();
    let (mut body, mut rim, mut scratch) = (vec![], vec![], GlassScratch::default());
    let mut spread = |blur| {
        liquid_glass_into(&src, w, h, blur, 80, &mut body, &mut rim, &mut scratch);
        assert_eq!((body.len(), rim.len()), (w * h, (w / 2) * (h / 2)));
        assert!(body.iter().chain(&rim).all(|p| p >> 24 == 255));
        let far = rim[2 * (w / 2) + 2] & 255;
        assert_eq!(rim[20 * (w / 2) + 27] & 255, far, "the rim is not blurred");
        assert!(rim[20 * (w / 2) + 40] & 255 > body[40 * w + 80] & 255);
        (body[40 * w + 54] & 255) - (body[4 * w + 4] & 255)
    };
    let (thin, thick) = (spread(6), spread(24));
    assert!(thick > thin && thick > 20, "{thin} {thick}");

    liquid_glass_into(&src[..6], 3, 2, 16, 80, &mut body, &mut rim, &mut scratch);
    assert_eq!((body.len(), rim.len()), (6, 1));
}

#[test]
fn changes_out_of_sight_never_show_through_liquid_glass() {
    let (w, h, win_w, win_h) = (400, 200, 140, 36);
    let process = |src: &[u32], blur| {
        let (mut body, mut rim) = (vec![], vec![]);
        let mut scratch = GlassScratch::default();
        let rows = src.len() / w;
        liquid_glass_into(src, w, rows, blur, 80, &mut body, &mut rim, &mut scratch);
        (body, rim)
    };
    for blur in [4, 8, 16, 27, 54] {
        let seen = BackdropView::behind(win_w, win_h, liquid_glass_reach(blur), w, h);
        let dark = vec![0u32; w * h];
        let lit: Vec<u32> = (0..w * h)
            .map(|i| {
                if (seen.x0..seen.x1).contains(&(i % w)) && i / w < seen.y1 {
                    0
                } else {
                    0xffffff
                }
            })
            .collect();
        assert!(!seen.differs(&dark, &lit, w));
        let ((body_a, rim_a), (body_b, rim_b)) = (process(&dark, blur), process(&lit, blur));
        // The worker processes only the top of the picture for a closed pill.
        let top = seen.y1.next_multiple_of(4);
        let (body_top, rim_top) = process(&lit[..w * top], blur);
        let left = (w - win_w) / 2;
        for y in 0..win_h {
            let row = y * w + left..y * w + left + win_w;
            assert_eq!(
                body_a[row.clone()],
                body_top[row.clone()],
                "{blur}, row {y}"
            );
            assert_eq!(body_a[row.clone()], body_b[row], "blur {blur}, row {y}");
            let row = y / 2 * (w / 2) + left / 2..y / 2 * (w / 2) + (left + win_w) / 2;
            assert_eq!(rim_a[row.clone()], rim_top[row.clone()], "{blur}, row {y}");
            assert_eq!(rim_a[row.clone()], rim_b[row], "blur {blur}, row {y}");
        }
        assert_ne!(body_a, body_b);
    }

    let seen = BackdropView::behind(win_w, win_h, 10, w, h);
    let mut shot = vec![0u32; w * h];
    shot[(win_h + 9) * w + seen.x1 - 1] = 1;
    assert!(seen.differs(&vec![0; w * h], &shot, w));
    let whole = BackdropView {
        x0: 0,
        x1: w,
        y1: h,
    };
    assert!(whole.contains(seen) && !seen.contains(whole) && seen.contains(seen));
    assert_eq!(BackdropView::behind(w, h, 10, w, h), whole);
}

#[test]
fn newer_top_rows_replace_only_the_top_of_a_frame() {
    let mut frame = BackdropFrame {
        w: 4,
        h: 4,
        glass: vec![1; 16],
        rim_raw: Some(vec![2; 4]),
    };
    assert!(!frame.update_top(&[1; 8], &[2; 2]));
    assert!(frame.update_top(&[1; 8], &[3; 2]));
    assert!(frame.update_top(&[5; 8], &[3; 2]));
    assert_eq!(frame.glass, [[5; 8], [1; 8]].concat());
    assert_eq!(frame.rim_raw.as_deref(), Some(&[3, 3, 2, 2][..]));
}

#[test]
fn glass_labels_turn_white_and_keep_their_hierarchy() {
    assert_eq!(vibrant_grey(WHITE), (WHITE, 1.));
    let (color, secondary) = vibrant_grey(SECONDARY);
    assert_eq!(color, WHITE);
    let (_, tertiary) = vibrant_grey(TERTIARY);
    let (_, fill) = vibrant_grey(rgb(28, 28, 30));
    assert!(1. > secondary && secondary > tertiary && tertiary > fill && fill > 0.);
    // Shadows and real colours keep their meaning.
    for color in [rgb(0, 0, 0), BLUE, RED] {
        assert_eq!(vibrant_grey(color), (color, 1.));
    }
}

#[test]
fn test_custom_bg_preparation() {
    let temp_dir = std::env::temp_dir();
    let test_img_path = temp_dir.join("wisp_test_bg.png");
    let img = image::RgbImage::from_fn(64, 64, |x, y| {
        image::Rgb([(x * 4) as u8, (y * 4) as u8, 128])
    });
    img.save(&test_img_path).expect("failed to save test image");

    // Test with medium blur (2) and center position (0)
    let prepared = prepare_custom_bg(test_img_path.to_str().unwrap(), 200, 100, 2, 0, 100);
    assert!(prepared.is_some());
    let (w, h, pixels) = prepared.unwrap();
    assert_eq!(w, 200);
    assert_eq!(h, 100);
    assert_eq!(pixels.len(), 200 * 100);

    for p in &pixels {
        let r = (p >> 16) & 255;
        let g = (p >> 8) & 255;
        let b = p & 255;
        assert!(r <= 120);
        assert!(g <= 120);
        assert!(b <= 150);
    }

    // Test with no blur (0) and top position (1)
    let prepared_top = prepare_custom_bg(test_img_path.to_str().unwrap(), 200, 100, 0, 1, 50);
    assert!(prepared_top.is_some());
    // Half opacity: opaque, colours dimmed to at most half.
    for p in &prepared_top.unwrap().2 {
        assert_eq!(p >> 24, 255);
        assert!((p >> 16) & 255 <= 127 && (p >> 8) & 255 <= 127 && p & 255 <= 127);
    }

    // Test with heavy blur (3) and bottom position (2)
    let prepared_bot = prepare_custom_bg(test_img_path.to_str().unwrap(), 200, 100, 30, 2, 100);
    assert!(prepared_bot.is_some());

    let _ = std::fs::remove_file(test_img_path);
}

#[test]
fn test_notification_tab_geometry_and_layout() {
    assert_eq!(TAB_MUSIC, 0);
    assert_eq!(TAB_CAL, 1);
    assert_eq!(TAB_TODO, 2);
    assert_eq!(TAB_POMO, 3);
    assert_eq!(TAB_SHELF, 4);
    assert_eq!(TAB_QUICK, 5);
    assert_eq!(TAB_NOTIF, 6);
    assert_eq!(TAB_COUNT, 7);

    assert_eq!(page_w(TAB_NOTIF), NOTIF_W);

    let state = create_test_state();
    assert_eq!(state.page_h(TAB_NOTIF), NOTIF_H);

    let notif_tab = state.tab_x(TAB_NOTIF);
    let gear_btn = gear_rect(state.panel_w_now());
    assert_eq!(notif_tab.1, 34.);
    assert_eq!(gear_btn.1, 34.);
    // Tab width is 34, plus 4px gap = 38px spacing between Notification Center and Gear button
    assert_eq!(notif_tab.0 + 34. + 4., gear_btn.0);
}

#[test]
fn notch_header_gear_is_action_not_tab() {
    assert_eq!(TAB_COUNT, 7);
    let mut state = create_test_state();
    state.active_tab = TAB_NOTIF;
    state.tab_from = TAB_NOTIF;
    state.tab_to = TAB_NOTIF;
    state.panel_w = NOTIF_W;
    let (gx, gw) = gear_rect(state.panel_w_now());
    assert_eq!(state.header_hit(gx + gw * 0.5, 20.), HEADER_SETTINGS);
    let (nx, nw) = state.tab_x(TAB_NOTIF);
    assert_eq!(nx + nw + 4., gx);
    assert_eq!(state.header_hit(nx + nw * 0.5, 20.), TAB_NOTIF as i32);
}

#[test]
fn settings_popup_leaves_notch_decoupled() {
    let mut s = create_test_state();
    s.smoke = true;
    s.expanded = false;
    s.active_tab = TAB_MUSIC;
    s.updater.auto = true;
    s.settings_win.snap_auto_switch(false);

    unsafe {
        settings_win::SettingsWindow::toggle(&mut s);
    }
    assert!(s.settings_win.is_open());
    assert!(!s.expanded);
    assert_eq!(s.active_tab, TAB_MUSIC);

    // Advance should spring auto_switch_t toward 1.0 when open and return true
    s.settings_win.snap_auto_switch(false);
    assert!(s.advance(0.016));
    assert!(s.settings_win.auto_switch_t() > 0.0);

    // Reduced motion snaps immediately
    s.reduced_motion = true;
    s.advance(0.016);
    assert_eq!(s.settings_win.auto_switch_t(), 1.0);

    // Toggle closes again without disturbing notch state
    unsafe {
        settings_win::SettingsWindow::toggle(&mut s);
    }
    assert!(!s.settings_win.is_open());
    assert!(!s.expanded);
    assert_eq!(s.active_tab, TAB_MUSIC);
}

#[test]
fn notch_wheel_clamps_at_notif_and_gear_click_leaves_notch_decoupled() {
    unsafe {
        let class = wide("STATIC");
        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            class.as_ptr(),
            0,
            0,
            0,
            100,
            100,
            null_mut(),
            null_mut(),
            GetModuleHandleW(std::ptr::null()),
            null_mut(),
        );
        assert!(!hwnd.is_null());

        let mut s = create_test_state();
        s.smoke = true;
        s.scale = 1.0;
        s.expanded = true;
        s.progress = 1.0;
        s.active_tab = TAB_NOTIF;
        s.tab_from = TAB_NOTIF;
        s.tab_to = TAB_NOTIF;
        s.tab_t = 1.0;
        s.panel_w = NOTIF_W;
        s.panel_h = s.page_h(TAB_NOTIF);
        assert!(s.usable());
        SetWindowLongPtrW(hwnd, -21, &mut s as *mut State as isize);

        // Scrolling forward past TAB_NOTIF clamps at TAB_NOTIF (6)
        let wheel_down = ((-120i16 as u16) as usize) << 16;
        procedure(hwnd, 0x020A, wheel_down, 0);
        assert_eq!(s.active_tab, TAB_NOTIF);

        // Clicking Gear header action toggles Settings popup without changing notch tab/expanded
        let (gx, gw) = gear_rect(s.panel_w_now());
        let click_x = (gx + gw * 0.5).round() as i16;
        let click_y = 20i16;
        let lparam = ((click_y as u16 as isize) << 16) | (click_x as u16 as isize);

        procedure(hwnd, 0x0201, 0, lparam);
        procedure(hwnd, 0x0202, 0, lparam);
        assert!(s.settings_win.is_open());
        assert_eq!(s.active_tab, TAB_NOTIF);
        assert!(s.expanded);

        // Second Gear click hides Settings popup
        procedure(hwnd, 0x0201, 0, lparam);
        procedure(hwnd, 0x0202, 0, lparam);
        assert!(!s.settings_win.is_open());
        assert_eq!(s.active_tab, TAB_NOTIF);
        assert!(s.expanded);

        // Modal dialog guard prevents Gear click from toggling Settings popup
        s.modal_dialog_open = true;
        procedure(hwnd, 0x0201, 0, lparam);
        procedure(hwnd, 0x0202, 0, lparam);
        assert!(!s.settings_win.is_open());
        s.modal_dialog_open = false;

        SetWindowLongPtrW(hwnd, -21, 0);
        DestroyWindow(hwnd);
    }
}

#[test]
fn test_notification_center_history_and_clear() {
    let mut state = create_test_state();
    assert!(!state.has_clear(TAB_NOTIF));

    state.notif_history.push(notify::Notice {
        aumid: "com.example.app".to_string(),
        app: "Example".to_string(),
        title: "Hello".to_string(),
        body: "World".to_string(),
        icon: None,
        picture: false,
        circle: false,
        arrival: 134383028845235997,
    });

    assert!(state.has_clear(TAB_NOTIF));
    assert_eq!(state.notif_history.len(), 1);

    // Hit card 0: inside card bounds -> 6000
    assert_eq!(state.notif_hit(200., NOTIF_Y0 + 20.), 6000);
    // Hit dismiss "x" of card 0: at (402., NOTIF_Y0 + 16.) -> 7000
    assert_eq!(state.notif_hit(402., NOTIF_Y0 + 16.), 7000);

    // Outside cards -> -1
    assert_eq!(state.notif_hit(10., NOTIF_Y0 + 20.), -1);
    assert_eq!(state.notif_hit(200., 10.), -1);

    // Clamping scroll
    state.notif_scroll = 10;
    state.clamp_notif_scroll();
    assert_eq!(state.notif_scroll, 0);

    // Clearing history
    state.notif_history.clear();
    assert!(!state.has_clear(TAB_NOTIF));
    assert_eq!(state.notif_hit(200., NOTIF_Y0 + 20.), -1);
}

#[test]
fn test_notification_center_animations() {
    let mut state = create_test_state();
    state.active_tab = TAB_NOTIF;
    state.expanded = true;
    state.notif_enter_t = 0.;
    state.notif_enter_v = 0.;

    // 1. Advance should spring notif_enter_t towards 1.0
    let dt = 1.0 / 60.0;
    let animating = state.advance(dt);
    assert!(animating);
    assert!(state.notif_enter_t > 0.0);

    // 2. Smooth scrolling spring
    state.notif_scroll = 2;
    state.notif_scroll_pos = 0.;
    state.advance(dt);
    assert!(state.notif_scroll_pos > 0.0);

    // 3. Dismissing cards spring progress and retain condition
    let dummy_notice = notify::Notice {
        aumid: "test.app".to_string(),
        app: "Test".to_string(),
        title: "T".to_string(),
        body: "B".to_string(),
        icon: None,
        picture: false,
        circle: false,
        arrival: 0,
    };
    state.dismissing_notifs.push(DismissingNotice {
        notice: dummy_notice.clone(),
        y: NOTIF_Y0,
        progress: 0.0,
        velocity: 0.0,
    });
    state.advance(dt);
    assert!(state.dismissing_notifs[0].progress > 0.0);

    // Fast-forward dismissing progress past 0.98 -> should be pruned
    state.dismissing_notifs[0].progress = 0.99;
    state.advance(dt);
    assert!(state.dismissing_notifs.is_empty());

    // 4. Bell bounce and badge pop springs
    state.notif_bell_bounce = 1.0;
    state.notif_bell_bounce_v = 0.0;
    state.notif_unread = true;
    state.notif_history.push(dummy_notice);
    state.advance(dt);
    // Bell bounce moves toward 0.0, badge_t moves toward 1.0
    assert!(state.notif_bell_bounce < 1.0);
    assert!(state.notif_badge_t > 0.0);
}

#[test]
fn browser_lyrics_gate_skips_excluded_sites_and_resumes_when_allowed() {
    let mut s = create_test_state();
    let (tx, rx) = std::sync::mpsc::channel();
    s.lyrics_tx = Some(tx);
    s.lyrics_on = true;
    s.settings.collapsed_lyrics = true;

    // 1. Excluded browser video (e.g. Facebook/IG/TikTok): no request sent, Unsupported set, lyrics_on kept.
    s.media = media::Media {
        title: "Funny Reel".into(),
        artist: "@creator".into(),
        app: "chrome".into(),
        playing: true,
        lyrics_allowed: false,
        ..Default::default()
    };
    s.request_lyrics();
    assert!(
        rx.try_recv().is_err(),
        "must not send lyrics request for excluded site"
    );
    assert!(matches!(s.lyrics, lyrics::Status::Unsupported));
    assert!(s.lyrics_key.is_empty());
    assert!(s.lyrics_on, "lyrics_on preference must be preserved");
    assert!(!s.collapsed_lyrics_active());
    assert!(!s.lyrics_retryable());

    // Even a forced retry must not send a request when disallowed.
    s.retry_lyrics();
    assert!(rx.try_recv().is_err());
    assert!(matches!(s.lyrics, lyrics::Status::Unsupported));

    // 2. Same browser track becomes allowed (e.g. user returns to YouTube tab) -> immediately fetches.
    s.media.lyrics_allowed = true;
    s.request_lyrics();
    let req = rx.try_recv().expect("expected lyrics request once allowed");
    assert_eq!(req.title, "Funny Reel");
    assert!(matches!(s.lyrics, lyrics::Status::Loading));

    // 3. Switch back to an excluded site, then go idle -> Unsupported resets to NotFound when idle.
    s.media = media::Media {
        title: "Another Reel".into(),
        artist: "@creator".into(),
        app: "msedge".into(),
        playing: true,
        lyrics_allowed: false,
        ..Default::default()
    };
    s.request_lyrics();
    assert!(rx.try_recv().is_err());
    assert!(matches!(s.lyrics, lyrics::Status::Unsupported));
    assert!(s.lyrics_on);

    s.media = media::Media {
        title: media::IDLE_TITLE.into(),
        artist: media::IDLE_ARTIST.into(),
        lyrics_allowed: false,
        ..Default::default()
    };
    s.request_lyrics();
    assert!(rx.try_recv().is_err());
    assert!(matches!(s.lyrics, lyrics::Status::NotFound));
    assert!(s.lyrics_key.is_empty());
    assert!(s.lyrics_on);
}

fn sample_synced_lyrics(count: usize) -> lyrics::Status {
    lyrics::Status::Synced(
        (0..count)
            .map(|i| lyrics::Line {
                time: (i * 5) as f64,
                text: format!("Line {}", i + 1),
            })
            .collect(),
    )
}

#[test]
fn lyric_manual_scroll_clamps_supports_touchpad_deltas_and_isolates_collapsed_scroll() {
    let mut s = create_test_state();
    s.expanded = true;
    s.lyrics_on = true;
    s.lyrics_t = 1.;
    s.panel_h = NP_LYRICS_H;
    s.play_pos = 5.; // lyric_target() == 1.0
    s.lyrics = sample_synced_lyrics(5);
    s.lyric_scroll = 1.;
    s.lyric_view_scroll = 1.;

    let now = std::time::Instant::now();
    // Half-notch touchpad delta (-60) advances by 0.625 lines.
    assert!(s.scroll_lyrics_by(-60., now));
    assert!(s.lyric_manual_until.is_some());
    assert!((s.lyric_manual_target - 1.625).abs() < 1e-6);

    // Repeated scroll down clamps at last line index (4.0).
    for _ in 0..10 {
        assert!(s.scroll_lyrics_by(-120., now));
    }
    assert!((s.lyric_manual_target - 4.).abs() < 1e-6);

    // Advance one frame: view scroll moves toward 4.0 while collapsed lyric_scroll stays at 1.0.
    s.advance(0.016);
    assert!(s.lyric_view_scroll > 1.);
    assert!((s.lyric_scroll - 1.).abs() < 1e-6);
    assert!(s.lyric_follow_t > 0.);

    // Repeated scroll up clamps at 0.0.
    for _ in 0..10 {
        assert!(s.scroll_lyrics_by(120., now));
    }
    assert!((s.lyric_manual_target - 0.).abs() < 1e-6);
}

#[test]
fn lyric_manual_scroll_ignores_single_line_and_non_synced() {
    let mut s = create_test_state();
    let now = std::time::Instant::now();
    for status in [
        lyrics::Status::Plain(Vec::new()),
        lyrics::Status::Plain(vec!["Only one".into()]),
        lyrics::Status::NotFound,
        sample_synced_lyrics(1),
    ] {
        s.lyrics = status;
        assert!(!s.scroll_lyrics_by(-120., now));
        assert!(s.lyric_manual_until.is_none());
    }
}

#[test]
fn plain_lyrics_target_estimates_evenly_handles_zero_duration_and_stays_out_of_collapsed() {
    let mut s = create_test_state();
    s.expanded = true;
    s.lyrics_on = true;
    s.lyrics_t = 1.;
    s.settings.collapsed_lyrics = true;
    s.media.playing = true;
    s.media.duration = 200;
    s.lyrics = lyrics::Status::Plain((1..=5).map(|i| format!("Plain line {i}")).collect());

    s.play_pos = 0.;
    assert!((s.lyric_target() - 0.).abs() < 1e-6);
    s.play_pos = 100.;
    assert!((s.lyric_target() - 2.).abs() < 1e-6);
    s.play_pos = 250.;
    assert!((s.lyric_target() - 4.).abs() < 1e-6);

    // Zero duration must not divide by zero.
    s.media.duration = 0;
    assert_eq!(s.lyric_target(), 0.);

    // Plain lyrics never appear in the collapsed notch pill.
    assert!(!s.collapsed_lyrics_active());

    // Plain lyrics with >1 line support manual wheel scrolling + Follow, but clicking a line never seeks.
    let now = std::time::Instant::now();
    assert!(s.scroll_lyrics_by(-120., now));
    assert!(s.lyric_manual_until.is_some());
    s.play_pos = 42.;
    s.music_click(MEDIA_X + 10., 9002);
    assert_eq!(s.play_pos, 42.);
    assert!(s.lyric_manual_until.is_some());
}

#[test]
fn lyric_manual_auto_follows_on_timeout_collapse_toggle_and_reduced_motion() {
    let mut s = create_test_state();
    s.expanded = true;
    s.lyrics_on = true;
    s.lyrics_t = 1.;
    s.panel_h = NP_LYRICS_H;
    s.play_pos = 5.; // lyric_target() == 1.0
    s.lyrics = sample_synced_lyrics(5);
    s.lyric_scroll = 1.;
    s.lyric_view_scroll = 1.;

    // Expired timeout clears manual mode.
    s.lyric_manual_target = 3.5;
    s.lyric_manual_until = Some(std::time::Instant::now() - std::time::Duration::from_millis(1));
    s.advance(0.016);
    assert!(s.lyric_manual_until.is_none());

    // Reduced motion snaps view scroll and follow button immediately.
    let now = std::time::Instant::now();
    s.reduced_motion = true;
    assert!(s.scroll_lyrics_by(-240., now));
    s.advance(0.016);
    assert!((s.lyric_view_scroll - s.lyric_manual_target).abs() < 1e-6);
    assert!((s.lyric_follow_t - 1.).abs() < 1e-6);
    assert_eq!(s.lyric_view_vel, 0.);
    assert_eq!(s.lyric_follow_tv, 0.);

    // Collapsing clears manual mode and snaps back to lyric_target().
    s.expanded = false;
    s.advance(0.016);
    assert!(s.lyric_manual_until.is_none());
    assert!((s.lyric_view_scroll - 1.).abs() < 1e-6);
    assert_eq!(s.lyric_follow_t, 0.);

    // Toggling lyrics off also clears manual mode.
    s.expanded = true;
    assert!(s.scroll_lyrics_by(-120., now));
    s.lyrics_on = false;
    s.advance(0.016);
    assert!(s.lyric_manual_until.is_none());
}

#[test]
fn lyric_follow_button_hit_takes_priority_over_lyric_lines_and_resets_manual_mode() {
    let mut s = create_test_state();
    s.expanded = true;
    s.lyrics_on = true;
    s.lyrics_t = 1.;
    s.panel_h = NP_LYRICS_H;
    s.lyrics = sample_synced_lyrics(5);
    let (fx, fy, fw, fh) = s.lyric_follow_rect();
    s.lyric_hits.borrow_mut().push((fy - 4., fy + fh + 4., 0));
    s.lyric_follow_t = 1.;
    s.lyric_manual_until = Some(std::time::Instant::now() + LYRIC_MANUAL_TIMEOUT);

    // Follow pill wins over underlying lyric line.
    assert_eq!(s.music_hit(fx + fw * 0.5, fy + fh * 0.5), 9);
    s.music_click(fx + fw * 0.5, 9);
    assert!(s.lyric_manual_until.is_none());

    // Once Follow is hidden, the underlying lyric line is clickable again.
    s.lyric_follow_t = 0.;
    assert_eq!(s.music_hit(fx + fw * 0.5, fy + fh * 0.5), 9000);
}

#[test]
fn lyric_line_click_clears_manual_mode() {
    let mut s = create_test_state();
    s.lyrics = sample_synced_lyrics(5);
    s.lyric_manual_until = Some(std::time::Instant::now() + LYRIC_MANUAL_TIMEOUT);
    s.music_click(MEDIA_X + 10., 9002);
    assert!(s.lyric_manual_until.is_none());
    assert!((s.play_pos - 10.).abs() < 1e-6);
}

#[test]
fn lyric_wheel_scrolls_inside_viewport_and_switches_tab_in_header() {
    unsafe {
        let class = wide("STATIC");
        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            class.as_ptr(),
            0,
            0,
            0,
            NP_W as i32,
            NP_LYRICS_H as i32,
            null_mut(),
            null_mut(),
            GetModuleHandleW(std::ptr::null()),
            null_mut(),
        );
        assert!(!hwnd.is_null());

        let mut s = create_test_state();
        s.smoke = true;
        s.scale = 1.0;
        s.expanded = true;
        s.progress = 1.0;
        s.active_tab = TAB_MUSIC;
        s.tab_from = TAB_MUSIC;
        s.tab_to = TAB_MUSIC;
        s.tab_t = 1.0;
        s.lyrics_on = true;
        s.lyrics_t = 1.0;
        s.panel_w = NP_W;
        s.panel_h = NP_LYRICS_H;
        s.lyrics = sample_synced_lyrics(5);
        s.lyric_scroll = 0.;
        s.lyric_view_scroll = 0.;
        assert!(s.usable());
        SetWindowLongPtrW(hwnd, -21, &mut s as *mut State as isize);

        let mut r = Rect::default();
        GetWindowRect(hwnd, &mut r);
        let wheel_down = ((-120i16 as u16) as usize) << 16;

        // Inside lyrics viewport -> scrolls lyrics, stays on TAB_MUSIC.
        let y_in_lyrics = ((r.top + (LYRIC_TOP as i32 + 20)) as u16 as isize) << 16;
        let x_mid = (r.left + 100) as u16 as isize;
        procedure(hwnd, 0x020A, wheel_down, y_in_lyrics | x_mid);
        assert_eq!(s.active_tab, TAB_MUSIC);
        assert!(s.lyric_manual_until.is_some());
        assert!(s.lyric_manual_target > 0.);

        // In header -> switches tab away from TAB_MUSIC.
        let y_in_header = ((r.top + 16) as u16 as isize) << 16;
        procedure(hwnd, 0x020A, wheel_down, y_in_header | x_mid);
        assert_eq!(s.active_tab, TAB_MUSIC + 1);

        SetWindowLongPtrW(hwnd, -21, 0);
        DestroyWindow(hwnd);
    }
}

#[test]
fn quick_add_spring_animates_snaps_on_reduced_motion_and_resets_on_leave() {
    let (go0, gdy0, fo0, fdy0) = quick_add_mix(0.);
    assert!((go0 - 1.).abs() < 1e-6 && gdy0 == 0. && fo0 == 0. && (fdy0 - 12.).abs() < 1e-6);
    let (go1, gdy1, fo1, fdy1) = quick_add_mix(1.);
    assert!(go1 == 0. && (gdy1 - 10.).abs() < 1e-6 && (fo1 - 1.).abs() < 1e-6 && fdy1 == 0.);
    // Out-of-range spring overshoot clamps cleanly.
    assert_eq!(quick_add_mix(-0.05), quick_add_mix(0.));
    assert_eq!(quick_add_mix(1.05), quick_add_mix(1.));
    // Mid-crossover avoids double-exposure.
    let (gom, _, fom, _) = quick_add_mix(0.35);
    assert!(gom < 0.2 && fom < 0.1);

    let mut s = create_test_state();
    s.smoke = true;
    s.expanded = true;
    s.active_tab = TAB_QUICK;
    s.quick_add_mode = true;

    assert!(s.advance(0.016));
    assert!(s.quick_add_t > 0. && s.quick_add_t < 1.);

    // Reduced motion snaps immediately with zero velocity.
    s.reduced_motion = true;
    s.advance(0.016);
    assert_eq!(s.quick_add_t, 1.);
    assert_eq!(s.quick_add_tv, 0.);

    // Committing keeps typed inputs intact while fading out, then clears once hidden.
    s.reduced_motion = false;
    s.quick_name_input = "Calc".into();
    s.quick_cmd_input = "calc".into();
    s.commit_quick_item();
    assert!(!s.quick_add_mode);
    s.advance(0.016);
    assert!(s.quick_add_t > 0.32);
    assert_eq!(s.quick_name_input, "Calc");
    assert_eq!(s.quick_cmd_input, "calc");
    for _ in 0..80 {
        s.advance(0.016);
    }
    assert_eq!(s.quick_add_t, 0.);
    assert!(s.quick_name_input.is_empty());
    assert!(s.quick_cmd_input.is_empty());

    // Leaving Quick Access or collapsing clears quick_add_mode and snaps quick_add_t to 0.
    s.quick_add_mode = true;
    s.quick_add_t = 1.;
    s.active_tab = TAB_MUSIC;
    s.advance(0.016);
    assert!(!s.quick_add_mode);
    assert_eq!(s.quick_add_t, 0.);
    assert_eq!(s.quick_add_tv, 0.);

    s.active_tab = TAB_QUICK;
    s.quick_add_mode = true;
    s.quick_add_t = 1.;
    s.expanded = false;
    s.advance(0.016);
    assert!(!s.quick_add_mode);
    assert_eq!(s.quick_add_t, 0.);
    assert_eq!(s.quick_add_tv, 0.);
}

#[test]
fn quick_browse_fills_long_path_auto_names_and_preserves_existing_name() {
    let mut s = create_test_state();
    s.active_tab = TAB_QUICK;
    assert_ne!(s.quick_hit(QUICK_BROWSE_X + 10., 210.), 6014);
    s.quick_add_mode = true;
    assert_eq!(s.quick_hit(QUICK_BROWSE_X + 10., 210.), 6014);

    let long_path = r"C:\Users\tester\AppData\Roaming\Microsoft\Windows\Start Menu\Programs\Discord Inc\VeryLongFolderName\Discord.lnk";
    assert!(long_path.len() > 100);
    s.apply_quick_browse_path(long_path);
    assert_eq!(s.quick_cmd_input, long_path);
    assert_eq!(s.input_editors[3].caret, long_path.len());
    assert_eq!(s.quick_name_input, "Discord");
    assert_eq!(s.input_editors[2].caret, "Discord".len());

    // Preserves existing custom name when picking another executable.
    s.quick_name_input = "My App".into();
    s.apply_quick_browse_path(r"C:\Program Files\Example\app.exe");
    assert_eq!(s.quick_cmd_input, r"C:\Program Files\Example\app.exe");
    assert_eq!(s.quick_name_input, "My App");

    // Whitespace-only or control-only paths are no-ops.
    s.apply_quick_browse_path("   ");
    assert_eq!(s.quick_cmd_input, r"C:\Program Files\Example\app.exe");
    assert_eq!(s.quick_name_input, "My App");

    // Whitespace-only name is treated as empty and replaced with the file stem.
    s.quick_name_input = "   ".into();
    s.apply_quick_browse_path(r"C:\Tools\Code.exe");
    assert_eq!(s.quick_cmd_input, r"C:\Tools\Code.exe");
    assert_eq!(s.quick_name_input, "Code");

    // Paths longer than QUICK_CMD_LIMIT cap cleanly at QUICK_CMD_LIMIT.
    let huge = format!(r"C:\{}\tool.exe", "a".repeat(600));
    s.apply_quick_browse_path(&huge);
    assert_eq!(s.quick_cmd_input.chars().count(), QUICK_CMD_LIMIT);
}

#[test]
fn modal_dialog_open_preserves_quick_add_mode_on_killfocus() {
    unsafe {
        let class = wide("STATIC");
        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            class.as_ptr(),
            0,
            0,
            0,
            QUICK_W as i32,
            QUICK_H as i32,
            null_mut(),
            null_mut(),
            GetModuleHandleW(std::ptr::null()),
            null_mut(),
        );
        assert!(!hwnd.is_null());

        let mut s = create_test_state();
        s.smoke = false;
        s.expanded = true;
        s.active_tab = TAB_QUICK;
        s.quick_add_mode = true;
        s.modal_dialog_open = true;
        SetWindowLongPtrW(hwnd, -21, &mut s as *mut State as isize);

        procedure(hwnd, 0x0008, 0, 0);
        assert!(s.quick_add_mode);
        assert!(s.expanded);

        procedure(hwnd, 0x2a3, 0, 0);
        assert!(s.quick_add_mode);
        assert!(s.expanded);

        // Smoke mode skips opening any real OS dialog on WM_QUICK_BROWSE.
        s.smoke = true;
        s.modal_dialog_open = false;
        procedure(hwnd, WM_QUICK_BROWSE, 0, 0);
        assert!(!s.modal_dialog_open);
        assert!(s.quick_add_mode);

        // Without modal_dialog_open, WM_KILLFOCUS closes quick_add_mode as usual.
        procedure(hwnd, 0x0008, 0, 0);
        assert!(!s.quick_add_mode);

        SetWindowLongPtrW(hwnd, -21, 0);
        DestroyWindow(hwnd);
    }
}

#[test]
fn quick_drag_drop_target_clamps_edge_overshoot_for_scrollable_grid() {
    // Edge scroll zone classification (cursor + card edge, unbounded vertical overshoot)
    assert_eq!(
        quick_drag_scroll_zone(100., 20., 0., 44.),
        Some((-1, QUICK_DRAG_SCROLL_FAST))
    );
    let (top_dir, top_int) = quick_drag_scroll_zone(100., 100., 86., 130.).unwrap();
    assert_eq!(top_dir, -1);
    assert!(top_int > QUICK_DRAG_SCROLL_FAST && top_int <= QUICK_DRAG_SCROLL_SLOW);
    // Card top touching top edge triggers scroll up even if cursor is below QUICK_DRAG_SCROLL_TOP_Y
    assert!(quick_drag_scroll_zone(100., 120., 82., 126.).is_some_and(|(d, _)| d == -1));
    // Neutral middle zone
    assert_eq!(quick_drag_scroll_zone(100., 160., 138., 182.), None);
    // Card bottom touching bottom edge triggers scroll down even if cursor is above QUICK_DRAG_SCROLL_BOT_Y
    assert!(quick_drag_scroll_zone(100., 202., 196., 240.).is_some_and(|(d, _)| d == 1));
    let (bot_dir, bot_int) = quick_drag_scroll_zone(100., 225., 205., 249.).unwrap();
    assert_eq!(bot_dir, 1);
    assert!(bot_int > QUICK_DRAG_SCROLL_FAST && bot_int <= QUICK_DRAG_SCROLL_SLOW);
    // Pulling far below the notch keeps scrolling at fast speed instead of stalling
    assert_eq!(
        quick_drag_scroll_zone(100., 500., 480., 524.),
        Some((1, QUICK_DRAG_SCROLL_FAST))
    );
    // Dragging far left/right outside horizontal tolerance stops auto-scroll
    assert_eq!(
        quick_drag_scroll_zone(-QUICK_DRAG_OVERSHOOT_X - 10., 225., 205., 249.),
        None
    );
    assert_eq!(
        quick_drag_scroll_zone(QUICK_W + QUICK_DRAG_OVERSHOOT_X + 10., 225., 205., 249.),
        None
    );

    // Scrollable list (10 items -> max_scroll = 2) clamps vertical & slight horizontal overshoot
    assert_eq!(quick_drag_drop_target(80., 265., 2, 10), Some(6));
    assert_eq!(quick_drag_drop_target(80., 500., 2, 10), Some(6));
    assert_eq!(quick_drag_drop_target(300., 265., 4, 10), Some(9));
    assert_eq!(quick_drag_drop_target(80., 20., 2, 10), Some(2));
    assert_eq!(quick_drag_drop_target(4., 265., 2, 10), Some(6));
    assert_eq!(quick_drag_drop_target(QUICK_W - 4., 265., 2, 10), Some(7));
    assert_eq!(
        quick_drag_drop_target(-QUICK_DRAG_OVERSHOOT_X - 10., 265., 2, 10),
        None
    );
    assert_eq!(
        quick_drag_drop_target(QUICK_W + QUICK_DRAG_OVERSHOOT_X + 10., 265., 2, 10),
        None
    );

    // Odd item counts (7 and 9 items -> partial last row with empty bottom-right slot)
    assert_eq!(quick_drag_drop_target(80., 265., 2, 7), Some(6));
    assert_eq!(quick_drag_drop_target(300., 265., 2, 7), Some(5));
    assert_eq!(quick_drag_drop_target(80., 265., 4, 9), Some(8));
    assert_eq!(quick_drag_drop_target(300., 265., 4, 9), Some(7));

    // Non-scrollable list (6 items -> max_scroll = 0) never accepts out-of-grid overshoot
    assert_eq!(quick_drag_drop_target(80., 265., 0, 6), None);
    assert_eq!(quick_drag_drop_target(80., 20., 0, 6), None);

    // Edge fade: actively dragged cards stay opaque at clamped bounds, while settling
    // off-screen cards fade to 0 before reaching the search bar or panel bottom.
    let bottom_row_y = QUICK_Y0 + (QUICK_ROWS - 1) as f64 * QUICK_ROW_STEP;
    let bottom_clip_y = QUICK_H - QUICK_CARD_H;
    assert_eq!(
        quick_card_edge_fade(QUICK_Y0 - 8., bottom_row_y, bottom_clip_y, true),
        1.0
    );
    assert_eq!(
        quick_card_edge_fade(70., bottom_row_y, bottom_clip_y, false),
        0.0
    );
    assert_eq!(
        quick_card_edge_fade(bottom_clip_y + 4., bottom_row_y, bottom_clip_y, false),
        0.0
    );
    assert_eq!(
        quick_card_edge_fade(QUICK_Y0, bottom_row_y, bottom_clip_y, false),
        1.0
    );
}

#[test]
fn quick_drag_autoscroll_steps_glues_card_and_updates_hover() {
    let mut s = create_test_state();
    s.active_tab = TAB_QUICK;
    s.tab_to = TAB_QUICK;
    s.panel_w = QUICK_W;
    s.panel_h = QUICK_H;
    s.expanded = true;
    while s.quick_items.len() < 10 {
        s.quick_items.push(tasks::QuickItem {
            name: format!("App {}", s.quick_items.len()),
            command: "notepad".into(),
        });
    }
    s.sync_quick_motion(true);

    let (x0, y0) = quick_card_pos(0);
    // Pre-threshold drag (active = false) never auto-scrolls.
    s.quick_drag = Some(QuickDrag {
        idx: 0,
        sx: x0 + 20.,
        sy: y0 + 20.,
        start_scroll_y: 0.,
        active: false,
    });
    s.quick_pointer = (x0 + 20., 225.);
    for _ in 0..20 {
        s.advance(0.05);
    }
    assert_eq!(s.quick_scroll, 0);
    assert_eq!(s.quick_drag_scroll_dir, 0);

    // Active drag in bottom zone dwells ~0.11s before stepping to row 1, then row 2.
    s.quick_drag = Some(QuickDrag {
        idx: 0,
        sx: x0 + 20.,
        sy: y0 + 20.,
        start_scroll_y: 0.,
        active: true,
    });
    s.quick_drag_hover = quick_drag_drop_target(x0 + 20., 225., 0, s.quick_items.len());
    assert_eq!(s.quick_drag_hover, Some(4));

    // First tick arms dwell; next 5 ticks (0.08s < 0.11s) must not scroll yet.
    for _ in 0..6 {
        s.advance(0.016);
    }
    assert_eq!(s.quick_scroll, 0);
    assert_eq!(s.quick_drag_scroll_dir, 1);

    // Passing 0.11s steps quick_scroll 0 -> 1 and updates hover to slot 6 (bottom-left of row 1..3).
    for _ in 0..3 {
        s.advance(0.016);
    }
    assert_eq!(s.quick_scroll, 1);
    assert_eq!(s.quick_drag_hover, Some(6));

    // Pulling far below the notch (y = 420) keeps scrolling cleanly to row 2 (max_scroll).
    s.quick_pointer = (x0 + 20., 420.);
    for _ in 0..10 {
        s.advance(0.016);
    }
    assert_eq!(s.quick_scroll, 2);
    assert_eq!(s.quick_drag_hover, Some(8));
    assert_eq!(s.quick_drag_scroll_dir, 0);

    // Dragged card's screen Y stays glued to pointer (clamped inside viewport) despite scroll=2.
    s.reduced_motion = true;
    s.advance(0.016);
    assert_eq!(s.quick_scroll_pos, 2.);
    let clamped_screen_y = s.quick_motion[0].y - s.quick_scroll_pos * QUICK_ROW_STEP;
    assert!((clamped_screen_y - (QUICK_H - QUICK_CARD_H - 2.)).abs() < 0.01);

    // Moving pointer to middle neutral zone tracks cursor 1:1 on screen despite scroll=2.
    s.quick_pointer = (x0 + 20., 160.);
    s.advance(0.016);
    assert_eq!(s.quick_drag_scroll_dir, 0);
    let mid_screen_y = s.quick_motion[0].y - s.quick_scroll_pos * QUICK_ROW_STEP;
    assert!((mid_screen_y - (y0 + (160. - (y0 + 20.)))).abs() < 0.01);

    // Dragging into top fast zone auto-scrolls back up from 2 -> 1 -> 0.
    s.reduced_motion = false;
    s.quick_pointer = (x0 + 20., 40.);
    for _ in 0..18 {
        s.advance(0.016);
    }
    assert_eq!(s.quick_scroll, 0);
    assert_eq!(s.quick_drag_scroll_dir, 0);
    assert_eq!(s.quick_drag_hover, Some(0));
}

#[test]
fn quick_drag_wheel_scrolls_and_cancel_messages_reset_autoscroll() {
    unsafe {
        let class = wide("STATIC");
        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            class.as_ptr(),
            0,
            0,
            0,
            QUICK_W as i32,
            QUICK_H as i32,
            null_mut(),
            null_mut(),
            GetModuleHandleW(std::ptr::null()),
            null_mut(),
        );
        assert!(!hwnd.is_null());

        let mut s = create_test_state();
        s.smoke = true;
        s.scale = 1.0;
        s.expanded = true;
        s.progress = 1.0;
        s.active_tab = TAB_QUICK;
        s.tab_from = TAB_QUICK;
        s.tab_to = TAB_QUICK;
        s.tab_t = 1.0;
        s.panel_w = QUICK_W;
        s.panel_h = QUICK_H;
        s.quick_items = (0..10)
            .map(|i| tasks::QuickItem {
                name: format!("App {i}"),
                command: "notepad".into(),
            })
            .collect();
        s.sync_quick_motion(true);
        assert!(s.usable());
        SetWindowLongPtrW(hwnd, -21, &mut s as *mut State as isize);

        let pack = |x: i16, y: i16| -> isize { ((y as u16 as isize) << 16) | (x as u16 as isize) };
        let mut r = Rect::default();
        GetWindowRect(hwnd, &mut r);
        let wheel_down = ((-120i16 as u16) as usize) << 16;
        let screen_l = (((r.top + 160) as u16 as isize) << 16) | ((r.left + 100) as u16 as isize);

        let (x0, y0) = quick_card_pos(0);
        // Pre-threshold press: vertical wheel is consumed without scrolling or switching tabs.
        procedure(hwnd, 0x201, 0, pack((x0 + 20.) as i16, (y0 + 20.) as i16));
        assert!(s.quick_drag.is_some_and(|d| !d.active && d.idx == 0));
        procedure(hwnd, 0x020A, wheel_down, screen_l);
        assert_eq!(s.quick_scroll, 0);
        assert_eq!(s.active_tab, TAB_QUICK);

        // Active drag + vertical wheel steps quick_scroll, updates hover, resets dwell, keeps tab.
        procedure(hwnd, 0x200, 0, pack((x0 + 20.) as i16, 225));
        assert!(s.quick_drag.is_some_and(|d| d.active));
        assert_eq!(s.quick_drag_hover, Some(4));
        s.quick_drag_scroll_dir = 1;
        s.quick_drag_scroll_t = 0.05;
        procedure(hwnd, 0x020A, wheel_down, screen_l);
        assert_eq!(s.quick_scroll, 1);
        assert_eq!(s.quick_drag_hover, Some(6));
        assert_eq!(s.quick_drag_scroll_dir, 0);
        assert_eq!(s.quick_drag_scroll_t, 0.);
        assert_eq!(s.active_tab, TAB_QUICK);

        // Horizontal wheel during drag is consumed without scrolling or switching tabs.
        procedure(hwnd, 0x020E, wheel_down, screen_l);
        assert_eq!(s.quick_scroll, 1);
        assert_eq!(s.active_tab, TAB_QUICK);

        // Escape cancels active drag, settles dragged item, and resets auto-scroll state.
        s.quick_drag_scroll_dir = 1;
        s.quick_drag_scroll_t = 0.1;
        procedure(hwnd, 0x100, 27, 0);
        assert!(s.quick_drag.is_none());
        assert_eq!(s.quick_settling, Some(0));
        assert!(s.quick_drag_hover.is_none());
        assert_eq!(s.quick_drag_scroll_dir, 0);
        assert_eq!(s.quick_drag_scroll_t, 0.);

        // Dragging while scrolled records start_scroll_y and reorders into scrolled overshoot slot.
        s.quick_scroll = 1;
        s.quick_scroll_pos = 1.;
        let moved_name = s.quick_items[2].name.clone();
        procedure(hwnd, 0x201, 0, pack((x0 + 20.) as i16, (y0 + 20.) as i16));
        let started = s.quick_drag.unwrap();
        assert_eq!(started.idx, 2);
        assert!((started.start_scroll_y - QUICK_ROW_STEP).abs() < 1e-6);
        procedure(hwnd, 0x200, 0, pack(300, 265));
        assert_eq!(s.quick_drag_hover, Some(7));
        procedure(hwnd, 0x202, 0, pack(300, 265));
        assert!(s.quick_drag.is_none());
        assert_eq!(s.quick_items[7].name, moved_name);
        assert_eq!(s.quick_settling, Some(7));

        // WM_CAPTURECHANGED cancels active drag and resets auto-scroll state.
        procedure(hwnd, 0x201, 0, pack((x0 + 20.) as i16, (y0 + 20.) as i16));
        procedure(hwnd, 0x200, 0, pack((x0 + 20.) as i16, 225));
        s.quick_drag_scroll_dir = -1;
        s.quick_drag_scroll_t = 0.1;
        procedure(hwnd, 0x215, 0, 0);
        assert!(s.quick_drag.is_none());
        assert_eq!(s.quick_settling, Some(2));
        assert!(s.quick_drag_hover.is_none());
        assert_eq!(s.quick_drag_scroll_dir, 0);
        assert_eq!(s.quick_drag_scroll_t, 0.);

        SetWindowLongPtrW(hwnd, -21, 0);
        DestroyWindow(hwnd);
    }
}

#[test]
fn hover_box_snaps_on_fresh_entry_glides_and_fades_cleanly() {
    let mut hb = HoverBox::default();
    // Fresh entry snaps position/size and starts fading in.
    assert!(hb.advance(Some((1, 40., 80., 20., 20.)), None, false, 0.016));
    assert_eq!((hb.x, hb.y, hb.w, hb.h), (40., 80., 20., 20.));
    assert_eq!(hb.last, 1);
    assert!(hb.a > 0. && hb.a < 1.);
    for _ in 0..40 {
        hb.advance(Some((1, 40., 80., 20., 20.)), None, false, 0.016);
    }
    assert!((hb.a - 1.).abs() < 0.01);

    // Moving to a second target glides x/y/w/h smoothly.
    hb.advance(Some((2, 100., 120., 40., 24.)), None, false, 0.016);
    hb.advance(Some((2, 100., 120., 40., 24.)), None, false, 0.016);
    assert!(hb.x > 40. && hb.x < 100.);
    assert!(hb.y > 80. && hb.y < 120.);
    assert!(hb.w > 20. && hb.w < 40.);
    assert_eq!(hb.last, 2);

    // Leaving fades alpha to 0 while honoring anchor, then clears last.
    for _ in 0..45 {
        hb.advance(None, Some((100., 120., 40., 24.)), false, 0.016);
    }
    assert_eq!(hb.a, 0.);
    assert_eq!(hb.last, -1);

    // Reduced motion snaps immediately.
    hb.advance(Some((3, 12., 18., 30., 22.)), None, true, 0.016);
    assert_eq!((hb.x, hb.y, hb.w, hb.h, hb.a), (12., 18., 30., 22., 1.));
    assert!(hb.reset());
    assert_eq!((hb.a, hb.last), (0., -1));
}

#[test]
fn pomo_music_and_calendar_month_animations_transition_cleanly() {
    // Calendar month mix is directional and non-overlapping at midpoint.
    let (out_o_start, out_dx_next, in_o_start, in_dx_next) = cal_month_mix(0.1, 1.);
    let (_, out_dx_prev, _, in_dx_prev) = cal_month_mix(0.1, -1.);
    assert!(out_o_start > 0.5 && in_o_start == 0.);
    assert!(out_dx_next < 0. && in_dx_next > 0.);
    assert!(out_dx_prev > 0. && in_dx_prev < 0.);
    let (out_o_end, _, in_o_end, in_dx_end) = cal_month_mix(1., 1.);
    assert_eq!((out_o_end, in_o_end, in_dx_end), (0., 1., 0.));

    let mut s = create_test_state();
    s.expanded = true;
    s.progress = 1.;

    // Pomodoro: segmented pill glide, phase color blend, stepper fade on Start, Start->Pause color.
    s.active_tab = TAB_POMO;
    s.pomo.select(tasks::Phase::Short);
    s.hover = 4010;
    s.advance(0.016);
    s.advance(0.016);
    assert!(s.pomo_anim.seg_pos > 0. && s.pomo_anim.seg_pos < 1.);
    assert!(s.pomo_anim.color_t > 0. && s.pomo_anim.color_t < 1.);
    assert!(s.pomo_anim.reset_hover > 0.);
    assert!(s.ui_animating);

    s.pomo.toggle(std::time::Instant::now());
    for _ in 0..45 {
        s.advance(0.016);
    }
    assert!((s.pomo_anim.seg_pos - 1.).abs() < 0.01);
    assert!((s.pomo_anim.color_t - 1.).abs() < 0.01);
    assert!(s.pomo_anim.step_t < 0.01);
    assert!((s.pomo_anim.run_t - 1.).abs() < 0.01);

    // Now Playing: transport hover/press, lyrics disc morph, volume/scrubber/Follow springs.
    s.active_tab = TAB_MUSIC;
    s.lyrics_on = true;
    s.hover = 0;
    s.pressed = 0;
    s.advance(0.016);
    s.advance(0.016);
    assert!(s.music_anim.btn_hover[0] > 0.);
    assert!(s.music_anim.btn_press[0] > 0.);
    assert!(s.music_anim.lyrics_btn_t > 0. && s.music_anim.lyrics_btn_t < 1.);
    s.hover = 7;
    s.advance(0.016);
    assert!(s.music_anim.vol_th_t > 0.);
    s.hover = 8;
    s.advance(0.016);
    assert!(s.music_anim.seek_th_t > 0.);
    s.hover = 9;
    s.advance(0.016);
    assert!(s.music_anim.follow_hover > 0.);

    // Calendar: next/prev month directional slide, gliding day hover, and agenda scroll spring.
    s.active_tab = TAB_CAL;
    s.hover = 5105;
    s.advance(0.016);
    assert!(s.cal_anim.day_hover.a > 0.);
    let prev_day_x = s.cal_anim.day_hover.x;
    s.hover = 5106;
    s.advance(0.016);
    assert!(s.cal_anim.day_hover.x > prev_day_x);

    s.calendar.next_month();
    s.advance(0.016);
    assert_eq!(s.cal_anim.month_dir, 1.);
    assert_eq!(s.cal_anim.from_month, (2026, 11));
    assert!(s.cal_anim.month_t > 0. && s.cal_anim.month_t < 1.);
    assert_eq!(s.cal_anim.day_hover.a, 0.);

    s.calendar.prev_month();
    s.advance(0.016);
    assert_eq!(s.cal_anim.month_dir, -1.);
    assert_eq!(s.cal_anim.from_month, (2026, 12));

    // Reduced motion snaps everything in one tick.
    s.reduced_motion = true;
    s.advance(0.016);
    assert_eq!(s.cal_anim.month_t, 1.);
    assert_eq!(s.music_anim.lyrics_btn_t, 1.);
}

#[test]
fn todo_shelf_quick_and_notif_animations_transition_cleanly() {
    let mut s = create_test_state();
    s.expanded = true;
    s.progress = 1.;

    // To-do: focus ring, checkbox toggle spring, length resync on add/delete, spring scroll.
    s.active_tab = TAB_TODO;
    for i in 0..6 {
        s.todos.push(tasks::Todo {
            text: format!("Task {i}"),
            done: false,
        });
    }
    s.todo_editing = true;
    s.todo_scroll = 2;
    s.hover = 2002;
    s.advance(0.016);
    assert_eq!(s.todo_anim.checks.len(), 6);
    assert!(s.todo_anim.focus_t > 0.);
    assert!(s.todo_anim.scroll_pos > 0. && s.todo_anim.scroll_pos < 2.);
    assert!(s.todo_anim.row_hover.a > 0.);

    s.todos[0].done = true;
    s.advance(0.016);
    assert!(s.todo_anim.checks[0].0 > 0. && s.todo_anim.checks[0].0 < 1.);
    s.todos.pop();
    s.advance(0.016);
    assert_eq!(s.todo_anim.checks.len(), 5);

    // WM_MOUSELEAVE while editing clears hover without collapsing the notch.
    unsafe {
        let class = wide("STATIC");
        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            class.as_ptr(),
            0,
            0,
            0,
            100,
            40,
            null_mut(),
            null_mut(),
            GetModuleHandleW(std::ptr::null()),
            null_mut(),
        );
        assert!(!hwnd.is_null());
        SetWindowLongPtrW(hwnd, -21, &mut s as *mut State as isize);
        procedure(hwnd, 0x2a3, 0, 0);
        assert!(s.expanded);
        assert_eq!(s.hover, -1);
        SetWindowLongPtrW(hwnd, -21, 0);
        DestroyWindow(hwnd);
    }

    // File Shelf: drop zone hover when empty, then horizontal scroll & folder transition.
    s.active_tab = TAB_SHELF;
    s.add_button_hover = true;
    s.advance(0.016);
    assert!(s.shelf_anim.drop_hover > 0.);
    for i in 0..6 {
        s.shelf_items
            .push(create_shelf_item(&format!("C:\\temp\\file_{i}.txt")));
    }
    s.shelf_scroll = 100.;
    s.shelf_hover = 1;
    s.advance(0.016);
    assert!(s.shelf_anim.scroll_pos > 0. && s.shelf_anim.scroll_pos < 100.);
    assert!(s.shelf_anim.card_hover.a > 0.);
    s.merge_items(1, 0);
    s.active_folder = Some(0);
    s.advance(0.016);
    assert!(s.shelf_anim.folder_t > 0. && s.shelf_anim.folder_t < 1.);

    // Quick Access: focus ring, form field focus glide, and card hover reset on drag.
    s.active_tab = TAB_QUICK;
    s.quick_editing = true;
    s.quick_add_mode = true;
    s.quick_add_field = 1;
    s.advance(0.016);
    assert!(s.quick_anim.focus_t > 0.);
    assert!(s.quick_anim.form_field_t > 0. && s.quick_anim.form_field_t < 1.);
    s.quick_add_mode = false;
    s.hover = 8000;
    s.advance(0.016);
    assert!(s.quick_anim.card_hover.a > 0.);

    // Notification Center: gliding card hover, isolated press_idx & del_idx, and clean reset.
    s.active_tab = TAB_NOTIF;
    for title in ["Hi", "Second"] {
        s.notif_history.push(notify::Notice {
            aumid: "App.Test".into(),
            app: "Test".into(),
            title: title.into(),
            body: "Body".into(),
            icon: None,
            picture: false,
            circle: false,
            arrival: 1,
        });
    }
    s.hover = 7000;
    s.advance(0.016);
    assert!(s.notif_anim.card_hover.a > 0.);
    assert!(s.notif_anim.del_hover_t > 0.);
    assert_eq!(s.notif_anim.del_idx, 0);

    // Press on card 0 and drag onto card 1: press_idx stays isolated to 0 and releases cleanly.
    s.pressed = 6000;
    s.hover = 6000;
    s.advance(0.016);
    assert_eq!(s.notif_anim.press_idx, 0);
    assert!(s.notif_anim.press_t > 0.);
    s.hover = 6001;
    s.advance(0.016);
    assert_eq!(s.notif_anim.press_idx, 0);
    assert!(s.notif_anim.reset_interaction());
    assert_eq!(s.notif_anim.press_idx, -1);
    assert_eq!(s.notif_anim.del_idx, -1);
    assert_eq!(s.notif_anim.card_hover.a, 0.);
    assert_eq!(s.notif_anim.card_reveal_t(0), 0.);
}

#[test]
fn notif_card_reveal_springs_independently_across_cards_and_close_button() {
    let mut s = create_test_state();
    s.expanded = true;
    s.progress = 1.;
    s.active_tab = TAB_NOTIF;
    for title in ["First", "Second"] {
        s.notif_history.push(notify::Notice {
            aumid: "App.Test".into(),
            app: "Test".into(),
            title: title.into(),
            body: "Body".into(),
            icon: None,
            picture: false,
            circle: false,
            arrival: 1,
        });
    }

    // Hovering card 0 lifts only card 0's reveal spring.
    s.hover = 6000;
    for _ in 0..8 {
        s.advance(0.016);
    }
    let r0_body = s.notif_anim.card_reveal_t(0);
    assert!(
        r0_body > 0.3,
        "expected card 0 reveal to rise, got {r0_body}"
    );
    assert_eq!(s.notif_anim.card_reveal_t(1), 0.);

    // Moving onto card 0's dismiss button keeps card 0 revealed without dipping.
    s.hover = 7000;
    for _ in 0..12 {
        s.advance(0.016);
    }
    let r0_close = s.notif_anim.card_reveal_t(0);
    assert!(
        r0_close >= r0_body && r0_close > 0.85,
        "expected card 0 reveal to stay high over close button, got {r0_close}"
    );

    // Moving straight to card 1 smoothly decays card 0 while revealing card 1 independently.
    s.hover = 6001;
    for _ in 0..4 {
        s.advance(0.016);
    }
    let r0_fade = s.notif_anim.card_reveal_t(0);
    let r1_rise = s.notif_anim.card_reveal_t(1);
    assert!(
        r0_fade > 0. && r0_fade < r0_close,
        "card 0 should fade out smoothly instead of snapping, got {r0_fade}"
    );
    assert!(
        r1_rise > 0. && r1_rise < 1.,
        "card 1 should fade in smoothly, got {r1_rise}"
    );

    // Pressing card 1's close button holds card 1 revealed even if hover leaves briefly.
    s.pressed = 7001;
    s.hover = -1;
    for _ in 0..10 {
        s.advance(0.016);
    }
    assert!(s.notif_anim.card_reveal_t(1) > 0.85);

    assert!(s.notif_anim.reset_interaction());
    assert_eq!(s.notif_anim.card_reveal_t(0), 0.);
    assert_eq!(s.notif_anim.card_reveal_t(1), 0.);
}

#[test]
fn animation_jitter_guards_lock_page_origin_symmetry_and_wake_dt() {
    // Waking from idle/ambient caps the first motion step to <= 1/60 s; active motion caps at 1/30 s.
    assert!((clamp_frame_dt(0.095, false) - (1.0 / 60.0)).abs() < 1e-9);
    assert!((clamp_frame_dt(0.006, false) - 0.006).abs() < 1e-9);
    assert!((clamp_frame_dt(0.080, true) - (1.0 / 30.0)).abs() < 1e-9);
    assert!((clamp_frame_dt(0.016, true) - 0.016).abs() < 1e-9);
    assert_eq!(clamp_frame_dt(-0.01, false), 0.0);

    // Symmetric window width matches screen parity while animating, and stays exact when settled
    // (critical for odd physical widths at 125% DPI such as NP_W = 460 * 1.25 = 575).
    for logical in [232.3, 301.2, 444.6, 445.4, 446.6, 459.1] {
        let w = symmetric_window_width(logical, 1.0, 1920, 556, true, false);
        assert_eq!(w & 1, 0, "expected even width on 1920px screen, got {w}");
    }
    assert_eq!(
        symmetric_window_width(NP_W, 1.25, 1920, 696, false, false),
        575
    );
    let bubble_w = symmetric_window_width(240.3, 1.0, 1920, 556, true, true);
    assert_eq!(bubble_w & 1, 0);
    assert!(bubble_w >= 241);

    // Screen-locked page origin keeps every text column at a 100% constant screen X across both
    // even and odd window widths at 100% and 125% DPI (zero 1 px horizontal text vibration).
    for (scale, screen_w) in [(1.0, 1920), (1.25, 1920), (1.5, 2560)] {
        let mut expected_screen_x = None;
        for w in 360..=460 {
            let win_x = (screen_w - w) / 2;
            let page_left = screen_locked_page_left(screen_w, win_x, NP_W, scale);
            let glyph_screen_x = win_x + ((page_left + 110.0) * scale).round() as i32;
            if let Some(exp) = expected_screen_x {
                assert_eq!(
                    glyph_screen_x, exp,
                    "glyph X drifted at scale={scale} w={w}: got {glyph_screen_x}, expected {exp}"
                );
            } else {
                expected_screen_x = Some(glyph_screen_x);
            }
        }
    }

    // Backdrop horizontal slice aligns window x=0 with the exact captured screen column.
    for bg_w in [556usize, 696] {
        for win_w in [140usize, 232, 445, 460] {
            let win_x = (1920 - win_w as i32) / 2;
            let cap_x0 = (1920 - bg_w as i32) / 2;
            let ox = backdrop_src_ox(1920, win_x, bg_w, win_w);
            assert_eq!(cap_x0 + ox as i32, win_x);
        }
    }

    // Playback clock (play_pos) must track true wall-clock elapsed time even across PACE_AMBIENT
    // (33 ms) and PACE_IDLE (100 ms) ticks where spring animation dt is clamped to <= 1/60 s.
    let mut s = create_test_state();
    s.media.playing = true;
    s.media.duration = 180;
    s.play_pos = 30.0;
    for _ in 0..300 {
        let raw_dt = 0.033;
        s.advance_with_clock(clamp_frame_dt(raw_dt, false), raw_dt);
    }
    for _ in 0..100 {
        let raw_dt = 0.100;
        s.advance_with_clock(clamp_frame_dt(raw_dt, false), raw_dt);
    }
    let expected_pos = 30.0 + 300.0 * 0.033 + 100.0 * 0.100;
    assert!(
        (s.play_pos - expected_pos).abs() < 1e-6,
        "play_pos drifted behind wall clock: got {}, expected {}",
        s.play_pos,
        expected_pos
    );
}

#[test]
fn volume_control_snaps_when_hidden_and_fades_smoothly_when_visible() {
    let mut s = create_test_state();
    s.active_tab = TAB_MUSIC;

    // When cached volume is ready before the panel starts revealing, vol_vis_t snaps to 1.0
    // so the slider opens in lockstep with transport controls rather than lagging behind.
    s.expanded = true;
    s.progress = 0.0;
    s.vol_level = 0.7;
    s.advance(0.016);
    assert_eq!(s.music_anim.vol_vis_t, 1.0);
    assert!((s.music_anim.vol_display_level - 0.7).abs() < 1e-6);

    // Cold start while already open: volume arriving mid-open springs smoothly from 0 -> 1.
    let mut s2 = create_test_state();
    s2.active_tab = TAB_MUSIC;
    s2.expanded = true;
    s2.progress = 1.0;
    s2.vol_level = -1.0;
    s2.advance(0.016);
    assert_eq!(s2.music_anim.vol_vis_t, 0.0);

    s2.vol_level = 0.65;
    s2.vol_muted = false;
    s2.advance(0.016);
    assert!(
        s2.music_anim.vol_vis_t > 0.0 && s2.music_anim.vol_vis_t < 1.0,
        "volume should fade in smoothly instead of popping, got {}",
        s2.music_anim.vol_vis_t
    );
    for _ in 0..40 {
        s2.advance(0.016);
    }
    assert!(s2.music_anim.vol_vis_t > 0.99);

    // Losing the audio session while open fades out smoothly while preserving display level.
    s2.vol_level = -1.0;
    s2.advance(0.016);
    assert!(s2.music_anim.vol_vis_t > 0.0 && s2.music_anim.vol_vis_t < 1.0);
    assert!((s2.music_anim.vol_display_level - 0.65).abs() < 1e-6);
}

#[test]
fn blend_mask_alpha_into_fades_over_non_black_without_darkening() {
    // Non-black custom theme backdrop (BGR in memory: R=0x40, G=0x70, B=0xa0).
    let bg = 0xff40_70a0u32;
    let mut pixels = vec![bg; 4 * 4];
    let mask = [255u8; 4];
    let rect = Rect {
        left: 1,
        top: 1,
        right: 3,
        bottom: 3,
    };
    let clip = Rect {
        left: 0,
        top: 0,
        right: 4,
        bottom: 4,
    };
    unsafe {
        blend_mask_alpha_into(pixels.as_mut_ptr(), 4, 4, &mask, 2, rect, clip, WHITE, 0.25);
    }
    let px = pixels[1 * 4 + 1];
    assert_eq!(px >> 24, 0xff);
    let (r, g, b) = ((px >> 16) & 0xff, (px >> 8) & 0xff, px & 0xff);
    // True alpha blending white at 25% over a colored background must brighten every channel,
    // never darken it toward black (as scaling RGB by 0.25 would).
    assert!(r > 0x40 && r < 0xff);
    assert!(g > 0x70 && g < 0xff);
    assert!(b > 0xa0 && b < 0xff);
    // Pixels outside rect remain untouched.
    assert_eq!(pixels[0], bg);
}

#[test]
fn header_hover_pill_glides_morphs_width_and_reacts_per_item() {
    for tab in 0..TAB_COUNT {
        assert_eq!(header_hover_slot(tab as i32), Some(tab));
    }
    assert_eq!(header_hover_slot(10), Some(HEADER_HOVER_CLEAR));
    assert_eq!(header_hover_slot(HEADER_SETTINGS), Some(HEADER_HOVER_GEAR));
    assert_eq!(header_hover_slot(-1), None);
    assert_eq!(header_hover_slot(12), None);

    let mut s = create_test_state();
    s.expanded = true;
    s.progress = 1.0;
    s.active_tab = TAB_MUSIC;
    s.tab_from = TAB_MUSIC;
    s.tab_to = TAB_MUSIC;
    s.tab_t = 1.0;
    s.panel_w = NP_W;
    s.shelf_items.push(create_shelf_item("C:\\temp\\a.txt"));

    // Fresh entry snaps x/w immediately to target and fades alpha + per-item hover in.
    let (cal_x, cal_w) = s.tab_x(TAB_CAL);
    s.tab_hover = TAB_CAL as i32;
    s.advance(0.016);
    assert!((s.header_hover_x - cal_x).abs() < 1e-6);
    assert!((s.header_hover_w - cal_w).abs() < 1e-6);
    assert!(s.header_hover_a > 0. && s.header_hover_a < 1.);
    assert!(s.header_item_t[TAB_CAL] > 0.);
    assert!(s.header_hover_moving);

    for _ in 0..40 {
        s.advance(0.016);
    }
    assert!((s.header_hover_a - 1.).abs() < 0.01);
    assert!((s.header_item_t[TAB_CAL] - 1.).abs() < 0.01);
    assert!(!s.header_hover_moving);

    // Sweeping to Shelf (wider due to item count badge) glides x and morphs width smoothly.
    let (shelf_x, shelf_w) = s.tab_x(TAB_SHELF);
    assert!(shelf_w > cal_w);
    s.tab_hover = TAB_SHELF as i32;
    s.advance(0.016);
    s.advance(0.016);
    assert!(s.header_hover_x > cal_x && s.header_hover_x < shelf_x);
    assert!(s.header_hover_w > cal_w && s.header_hover_w < shelf_w);
    assert!(s.header_item_t[TAB_CAL] < 1.);
    assert!(s.header_item_t[TAB_SHELF] > 0.);
    for _ in 0..45 {
        s.advance(0.016);
    }
    assert!((s.header_hover_x - shelf_x).abs() < 0.05);
    assert!((s.header_hover_w - shelf_w).abs() < 0.05);
    assert!(s.header_item_t[TAB_CAL] < 0.01);
    assert!((s.header_item_t[TAB_SHELF] - 1.).abs() < 0.01);

    // Gliding to Gear and Clear (and handling Clear disappearing while hovered).
    s.tab_hover = HEADER_SETTINGS;
    for _ in 0..45 {
        s.advance(0.016);
    }
    let (gx, gw) = gear_rect(s.panel_w_now());
    assert!((s.header_hover_x - gx).abs() < 0.05);
    assert!((s.header_hover_w - gw).abs() < 0.05);
    assert!((s.header_item_t[HEADER_HOVER_GEAR] - 1.).abs() < 0.01);

    s.active_tab = TAB_SHELF;
    s.tab_from = TAB_SHELF;
    s.tab_to = TAB_SHELF;
    s.panel_w = EXP_W;
    s.tab_hover = 10;
    for _ in 0..45 {
        s.advance(0.016);
    }
    let (cx, cw) = clear_rect(EXP_W, TAB_SHELF);
    assert!((s.header_hover_x - cx).abs() < 0.05);
    assert!((s.header_hover_w - cw).abs() < 0.05);
    assert!((s.header_item_t[HEADER_HOVER_CLEAR] - 1.).abs() < 0.01);

    // Removing the last shelf item hides Clear; hover pill fades out cleanly in place.
    s.shelf_items.clear();
    for _ in 0..45 {
        s.advance(0.016);
    }
    assert!(s.header_hover_a < 0.01);
    assert!(s.header_item_t[HEADER_HOVER_CLEAR] < 0.01);
    assert_eq!(s.header_hover_last, -1);

    // Leaving header fades out cleanly; collapsing notch immediately resets hover state.
    s.tab_hover = TAB_QUICK as i32;
    for _ in 0..10 {
        s.advance(0.016);
    }
    assert!(s.header_hover_a > 0.2);
    s.expanded = false;
    s.progress = 0.;
    s.advance(0.016);
    assert_eq!(s.header_hover_a, 0.);
    assert_eq!(s.header_hover_last, -1);
    assert!(s.header_item_t.iter().all(|&t| t == 0.));
    assert!(!s.header_hover_moving);

    // Reduced motion snaps all hover springs in a single tick.
    s.expanded = true;
    s.progress = 1.;
    s.reduced_motion = true;
    s.tab_hover = TAB_NOTIF as i32;
    s.advance(0.016);
    let (nx, nw) = s.tab_x(TAB_NOTIF);
    assert_eq!(s.header_hover_x, nx);
    assert_eq!(s.header_hover_w, nw);
    assert_eq!(s.header_hover_a, 1.);
    assert_eq!(s.header_item_t[TAB_NOTIF], 1.);
    assert_eq!(s.header_hover_va, 0.);

    // Right-aligned hover pill rides with panel_w_now() shrink instead of lagging outside right edge.
    s.reduced_motion = false;
    s.active_tab = TAB_SHELF;
    s.tab_from = TAB_SHELF;
    s.tab_to = TAB_SHELF;
    s.panel_w = EXP_W;
    s.tab_hover = HEADER_SETTINGS;
    for _ in 0..45 {
        s.advance(0.016);
    }
    assert!((s.header_hover_x - gear_rect(s.panel_w_now()).0).abs() < 0.05);
    s.active_tab = TAB_NOTIF;
    s.tab_hover = -1;
    for _ in 0..5 {
        s.advance(0.016);
        let cur_gear_x = gear_rect(s.panel_w_now()).0;
        assert!((s.header_hover_x - cur_gear_x).abs() < 0.5);
    }

    // WM_MOUSELEAVE while editing clears tab_hover without collapsing the notch.
    unsafe {
        let class = wide("STATIC");
        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            class.as_ptr(),
            0,
            0,
            0,
            100,
            40,
            null_mut(),
            null_mut(),
            GetModuleHandleW(std::ptr::null()),
            null_mut(),
        );
        assert!(!hwnd.is_null());
        s.expanded = true;
        s.todo_editing = true;
        s.tab_hover = TAB_CAL as i32;
        SetWindowLongPtrW(hwnd, -21, &mut s as *mut State as isize);
        procedure(hwnd, 0x2a3, 0, 0);
        assert!(s.expanded);
        assert_eq!(s.tab_hover, -1);
        SetWindowLongPtrW(hwnd, -21, 0);
        DestroyWindow(hwnd);
    }
}

#[test]
fn fullscreen_mode_classifies_exclusive_borderless_maximized_and_secondary_monitors() {
    const WS_CAPTION: u32 = 0x00C0_0000;
    const WS_EX_TOPMOST: u32 = 0x0000_0008;
    let full = Rect {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1080,
    };
    let base = |rect: Rect, style: u32, ex_style: u32, quns: u32| ForegroundInfo {
        quns,
        is_own: false,
        is_desktop_or_shell: false,
        visible_and_unminimized: true,
        rect,
        screen_w: 1920,
        screen_h: 1080,
        style,
        ex_style,
    };

    // Normal desktop window.
    assert_eq!(
        classify_fullscreen_mode(&base(
            Rect {
                left: 100,
                top: 100,
                right: 1100,
                bottom: 800,
            },
            WS_CAPTION,
            0,
            5,
        )),
        FullscreenMode::None
    );
    // Normal maximized window with taskbar visible.
    assert_eq!(
        classify_fullscreen_mode(&base(
            Rect {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1040,
            },
            WS_CAPTION,
            0,
            5,
        )),
        FullscreenMode::None
    );
    // Maximized app covering full monitor with auto-hide taskbar still has WS_CAPTION.
    assert_eq!(
        classify_fullscreen_mode(&base(full, WS_CAPTION, 0, 5)),
        FullscreenMode::None
    );
    // Exclusive Direct3D fullscreen (16:9 native).
    assert_eq!(
        classify_fullscreen_mode(&base(full, 0, 0, 3)),
        FullscreenMode::Exclusive
    );
    // Exclusive Direct3D fullscreen at 4:3 stretched resolution (e.g. Valorant 1280x960).
    assert_eq!(
        classify_fullscreen_mode(&base(
            Rect {
                left: 0,
                top: 0,
                right: 1280,
                bottom: 960,
            },
            0,
            0,
            3,
        )),
        FullscreenMode::Exclusive
    );
    // DXGI / FSO borderless topmost fullscreen (QUNS_BUSY = 2, !WS_CAPTION, WS_EX_TOPMOST).
    assert_eq!(
        classify_fullscreen_mode(&base(full, 0, WS_EX_TOPMOST, 2)),
        FullscreenMode::Exclusive
    );
    // Windowed Fullscreen game (borderless, non-topmost).
    assert_eq!(
        classify_fullscreen_mode(&base(full, 0, 0, 5)),
        FullscreenMode::Borderless
    );
    assert_eq!(
        classify_fullscreen_mode(&base(full, 0, 0, 2)),
        FullscreenMode::Borderless
    );
    // Presentation mode covering primary display.
    assert_eq!(
        classify_fullscreen_mode(&base(full, WS_CAPTION, 0, 4)),
        FullscreenMode::Borderless
    );
    // Fullscreen game on secondary monitor (right or left of primary) stays None.
    assert_eq!(
        classify_fullscreen_mode(&base(
            Rect {
                left: 1920,
                top: 0,
                right: 3840,
                bottom: 1080,
            },
            0,
            WS_EX_TOPMOST,
            3,
        )),
        FullscreenMode::None
    );
    assert_eq!(
        classify_fullscreen_mode(&base(
            Rect {
                left: -1920,
                top: 0,
                right: 0,
                bottom: 1080,
            },
            0,
            0,
            3,
        )),
        FullscreenMode::None
    );
    // Desktop / shell classes, own window, minimized/cloaked, and degenerate rects stay None.
    assert!(is_desktop_or_shell_class("Progman"));
    assert!(is_desktop_or_shell_class("WorkerW"));
    assert!(is_desktop_or_shell_class("Shell_TrayWnd"));
    assert!(is_desktop_or_shell_class("Shell_SecondaryTrayWnd"));
    assert!(!is_desktop_or_shell_class("UnrealWindow"));

    let mut shell = base(full, 0, WS_EX_TOPMOST, 3);
    shell.is_desktop_or_shell = true;
    assert_eq!(classify_fullscreen_mode(&shell), FullscreenMode::None);

    let mut own = base(full, 0, WS_EX_TOPMOST, 3);
    own.is_own = true;
    assert_eq!(classify_fullscreen_mode(&own), FullscreenMode::None);

    let mut hidden = base(full, 0, WS_EX_TOPMOST, 3);
    hidden.visible_and_unminimized = false;
    assert_eq!(classify_fullscreen_mode(&hidden), FullscreenMode::None);

    assert_eq!(
        classify_fullscreen_mode(&base(Rect::default(), 0, 0, 3)),
        FullscreenMode::None
    );
}

#[test]
fn mouse_activate_never_steals_focus_and_fullscreen_mode_transitions_cleanly() {
    unsafe {
        let class = wide("STATIC");
        let hwnd = CreateWindowExW(
            0x0800_0000 | 0x80 | WS_EX_TOPMOST,
            class.as_ptr(),
            class.as_ptr(),
            0x8000_0000,
            0,
            0,
            COL_W as i32,
            COL_H as i32,
            null_mut(),
            null_mut(),
            GetModuleHandleW(std::ptr::null()),
            null_mut(),
        );
        assert!(!hwnd.is_null());
        ShowWindow(hwnd, 4);

        let mut s = create_test_state();
        s.smoke = false;
        s.settings.open_on_hover = true;
        s.settings.notifications = true;
        s.expanded = true;
        s.progress = 1.0;
        s.covered = true;
        s.notice_hover = true;
        s.quick_add_mode = true;
        s.todo_editing = true;
        s.hover = 3;
        SetWindowLongPtrW(hwnd, -21, &mut s as *mut State as isize);

        // WM_MOUSEACTIVATE (0x0021) must always return MA_NOACTIVATE (3).
        assert_eq!(procedure(hwnd, 0x0021, 0, 0), 3);

        // update_fullscreen skips polling while modal_dialog_open, menu_active, or smoke is active.
        let now = std::time::Instant::now();
        s.modal_dialog_open = true;
        s.update_fullscreen(hwnd, now);
        assert!(s.fullscreen_checked.is_none());
        s.modal_dialog_open = false;
        s.menu_active = true;
        s.update_fullscreen(hwnd, now);
        assert!(s.fullscreen_checked.is_none());
        s.menu_active = false;
        s.smoke = true;
        s.update_fullscreen(hwnd, now);
        assert!(s.fullscreen_checked.is_none());
        s.smoke = false;

        // None -> Borderless: collapses UI, clears covered/notice_hover, enables WS_EX_TRANSPARENT, stays visible.
        s.apply_fullscreen_mode(hwnd, FullscreenMode::Borderless);
        assert_eq!(s.fullscreen_mode, FullscreenMode::Borderless);
        assert!(!s.expanded);
        assert!(!s.covered);
        assert!(!s.notice_hover);
        assert!(!s.quick_add_mode);
        assert!(!s.todo_editing);
        assert_eq!(s.hover, -1);
        assert_ne!(GetWindowLongPtrW(hwnd, -20) as u32 & 0x20, 0);
        assert_ne!(IsWindowVisible(hwnd), 0);

        // Hover, header click-up, and OLE drag-enter must not expand while in Borderless HUD mode.
        procedure(hwnd, 0x200, 0, (10 << 16) | 10);
        assert!(!s.expanded);
        procedure(hwnd, 0x202, 0, (10 << 16) | 10);
        assert!(!s.expanded);
        procedure(hwnd, 0x8004, 0, 0);
        assert!(!s.expanded);

        // Borderless -> Exclusive: hides window, snaps progress/mini/notice, skips WM_PAINT body.
        let sample_notice = notify::Notice {
            aumid: "App.Test".into(),
            app: "TestApp".into(),
            title: "Ping".into(),
            body: "Hello".into(),
            icon: None,
            picture: false,
            circle: false,
            arrival: 1,
        };
        s.notice = Some(sample_notice.clone());
        s.notices.push_back(sample_notice.clone());
        s.mini_t = 0.5;
        s.progress = 0.8;
        s.apply_fullscreen_mode(hwnd, FullscreenMode::Exclusive);
        assert_eq!(s.fullscreen_mode, FullscreenMode::Exclusive);
        assert_eq!(s.progress, 0.);
        assert_eq!(s.mini_t, 0.);
        assert!(s.notice.is_none());
        assert!(s.notices.is_empty());
        assert_eq!(IsWindowVisible(hwnd), 0);
        // WM_PAINT must validate without invoking paint() (renderer is None in test state).
        assert_eq!(procedure(hwnd, 0x0f, 0, 0), 0);

        // Incoming notifications during Exclusive still log to Notification Center history, no popup.
        let (tx, rx) = std::sync::mpsc::channel();
        s.notify_rx = Some(rx);
        tx.send(sample_notice).unwrap();
        s.update_notices(hwnd, std::time::Instant::now());
        assert_eq!(s.notif_history.len(), 1);
        assert!(s.notif_unread);
        assert!(s.notice.is_none());
        assert!(s.notices.is_empty());

        // Exclusive -> Borderless: restores visibility with WS_EX_TRANSPARENT and WS_EX_TOPMOST active.
        s.apply_fullscreen_mode(hwnd, FullscreenMode::Borderless);
        assert_ne!(IsWindowVisible(hwnd), 0);
        assert_ne!(GetWindowLongPtrW(hwnd, -20) as u32 & WS_EX_TRANSPARENT, 0);
        assert_ne!(GetWindowLongPtrW(hwnd, -20) as u32 & WS_EX_TOPMOST, 0);

        // Borderless -> None: strips WS_EX_TRANSPARENT immediately, stays visible and topmost.
        s.apply_fullscreen_mode(hwnd, FullscreenMode::None);
        assert_eq!(GetWindowLongPtrW(hwnd, -20) as u32 & WS_EX_TRANSPARENT, 0);
        assert_ne!(GetWindowLongPtrW(hwnd, -20) as u32 & WS_EX_TOPMOST, 0);
        assert_ne!(IsWindowVisible(hwnd), 0);

        // None -> Exclusive -> None: hides and restores cleanly without click-through stuck.
        s.apply_fullscreen_mode(hwnd, FullscreenMode::Exclusive);
        assert_eq!(IsWindowVisible(hwnd), 0);
        s.apply_fullscreen_mode(hwnd, FullscreenMode::None);
        assert_ne!(IsWindowVisible(hwnd), 0);
        assert_eq!(GetWindowLongPtrW(hwnd, -20) as u32 & WS_EX_TRANSPARENT, 0);
        assert_ne!(GetWindowLongPtrW(hwnd, -20) as u32 & WS_EX_TOPMOST, 0);

        SetWindowLongPtrW(hwnd, -21, 0);
        DestroyWindow(hwnd);
    }
}

#[test]
fn ambient_visual_active_gates_paused_hidden_and_inactive_tabs() {
    // Playing music on the active Music page animates the waveform/scrubber.
    assert!(ambient_visual_active(
        true, TAB_MUSIC, true, false, 0., 0., false
    ));
    // Paused music never triggers ambient repaints, even on the Music page.
    assert!(!ambient_visual_active(
        true, TAB_MUSIC, false, false, 1., 0., false
    ));
    // Expanded non-Music tabs do not show the waveform, so they drop to PACE_IDLE once settled.
    for tab in [TAB_CAL, TAB_TODO, TAB_POMO, TAB_SHELF, TAB_QUICK, TAB_NOTIF] {
        assert!(!ambient_visual_active(
            true, tab, true, false, 1., 0., false
        ));
    }
    // Collapsed playing notch only needs ambient repaints while the waveform is visible.
    assert!(ambient_visual_active(
        false, TAB_MUSIC, true, false, 1., 0., false
    ));
    assert!(!ambient_visual_active(
        false, TAB_MUSIC, true, false, 0., 0., false
    ));
    assert!(!ambient_visual_active(
        false, TAB_MUSIC, true, false, 1., 1., false
    ));
    // Island Music side bubble keeps waveform at PACE_AMBIENT even while Pomodoro fills center pill.
    assert!(ambient_visual_active(
        false, TAB_POMO, true, false, 1., 1., true
    ));
    // Reduced motion disables continuous ambient repaints in all states.
    assert!(!ambient_visual_active(
        true, TAB_MUSIC, true, true, 1., 0., false
    ));
    assert!(!ambient_visual_active(
        false, TAB_MUSIC, true, true, 1., 0., true
    ));
}

#[test]
fn areas_bounding_box_computes_tight_union_and_skips_empty() {
    let empty = [
        Rect {
            left: 10,
            top: 0,
            right: 10,
            bottom: 20,
        },
        Rect {
            left: 5,
            top: 10,
            right: 2,
            bottom: 5,
        },
    ];
    assert!(areas_bounding_box(&empty).is_none());

    let rects = [
        Rect {
            left: 100,
            top: 0,
            right: 114,
            bottom: 36,
        },
        Rect {
            left: 200,
            top: 4,
            right: 214,
            bottom: 40,
        },
        Rect {
            left: 50,
            top: 10,
            right: 50,
            bottom: 20,
        },
    ];
    let bbox = areas_bounding_box(&rects).unwrap();
    assert_eq!(
        (bbox.left, bbox.top, bbox.right, bbox.bottom),
        (100, 0, 214, 40)
    );
}

#[test]
fn is_flat_subrect_judges_subrect_independently_and_exact_threshold() {
    // 20x10 pooled buffer: left 10x10 subrect is noisy, right 10x10 subrect is flat.
    let mut buf = vec![0x0020_2020u32; 20 * 10];
    for y in 0..10 {
        for x in 0..10 {
            buf[y * 20 + x] = if (x + y) % 2 == 0 {
                0x00f0_0000
            } else {
                0x0000_f000
            };
        }
    }
    assert!(!is_flat_subrect(&buf, 20, 0, 0, 10, 10));
    assert!(is_flat_subrect(&buf, 20, 10, 0, 10, 10));

    // Exact 97% threshold on 100 pixels (10x10): 3 outliers pass, 4 outliers fail.
    let mut exact = vec![0x0020_2020u32; 100];
    for p in exact.iter_mut().take(3) {
        *p = 0x00ff_ffff;
    }
    assert!(is_flat_subrect(&exact, 10, 0, 0, 10, 10));
    exact[3] = 0x00ff_ffff;
    assert!(!is_flat_subrect(&exact, 10, 0, 0, 10, 10));
}

#[test]
fn dim_custom_bg_scales_channels_and_preserves_full_opacity() {
    let base = vec![0xff64_c832u32, 0xffff_ff00u32];
    assert_eq!(dim_custom_bg(&base, 100), base);
    assert_eq!(dim_custom_bg(&base, 150), base);

    let half = dim_custom_bg(&base, 50);
    assert_eq!(half.len(), 2);
    // Opacity 50 -> a = 127; alpha stays 0xff and RGB halves smoothly.
    assert_eq!(half[0] >> 24, 0xff);
    assert_eq!((half[0] >> 16) & 255, 0x64 * 127 / 255);
    assert_eq!((half[0] >> 8) & 255, 0xc8 * 127 / 255);
    assert_eq!(half[0] & 255, 0x32 * 127 / 255);
    // Below 50 clamps to 50.
    assert_eq!(dim_custom_bg(&base, 10), half);
}

#[test]
fn custom_bg_cache_unload_and_redim_respects_disk_flag() {
    let mut s = create_test_state();
    let base = vec![0xff80_4020u32; 4];
    s.settings.bg_style = 4;
    s.settings.bg_opacity = 70;
    s.bg_custom_exists = true;
    s.bg_custom_base = Some((2, 2, base.clone()));
    s.redim_custom_bg();
    assert!(s.has_custom_image());
    assert_eq!(
        s.bg_custom_pixels.as_ref().map(|(_, _, v)| v.clone()),
        Some(dim_custom_bg(&base, 70))
    );

    // Switching away from Image frees cached RAM while remembering the disk file exists.
    s.unload_custom_bg_cache();
    assert!(s.bg_custom_base.is_none());
    assert!(s.bg_custom_pixels.is_none());
    assert!(s.has_custom_image());

    // Test-injected buffers without a backing file are preserved by unload_custom_bg_cache.
    s.bg_custom_exists = false;
    s.bg_custom_pixels = Some((2, 2, base));
    s.unload_custom_bg_cache();
    assert!(s.bg_custom_pixels.is_some());
}

#[test]
fn quick_icon_cache_disabled_never_blocks_or_allocates_worker() {
    let cache = QuickIconCache::disabled();
    assert!(matches!(
        cache.get_or_request("notepad.exe", 30),
        QuickIconLookup::Ready(None)
    ));
    assert!(!cache.poll_ready());
}

#[test]
fn crop_ink_box_tightly_bounds_nonzero_pixels_and_handles_blank() {
    let blank = vec![0u32; 16 * 8];
    let empty = crop_ink_box(&blank, 16, 10, 8, 5);
    assert_eq!(
        (empty.ink_x, empty.ink_y, empty.ink_w, empty.ink_h),
        (0, 0, 0, 0)
    );
    assert!(empty.bytes.is_empty());

    let mut buf = vec![0u32; 16 * 8];
    // Stride 16, logical region 10x8; ink only at (3,2) and (5,4).
    buf[2 * 16 + 3] = 0x0080_4020;
    buf[4 * 16 + 5] = 0x0010_ff30;
    // Outside logical width (col 12) must be ignored.
    buf[0 * 16 + 12] = 0x00ff_ffff;
    let cropped = crop_ink_box(&buf, 16, 10, 8, 7);
    assert_eq!(
        (cropped.ink_x, cropped.ink_y, cropped.ink_w, cropped.ink_h),
        (3, 2, 3, 3)
    );
    assert_eq!(cropped.bytes.len(), 9);
    assert_eq!(cropped.bytes[0], 0x80);
    assert_eq!(cropped.bytes[8], 0xff);
    assert_eq!(cropped.bytes[4], 0);
    assert_eq!(cropped.used, 7);
}

#[test]
fn text_cache_borrowed_lookup_and_lru_eviction() {
    let mut cache = TextCache::default();
    let text: Vec<u16> = "Hello".encode_utf16().collect();
    let key = TextKey {
        font: 1,
        flags: 0x8824,
        w: 100,
        h: 20,
        text: text.clone().into_boxed_slice(),
    };
    cache.total_bytes += 12;
    cache.masks.insert(
        key,
        TextMask {
            ink_x: 0,
            ink_y: 0,
            ink_w: 4,
            ink_h: 3,
            bytes: vec![255; 12],
            used: 10,
        },
    );
    let q = TextKeyRef {
        font: 1,
        flags: 0x8824,
        w: 100,
        h: 20,
        text: &text,
    };
    assert!(cache.masks.contains_key(&q as &dyn TextKeyLike));
    cache.masks.get_mut(&q as &dyn TextKeyLike).unwrap().used = 500;

    // Add an older entry and force stale eviction at tick 600.
    let old_text: Vec<u16> = "Old".encode_utf16().collect();
    cache.masks.insert(
        TextKey {
            font: 1,
            flags: 0x8824,
            w: 50,
            h: 20,
            text: old_text.into_boxed_slice(),
        },
        TextMask {
            ink_x: 0,
            ink_y: 0,
            ink_w: 2,
            ink_h: 2,
            bytes: vec![128; 4],
            used: 100,
        },
    );
    cache.total_bytes += 4;
    cache.evict_if_needed(TEXT_CACHE_MAX_BYTES, 600);
    // After stale pass (600-100 >= 300 drops "Old"), huge incoming still clears to stay in budget.
    assert!(cache.total_bytes <= TEXT_CACHE_MAX_BYTES);

    // Fresh vs stale retention when within budget after stale drop:
    let mut cache2 = TextCache::default();
    for i in 0..=TEXT_CACHE_MAX_ENTRIES {
        let t: Vec<u16> = format!("k{i}").encode_utf16().collect();
        cache2.masks.insert(
            TextKey {
                font: 1,
                flags: 0,
                w: 10,
                h: 10,
                text: t.into_boxed_slice(),
            },
            TextMask {
                ink_x: 0,
                ink_y: 0,
                ink_w: 2,
                ink_h: 2,
                bytes: vec![1; 4],
                used: i as u32,
            },
        );
        cache2.total_bytes += 4;
    }
    cache2.evict_if_needed(4, (TEXT_CACHE_MAX_ENTRIES + 10) as u32);
    // Newer entries survived LRU halving while oldest entries were evicted.
    assert!(cache2.masks.len() < TEXT_CACHE_MAX_ENTRIES);
    let newest: Vec<u16> = format!("k{TEXT_CACHE_MAX_ENTRIES}")
        .encode_utf16()
        .collect();
    let newest_q = TextKeyRef {
        font: 1,
        flags: 0,
        w: 10,
        h: 10,
        text: &newest,
    };
    assert!(cache2.masks.contains_key(&newest_q as &dyn TextKeyLike));
}

#[test]
fn frost_partial_tint_commutes_and_stays_opaque() {
    let (w, h) = (32, 32);
    let src = vec![0x00ff_ffffu32; w * h];
    let sharp_half = frost(&src, w, h, 0, (0, 0, 0), 128);
    assert!(sharp_half.iter().all(|&p| (p >> 24) == 0xff));
    let r_sharp = (sharp_half[0] >> 16) & 255;
    assert!((126..=128).contains(&r_sharp));

    let soft_half = frost(&src, w, h, 12, (20, 40, 60), 128);
    assert!(soft_half.iter().all(|&p| (p >> 24) == 0xff));
    let p = soft_half[16 * w + 16];
    let (r, g, b) = ((p >> 16) & 255, (p >> 8) & 255, p & 255);
    // Roughly 0.5 * 255 + 0.5 * (20, 40, 60) -> ~(137, 147, 157)
    assert!((134..=141).contains(&r));
    assert!((144..=151).contains(&g));
    assert!((154..=161).contains(&b));
}

#[test]
fn prune_stale_updates_and_orphaned_web_images_respects_age_and_refs() {
    let root = std::env::temp_dir().join(format!("wisp-cleanup-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let updates_dir = root.join("updates");
    let stage = updates_dir.join("v0.2.3-123-1000");
    let web_dir = root.join("web-images");
    std::fs::create_dir_all(&stage).unwrap();
    std::fs::create_dir_all(&web_dir).unwrap();
    std::fs::write(stage.join("wisp-update.json"), "{}").unwrap();
    let kept = web_dir.join("Kept-Image.png");
    let orphan = web_dir.join("orphan-image.png");
    std::fs::write(&kept, b"png").unwrap();
    std::fs::write(&orphan, b"png").unwrap();

    let shelf = vec![create_shelf_item(kept.to_str().unwrap())];
    let refs = collect_shelf_filenames(&shelf);
    assert!(refs.contains("kept-image.png"));

    // Recent files/dirs must NOT be deleted when max_age is 2 hours ahead of creation.
    let now = std::time::SystemTime::now();
    assert_eq!(
        prune_stale_updates_dir(&updates_dir, now, std::time::Duration::from_secs(7200)),
        0
    );
    assert_eq!(
        prune_orphaned_web_images(&web_dir, &refs, now, std::time::Duration::from_secs(7200)),
        0
    );
    assert!(stage.exists());
    assert!(orphan.exists());

    // Once older than max_age, stale staging dir and unreferenced image are pruned while kept stays.
    let future = now + std::time::Duration::from_secs(3600);
    let age = std::time::Duration::from_secs(1800);
    assert_eq!(prune_stale_updates_dir(&updates_dir, future, age), 1);
    assert_eq!(prune_orphaned_web_images(&web_dir, &refs, future, age), 1);
    assert!(!stage.exists());
    assert!(!orphan.exists());
    assert!(kept.exists());

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn shelf_dirty_flag_tracks_mutations() {
    let mut s = create_test_state();
    assert!(!s.shelf_dirty);
    s.shelf_items.push(create_shelf_item("a.txt"));
    s.shelf_items.push(create_shelf_item("b.txt"));
    s.merge_items(1, 0);
    assert!(s.shelf_dirty);
    s.shelf_dirty = false;
    s.remove_folder_child(0, 0);
    assert!(s.shelf_dirty);
}

#[test]
fn notch_layout_and_watchdog_keep_topmost_above_normal_windows() {
    // Pure Z-order policy: normal desktop re-asserts HWND_TOPMOST without activating;
    // Borderless/Exclusive and active modal dialogs/tray menus keep SWP_NOZORDER.
    assert_eq!(
        layout_zorder(FullscreenMode::None, false),
        (HWND_TOPMOST as Hwnd, SWP_NOACTIVATE)
    );
    assert_eq!(
        layout_zorder(FullscreenMode::None, true),
        (null_mut(), SWP_NOACTIVATE | SWP_NOZORDER)
    );
    assert_eq!(
        layout_zorder(FullscreenMode::Borderless, false),
        (null_mut(), SWP_NOACTIVATE | SWP_NOZORDER)
    );
    assert_eq!(
        layout_zorder(FullscreenMode::Exclusive, false),
        (null_mut(), SWP_NOACTIVATE | SWP_NOZORDER)
    );

    assert!(is_topmost_ignored_class("Shell_TrayWnd"));
    assert!(is_topmost_ignored_class("Windows.UI.Core.CoreWindow"));
    assert!(is_topmost_ignored_class("XamlExplorerHostIslandWindow"));
    assert!(!is_topmost_ignored_class("Chrome_WidgetWin_1"));
    assert!(!is_topmost_ignored_class("STATIC"));

    unsafe {
        let class = wide("STATIC");
        let normal_hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            class.as_ptr(),
            0x8000_0000,
            0,
            0,
            320,
            200,
            null_mut(),
            null_mut(),
            GetModuleHandleW(std::ptr::null()),
            null_mut(),
        );
        let notch_hwnd = CreateWindowExW(
            0x0800_0000 | 0x80 | WS_EX_TOPMOST,
            class.as_ptr(),
            class.as_ptr(),
            0x8000_0000,
            0,
            0,
            COL_W as i32,
            COL_H as i32,
            null_mut(),
            null_mut(),
            GetModuleHandleW(std::ptr::null()),
            null_mut(),
        );
        assert!(!normal_hwnd.is_null() && !notch_hwnd.is_null());
        ShowWindow(normal_hwnd, 4);
        ShowWindow(notch_hwnd, 4);
        ensure_topmost(notch_hwnd);

        let mut s = create_test_state();
        s.smoke = false;

        assert_ne!(GetWindowLongPtrW(notch_hwnd, -20) as u32 & WS_EX_TOPMOST, 0);
        assert!(topmost_blocker(notch_hwnd, null_mut()).is_null());

        // Demote the notch behind a normal non-topmost window.
        let demote = || {
            SetWindowPos(
                notch_hwnd,
                HWND_NOTOPMOST as Hwnd,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
            SetWindowPos(
                normal_hwnd,
                null_mut(),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        };

        demote();
        assert_eq!(GetWindowLongPtrW(notch_hwnd, -20) as u32 & WS_EX_TOPMOST, 0);
        assert!(!topmost_blocker(notch_hwnd, null_mut()).is_null());
        assert_ne!(topmost_blocker(notch_hwnd, normal_hwnd), normal_hwnd);

        // Normal desktop layout() re-asserts HWND_TOPMOST immediately without activating.
        s.fullscreen_mode = FullscreenMode::None;
        s.layout(notch_hwnd);
        assert_ne!(GetWindowLongPtrW(notch_hwnd, -20) as u32 & WS_EX_TOPMOST, 0);
        assert!(topmost_blocker(notch_hwnd, null_mut()).is_null());

        // Borderless mode layout() keeps SWP_NOZORDER so game swapchains are never poked.
        demote();
        s.fullscreen_mode = FullscreenMode::Borderless;
        s.layout(notch_hwnd);
        assert_eq!(GetWindowLongPtrW(notch_hwnd, -20) as u32 & WS_EX_TOPMOST, 0);

        // Active modal dialog or tray menu keeps SWP_NOZORDER so the notch won't cover them.
        s.fullscreen_mode = FullscreenMode::None;
        s.modal_dialog_open = true;
        s.layout(notch_hwnd);
        assert_eq!(GetWindowLongPtrW(notch_hwnd, -20) as u32 & WS_EX_TOPMOST, 0);
        s.modal_dialog_open = false;
        s.menu_active = true;
        s.layout(notch_hwnd);
        assert_eq!(GetWindowLongPtrW(notch_hwnd, -20) as u32 & WS_EX_TOPMOST, 0);
        s.menu_active = false;

        // Idle watchdog self-heals a demoted notch even without any resize/layout call.
        s.maintain_topmost(notch_hwnd);
        assert_ne!(GetWindowLongPtrW(notch_hwnd, -20) as u32 & WS_EX_TOPMOST, 0);
        assert!(topmost_blocker(notch_hwnd, null_mut()).is_null());
        assert!(s.topmost_blocked_by.is_null());

        DestroyWindow(notch_hwnd);
        DestroyWindow(normal_hwnd);
    }
}

#[test]
fn backdrop_capture_policy_and_translucent_pixel_math() {
    // Frost/Aura/Slate below 100% opacity always keep blur enabled (minimum 1 px, even if 0 is passed).
    assert!(needs_backdrop_capture(false, 0, 80, 16));
    assert!(needs_backdrop_capture(false, 1, 70, 1));
    assert!(needs_backdrop_capture(false, 2, 90, 30));
    assert!(needs_backdrop_capture(false, 0, 80, 0));
    assert!(needs_backdrop_capture(false, 1, 80, 0));
    assert!(needs_backdrop_capture(false, 2, 80, 0));
    assert!(!needs_backdrop_capture(false, 0, 100, 16));
    assert!(!needs_backdrop_capture(false, 3, 80, 16));
    assert!(!needs_backdrop_capture(false, 4, 80, 16));
    assert!(!needs_backdrop_capture(true, 0, 80, 16));
    assert!(needs_backdrop_capture(false, 5, 80, 0));
    assert!(!needs_backdrop_capture(false, 5, 100, 16));
    assert!(!needs_backdrop_capture(true, 5, 80, 16));
    assert_eq!(translucent_bg_pixel(style_rgb(5, 0), 80, 0.0), 0xff00_0000);
    // Liquid Glass applies to collapsed Classic Notch / Floating Island, toasts, and expanded
    // panels, fading down smoothly only when shrunk to the Minimal sliver (`mini_t -> 1`).
    assert_eq!(
        bg_theme_reveal(settings::BG_STYLE_LIQUID_GLASS, 0.0, 0.0, 0.0),
        1.0
    );
    assert_eq!(
        bg_theme_reveal(settings::BG_STYLE_LIQUID_GLASS, 0.0, 0.0, 1.0),
        0.0
    );
    assert_eq!(
        bg_theme_reveal(settings::BG_STYLE_LIQUID_GLASS, 0.0, 1.0, 1.0),
        1.0
    );
    assert_eq!(
        bg_theme_reveal(settings::BG_STYLE_LIQUID_GLASS, 0.4, 0.8, 1.0),
        0.8
    );
    assert_eq!(bg_theme_reveal(0, 0.0, 1.0, 0.0), 0.0);
    assert_eq!(bg_theme_reveal(3, 0.6, 1.0, 0.0), 0.6);
    assert_eq!(backdrop_capture_height(0.0, 1.0), DIB_H as usize);
    assert_eq!(backdrop_capture_height(0.1, 1.0), DIB_H as usize);
    assert_eq!(
        backdrop_capture_height(0.0, 1.25),
        (DIB_H * 1.25).ceil() as usize
    );
    assert_ne!(
        translucent_bg_pixel(style_rgb(5, 0), 80, 1.0) & 0x00ff_ffff,
        0
    );

    // Closed notch (progress = 0) stays opaque pure black; expanded notch is premultiplied.
    assert_eq!(translucent_bg_pixel((14, 15, 18), 80, 0.0), 0xff00_0000);
    let full = translucent_bg_pixel((26, 27, 30), 80, 1.0);
    let (fa, fr, fg, fb) = (
        (full >> 24) & 255,
        (full >> 16) & 255,
        (full >> 8) & 255,
        full & 255,
    );
    assert_eq!(fa, 204);
    assert!(fr <= fa && fg <= fa && fb <= fa);
    assert_eq!((fr, fg, fb), (21, 22, 24));
    let mid = translucent_bg_pixel((26, 27, 30), 70, 0.5);
    let ma = (mid >> 24) & 255;
    assert!(ma > 178 && ma < 255);

    // Adaptive backdrop pacing:
    // - Initial capture runs immediately, retrying at BACKDROP_IDLE_MS if no frame arrived yet.
    // - Resize springs pause captures so expand/collapse animations never contend with DWM.
    // - Active moving background captures at ~30 FPS (BACKDROP_ACTIVE_MS), non-resize UI motion
    //   probes at ~15 FPS (BACKDROP_MOTION_MS), and static idle probes at 4 Hz (BACKDROP_IDLE_MS).
    // - Parameter tweaks reuse the cached shot during resize or between intervals.
    assert_eq!(
        backdrop_capture_action(false, false, true, true, false, None),
        Some(true)
    );
    assert_eq!(
        backdrop_capture_action(false, false, true, true, false, Some(50)),
        None
    );
    assert_eq!(
        backdrop_capture_action(false, true, true, true, false, Some(50)),
        Some(true)
    );
    assert_eq!(
        backdrop_capture_action(true, false, true, true, true, Some(600)),
        None
    );
    assert_eq!(
        backdrop_capture_action(true, true, true, true, true, Some(600)),
        Some(false)
    );
    assert_eq!(
        backdrop_capture_action(
            true,
            false,
            false,
            false,
            true,
            Some(BACKDROP_ACTIVE_MS - 1)
        ),
        None
    );
    assert_eq!(
        backdrop_capture_action(true, false, false, false, true, Some(BACKDROP_ACTIVE_MS)),
        Some(true)
    );
    assert_eq!(
        backdrop_capture_action(
            true,
            false,
            false,
            true,
            false,
            Some(BACKDROP_MOTION_MS - 1)
        ),
        None
    );
    assert_eq!(
        backdrop_capture_action(true, false, false, true, false, Some(BACKDROP_MOTION_MS)),
        Some(true)
    );
    assert_eq!(
        backdrop_capture_action(true, false, false, false, false, Some(BACKDROP_IDLE_MS - 1)),
        None
    );
    assert_eq!(
        backdrop_capture_action(true, false, false, false, false, Some(BACKDROP_IDLE_MS)),
        Some(true)
    );
    assert_eq!(
        backdrop_capture_action(true, true, false, false, false, Some(100)),
        Some(false)
    );
    assert_eq!(
        backdrop_capture_action(true, true, false, false, false, Some(BACKDROP_IDLE_MS)),
        Some(true)
    );

    // frost_into matches frost() bit-for-bit and reuses buffer capacity across calls.
    let (fw, fh) = (32, 16);
    let src: Vec<u32> = (0..fw * fh)
        .map(|i| 0xff00_0000 | (((i * 7) as u32 & 255) << 16) | ((i as u32 & 255) << 8))
        .collect();
    let expected = frost(&src, fw, fh, 12, (14, 15, 18), 180);
    let (mut out, mut small, mut line, mut x_lut) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    frost_into(
        &src,
        fw,
        fh,
        12,
        (14, 15, 18),
        180,
        &mut out,
        &mut small,
        &mut line,
        &mut x_lut,
    );
    assert_eq!(out, expected);
    let ptr_before = out.as_ptr();
    let cap_before = out.capacity();
    frost_into(
        &src,
        fw,
        fh,
        12,
        (14, 15, 18),
        180,
        &mut out,
        &mut small,
        &mut line,
        &mut x_lut,
    );
    assert_eq!(out, expected);
    assert_eq!(out.as_ptr(), ptr_before);
    assert_eq!(out.capacity(), cap_before);

    // Failed screen capture clears stale backdrop samples so paint() falls back cleanly.
    let mut stale_shot = vec![0xff20_3040u32; 16];
    let mut stale_dims = (4, 4);
    let mut stale_y0 = 10;
    let mut stale_key = Some((4, 4, 16, (19, 20, 24), 178, true, 70));
    let published = std::sync::Mutex::new(Some(BackdropFrame {
        w: 4,
        h: 4,
        glass: vec![0xff11_1215; 16],
        rim_raw: Some(vec![0xff22_2429; 16]),
    }));
    assert!(clear_stale_backdrop(
        &mut stale_shot,
        &mut stale_dims,
        &mut stale_y0,
        &mut stale_key,
        &published,
    ));
    assert!(stale_shot.is_empty());
    assert_eq!(stale_dims, (0, 0));
    assert_eq!(stale_y0, i32::MIN);
    assert!(stale_key.is_none());
    assert!(published.lock().unwrap().is_none());
    // Calling again when already empty returns false (no redundant wake/repaint).
    assert!(!clear_stale_backdrop(
        &mut stale_shot,
        &mut stale_dims,
        &mut stale_y0,
        &mut stale_key,
        &published,
    ));
}

#[test]
fn island_top_y_and_backdrop_origin_invalidation() {
    let mut s = create_test_state();
    s.expanded = false;
    s.progress = 0.0;
    s.settings.notch_style = 0;
    s.island_t = 0.0;
    assert_eq!(s.top_y_now(), 0.0);

    // Switching Notch -> Island drives a smooth, subtly bouncy spring (overshoots > 1.0, then settles).
    s.settings.notch_style = 1;
    let mut max_island_t = 0.0_f64;
    for _ in 0..120 {
        s.advance(0.016);
        max_island_t = max_island_t.max(s.island_t);
    }
    assert!(
        max_island_t > 1.02 && max_island_t < 1.15,
        "expected gentle overshoot in Notch->Island spring, got max {max_island_t}"
    );
    assert!((s.island_t - 1.0).abs() < 0.01);
    assert!((s.top_y_now() - island::ISLAND_TOP_GAP).abs() < 0.1);

    s.mini_t = 1.0;
    assert_eq!(s.top_y_now(), island::ISLAND_MINI_TOP_GAP);
    s.progress = 1.0;
    assert!((s.top_y_now() - island::ISLAND_TOP_GAP).abs() < 0.1);

    // Reduced motion snaps Notch <-> Island immediately without overshoot.
    s.reduced_motion = true;
    s.settings.notch_style = 0;
    s.advance(0.016);
    assert_eq!(s.island_t, 0.0);
    assert_eq!(s.top_y_now(), 0.0);

    assert!(backdrop_capture_origin_changed(0, 10));
    assert!(!backdrop_capture_origin_changed(10, 10));
}

#[test]
fn notif_unread_marks_when_collapsed_even_if_last_tab_was_notif() {
    assert!(should_mark_notif_unread(false, TAB_NOTIF));
    assert!(should_mark_notif_unread(true, TAB_MUSIC));
    assert!(!should_mark_notif_unread(true, TAB_NOTIF));
}

#[test]
fn island_bubble_springs_promote_notif_from_left_to_right_without_duplicates() {
    let mut s = create_test_state();
    s.expanded = false;
    s.progress = 0.0;
    s.settings.notch_style = 1;
    s.island_t = 1.0;
    s.settings.collapsed_lyrics = true;
    s.lyrics_on = true;
    s.lyrics = sample_synced_lyrics(3);
    s.play_pos = 1.0;
    s.pomo.toggle(std::time::Instant::now());
    s.media.playing = true;
    s.notif_unread = true;
    s.notif_history.push(notify::Notice {
        aumid: String::new(),
        app: "Mail".into(),
        title: "Hello".into(),
        body: "World".into(),
        icon: None,
        picture: false,
        circle: false,
        arrival: 0,
    });
    for _ in 0..120 {
        s.advance(0.016);
    }
    // Synced lyrics active -> Lyrics takes priority in the center pill, Pomodoro moves to the right bubble.
    assert_eq!(s.bubble_r_kind, island::BubbleKind::Pomo);
    assert_eq!(s.bubble_l_kind, island::BubbleKind::Notif);
    assert!(s.bubble_r_t > 0.99);
    assert!(s.bubble_l_t > 0.99);
    assert!(s.pomo_center_t < 0.01);
    assert!(s.collapsed_lyrics_active());
    assert!(s.clyric_t > 0.99);

    // Clicking the Pomodoro bubble overrides to Pomodoro in the center pill and Music in the right bubble.
    s.island_center_override = island::IslandCenterOverride::PreferPomo;
    assert!(!s.collapsed_lyrics_active());
    for _ in 0..120 {
        s.advance(0.016);
    }
    assert_eq!(s.bubble_r_kind, island::BubbleKind::Music);
    assert_eq!(s.bubble_l_kind, island::BubbleKind::Notif);
    assert!(s.pomo_center_t > 0.99);
    assert!(s.clyric_t < 0.01);

    // Clicking the Music bubble swaps Lyrics back into the center pill and Pomodoro into the right bubble.
    s.island_center_override = island::IslandCenterOverride::PreferMusic;
    assert!(s.collapsed_lyrics_active());
    for _ in 0..120 {
        s.advance(0.016);
    }
    assert_eq!(s.bubble_r_kind, island::BubbleKind::Pomo);
    assert!(s.pomo_center_t < 0.01);
    assert!(s.clyric_t > 0.99);

    // Stopping music resets override to Auto and promotes Notif cleanly from left to right with no duplicates.
    s.media.playing = false;
    for _ in 0..120 {
        s.advance(0.016);
        assert!(
            !(s.bubble_l_t > 0.01
                && s.bubble_r_t > 0.01
                && s.bubble_l_kind != island::BubbleKind::None
                && s.bubble_l_kind == s.bubble_r_kind),
            "duplicate bubble kind {:?} while left retracting ({:.3}) and right active ({:.3})",
            s.bubble_r_kind,
            s.bubble_l_t,
            s.bubble_r_t
        );
    }
    assert_eq!(s.island_center_override, island::IslandCenterOverride::Auto);
    assert_eq!(s.bubble_r_kind, island::BubbleKind::Notif);
    assert!(s.bubble_r_t > 0.99);
    assert!(s.bubble_l_t < 0.01);
    assert_eq!(s.bubble_l_kind, island::BubbleKind::None);

    // Wide synced lyrics spring smoothly down to ISLAND_BUBBLE_MAX_LYRIC_W (no 1-frame snap) when a bubble activates.
    let mut s2 = create_test_state();
    s2.expanded = false;
    s2.progress = 0.0;
    s2.settings.notch_style = 1;
    s2.island_t = 1.0;
    s2.settings.collapsed_lyrics = true;
    s2.lyrics_on = true;
    s2.media.playing = true;
    s2.play_progress = 1.0;
    s2.play_pos = 1.0;
    s2.clyric_t = 1.0;
    s2.lyrics = sample_synced_lyrics(3);
    s2.lyric_w_target = 600.0;
    s2.lyric_w = 600.0;
    let before_w = s2.col_base_w();
    s2.notif_unread = true;
    s2.notif_history.push(notify::Notice {
        aumid: String::new(),
        app: "Mail".into(),
        title: "Ping".into(),
        body: String::new(),
        icon: None,
        picture: false,
        circle: false,
        arrival: 0,
    });
    s2.advance(0.016);
    let after_one_frame = s2.col_base_w();
    assert!(
        (before_w - after_one_frame) < 40.0,
        "lyric width snapped in 1 frame: {before_w} -> {after_one_frame}"
    );
    for _ in 0..120 {
        s2.advance(0.016);
    }
    assert!(
        (s2.col_base_w() - island::ISLAND_BUBBLE_MAX_LYRIC_W).abs() < 1.5,
        "expected lyric width to settle at {}, got {}",
        island::ISLAND_BUBBLE_MAX_LYRIC_W,
        s2.col_base_w()
    );
}

#[test]
fn island_click_routing_and_click_only_bubble_hover() {
    let slots_pomo = island::resolve_island_slots(
        true,
        true,
        true,
        true,
        true,
        false,
        island::IslandCenterOverride::Auto,
    );
    let slots_music = island::resolve_island_slots(
        true,
        true,
        true,
        true,
        true,
        true,
        island::IslandCenterOverride::Auto,
    );
    assert!(island_hover_should_expand(false, island::IslandHit::Gap));
    assert!(island_hover_should_expand(
        true,
        island::IslandHit::MainPill
    ));
    assert!(!island_hover_should_expand(
        true,
        island::IslandHit::RightBubble(island::BubbleKind::Music)
    ));
    assert!(!island_hover_should_expand(
        true,
        island::IslandHit::RightBubble(island::BubbleKind::Pomo)
    ));
    assert!(!island_hover_should_expand(
        true,
        island::IslandHit::LeftBubble(island::BubbleKind::Notif)
    ));
    assert!(!island_hover_should_expand(true, island::IslandHit::Gap));

    assert_eq!(
        island_click_action(
            island::IslandHit::LeftBubble(island::BubbleKind::Notif),
            slots_pomo,
            TAB_CAL
        ),
        IslandClickAction::OpenTab(TAB_NOTIF)
    );
    assert_eq!(
        island_click_action(
            island::IslandHit::RightBubble(island::BubbleKind::Music),
            slots_pomo,
            TAB_CAL
        ),
        IslandClickAction::FocusMusic
    );
    assert_eq!(
        island_click_action(
            island::IslandHit::RightBubble(island::BubbleKind::Pomo),
            slots_music,
            TAB_CAL
        ),
        IslandClickAction::FocusPomo
    );
    assert_eq!(
        island_click_action(island::IslandHit::MainPill, slots_pomo, TAB_CAL),
        IslandClickAction::OpenTab(TAB_POMO)
    );
    assert_eq!(
        island_click_action(island::IslandHit::MainPill, slots_music, TAB_CAL),
        IslandClickAction::OpenTab(TAB_MUSIC)
    );
    assert_eq!(
        island_click_action(island::IslandHit::Gap, slots_pomo, TAB_CAL),
        IslandClickAction::None
    );
}

#[test]
fn blend_mask_alpha_into_preserves_premultiplied_translucent_destination() {
    // Premultiplied 80% dark tint background (alpha = 0xcc, R=11, G=12, B=14).
    let bg = 0xcc0b_0c0eu32;
    let mut pixels = vec![bg; 4 * 4];
    let mask = [0u8, 128, 255, 64];
    let rect = Rect {
        left: 1,
        top: 1,
        right: 3,
        bottom: 3,
    };
    let clip = Rect {
        left: 0,
        top: 0,
        right: 4,
        bottom: 4,
    };
    unsafe {
        blend_mask_alpha_into(pixels.as_mut_ptr(), 4, 4, &mask, 2, rect, clip, WHITE, 1.0);
    }
    // Zero-coverage and outside pixels keep exact translucent background alpha 0xcc.
    assert_eq!(pixels[0], bg);
    assert_eq!(pixels[1 * 4 + 1], bg);
    // Partial coverage raises alpha smoothly between 0xcc and 0xff.
    let half = pixels[1 * 4 + 2];
    let half_a = (half >> 24) & 255;
    assert!(half_a > 0xcc && half_a < 0xff);
    // Full coverage reaches opaque WHITE (rgb(245, 245, 247) -> 0xfff5_f5f7 in BGRA).
    assert_eq!(pixels[2 * 4 + 1], 0xfff5_f5f7);
    // Premultiplied invariant holds for every pixel.
    for &px in &pixels {
        let (a, r, g, b) = (
            (px >> 24) & 255,
            (px >> 16) & 255,
            (px >> 8) & 255,
            px & 255,
        );
        assert!(r <= a && g <= a && b <= a);
    }
}

#[test]
fn magnifier_grabber_header_layout_frame_copy_and_live_capture() {
    // MAGIMAGEHEADER must match x64 Windows magnification.h layout (40 bytes).
    assert_eq!(std::mem::size_of::<MagImageHeader>(), 40);

    // copy_mag_frame handles offset, padded stride, BGRA -> opaque 0xffRRGGBB, and edge clamping.
    // offset 4, 2 rows of stride 16
    let mut src = vec![0u8; 4 + 2 * 16];
    // Row 0: (B=0x10, G=0x20, R=0x30), (B=0x40, G=0x50, R=0x60)
    src[4..12].copy_from_slice(&[0x10, 0x20, 0x30, 0x00, 0x40, 0x50, 0x60, 0x80]);
    // Row 1: (B=0x70, G=0x80, R=0x90), (B=0xa0, G=0xb0, R=0xc0)
    src[20..28].copy_from_slice(&[0x70, 0x80, 0x90, 0xff, 0xa0, 0xb0, 0xc0, 0x01]);
    let mut dst = Vec::new();
    assert!(copy_mag_frame(&mut dst, 3, 3, &src, 2, 2, 16, 4));
    assert_eq!(dst.len(), 9);
    assert_eq!(dst[0], 0xff30_2010);
    assert_eq!(dst[1], 0xff60_5040);
    assert_eq!(dst[2], 0xff60_5040); // clamped right edge
    assert_eq!(dst[3], 0xff90_8070);
    assert_eq!(dst[4], 0xffc0_b0a0);
    assert_eq!(dst[5], 0xffc0_b0a0);
    assert_eq!(dst[6..9], dst[3..6]); // clamped bottom edge

    // Short buffers or invalid strides are rejected cleanly without panicking.
    assert!(!copy_mag_frame(&mut dst, 2, 2, &src[..10], 2, 2, 16, 4));
    assert!(!copy_mag_frame(&mut dst, 2, 2, &src, 2, 2, 4, 0));
    assert!(!copy_mag_frame(&mut dst, 0, 2, &src, 2, 2, 16, 0));

    // Live Windows exercise: creating a layered window and calling MagnifierGrabber::grab
    // must either return an exact w×h frame or gracefully return None without crashing.
    unsafe {
        let class = wide("STATIC");
        let hwnd = CreateWindowExW(
            0x0800_0000 | 0x80000 | 0x80,
            class.as_ptr(),
            class.as_ptr(),
            0x8000_0000,
            0,
            0,
            100,
            40,
            null_mut(),
            null_mut(),
            GetModuleHandleW(std::ptr::null()),
            null_mut(),
        );
        assert!(!hwnd.is_null());
        ShowWindow(hwnd, 4);

        let mut grabber = MagnifierGrabber::new();
        let area = Rect {
            left: 0,
            top: 0,
            right: 64,
            bottom: 32,
        };
        if let Some(frame) = grabber.grab(area, hwnd) {
            assert_eq!(frame.len(), 64 * 32);
            assert!(frame.iter().all(|&px| (px >> 24) == 0xff));
        }
        drop(grabber);
        DestroyWindow(hwnd);
    }
}

#[test]
fn minimal_toggle_immediate_cover_bypasses_cooldown_once() {
    let mut pending = false;
    let mut count = 0u8;
    let mut immediate = true;
    // Explicit user toggle ON bypasses the 3 s cooldown and 2-sample confirmation once.
    let next = apply_cover_observation(false, &mut pending, &mut count, &mut immediate, 0.05, true);
    assert!(next);
    assert!(!immediate);
    assert!(pending);
    assert_eq!(count, 0);

    // Subsequent background observation obeys cover_step hysteresis and does not flip immediately.
    let next2 =
        apply_cover_observation(true, &mut pending, &mut count, &mut immediate, 0.05, false);
    assert!(next2);

    let mut s = create_test_state();
    s.smoke = true; // prevent writing settings.txt on CI
    s.settings.minimal_when_covering = true;
    s.covered = true;
    s.cover_pending = true;
    s.cover_count = 2;
    s.cover_immediate = true;
    s.pace
        .store(PACE_IDLE, std::sync::atomic::Ordering::Relaxed);
    unsafe {
        s.change_setting(null_mut(), tray::item::MINIMAL);
    }
    assert!(!s.settings.minimal_when_covering);
    assert!(!s.covered);
    assert!(!s.cover_pending);
    assert_eq!(s.cover_count, 0);
    assert!(!s.cover_immediate);
    assert_eq!(
        s.pace.load(std::sync::atomic::Ordering::Relaxed),
        PACE_MOTION
    );

    s.cover_checked = Some(std::time::Instant::now());
    s.pace
        .store(PACE_IDLE, std::sync::atomic::Ordering::Relaxed);
    unsafe {
        s.change_setting(null_mut(), tray::item::MINIMAL);
    }
    assert!(s.settings.minimal_when_covering);
    assert!(s.cover_immediate);
    assert!(s.cover_checked.is_none());
    assert_eq!(
        s.pace.load(std::sync::atomic::Ordering::Relaxed),
        PACE_MOTION
    );
}

#[test]
fn minimal_hotkey_conflict_preserves_previous_registration_state() {
    let prev = Some(settings::DEFAULT_MINIMAL_HOTKEY);
    let alt = Some(settings::Hotkey {
        mods: settings::MOD_ALT,
        vk: b'N' as u32,
    });
    assert_eq!(apply_hotkey_update_result(prev, alt, true), (alt, true));
    assert_eq!(apply_hotkey_update_result(prev, alt, false), (prev, false));
    assert_eq!(apply_hotkey_update_result(prev, None, true), (None, true));

    let mut s = create_test_state();
    s.smoke = true;
    let before = s.settings.minimal_when_covering;
    assert!(!unsafe { s.handle_minimal_hotkey(null_mut()) });
    assert_eq!(s.settings.minimal_when_covering, before);

    // Non-smoke toggle flips minimal_when_covering, repaints open Settings, ignores modal/menu,
    // and never spawns a live notification reader during unit tests.
    s.smoke = false;
    s.settings.minimal_when_covering = true;
    s.settings_win.set_open_for_test(true);
    let _ = s.settings_win.take_dirty();
    s.menu_active = true;
    assert!(!unsafe { s.handle_minimal_hotkey(null_mut()) });
    assert!(s.settings.minimal_when_covering);
    s.menu_active = false;
    s.modal_dialog_open = true;
    assert!(!unsafe { s.handle_minimal_hotkey(null_mut()) });
    assert!(s.settings.minimal_when_covering);
    s.modal_dialog_open = false;

    assert!(unsafe { s.handle_minimal_hotkey(null_mut()) });
    assert!(s.settings.minimal_mode);
    assert!(s.settings.minimal_when_covering);
    assert!(s.is_minimal_active());
    assert!(s.settings_win.take_dirty());
    assert!(s.notify_rx.is_none());

    // Pressing hotkey again turns manual Minimal mode OFF without modifying Auto minimal mode,
    // and arms immediate cover re-evaluation so Auto minimal can take over without a 3 s stall.
    s.cover_checked = Some(std::time::Instant::now());
    assert!(unsafe { s.handle_minimal_hotkey(null_mut()) });
    assert!(!s.settings.minimal_mode);
    assert!(s.settings.minimal_when_covering);
    assert!(s.cover_immediate);
    assert!(s.cover_checked.is_none());
}

#[test]
fn auto_minimal_cover_helpers_avoid_island_bubbles_and_sticky_lyric_width() {
    // 1. Island side bubbles: left/right 14 px strips must sit strictly outside active bubbles
    //    so DWM BitBlt never self-captures Wisp's own circular side bubbles.
    let fp = Rect {
        left: 840,
        top: 10,
        right: 1080,
        bottom: 46,
    };
    let (l_no_b, r_no_b) = cover_strip_bounds(fp, 0, 0, 2, 14);
    assert_eq!((l_no_b.left, l_no_b.right), (824, 838));
    assert_eq!((r_no_b.left, r_no_b.right), (1082, 1096));

    // With a 44 px right bubble and 44 px left bubble (+ 4 px halo margin), strips clear bubbles.
    let (l_with_b, r_with_b) = cover_strip_bounds(fp, 48, 48, 2, 14);
    assert!(l_with_b.right <= fp.left - 48);
    assert!(r_with_b.left >= fp.right + 48);
    assert_eq!(l_with_b.right - l_with_b.left, 14);
    assert_eq!(r_with_b.right - r_with_b.left, 14);

    // 2. Sticky lyric width: keep widest footprint while active lyrics scroll, but drop back to
    //    col_base_w as soon as lyrics turn off so pausing music never traps Auto minimal mode.
    assert_eq!(effective_cover_width(520., 300., true), 520.);
    assert_eq!(effective_cover_width(232., 480., true), 480.);
    assert_eq!(effective_cover_width(520., 140., false), 140.);
    assert_eq!(effective_cover_width(520., 232., false), 232.);

    // 3. Manual minimal mode drives mini_target = 1.0 even when covered == false and hides
    //    Island side bubbles, while Exclusive fullscreen still yields false.
    let mut s = create_test_state();
    s.expanded = false;
    s.covered = false;
    s.settings.minimal_mode = true;
    s.fullscreen_mode = FullscreenMode::None;
    assert!(s.is_minimal_active());
    s.fullscreen_mode = FullscreenMode::Borderless;
    assert!(s.is_minimal_active());
    s.fullscreen_mode = FullscreenMode::Exclusive;
    assert!(!s.is_minimal_active());
}

#[test]
fn auto_minimal_asymmetric_island_centering_closing_guard_and_manual_handoff() {
    // 1. Asymmetric 1-bubble Island centering (common state: right bubble only, bl=0, br=1):
    //    `compute_island_geometry` produces total_w = 232 + 44 = 276, centered on 1920 -> [822, 1098].
    //    Real main pill shifts left to [822, 1054] and right bubble occupies [1062, 1098].
    //    Both `footprint` and sample strips must clear the real shifted window with zero overlap.
    let (fp_1b, has_1b) = cover_footprint_rect(1920, true, 232., 0., 1., 10, 36, 1.0);
    assert!(has_1b);
    assert_eq!(
        (fp_1b.left, fp_1b.right, fp_1b.top, fp_1b.bottom),
        (822, 1098, 10, 46)
    );
    let (l_1b, r_1b) = cover_strip_bounds(fp_1b, 4, 4, 2, 14);
    assert_eq!((l_1b.left, l_1b.right), (802, 816));
    assert_eq!((r_1b.left, r_1b.right), (1104, 1118));
    assert!(
        l_1b.right < 822,
        "left strip must clear shifted-left main pill"
    );
    assert!(
        r_1b.left > 1098 && r_1b.left - 1098 <= 8,
        "right strip must clear bubble without blind spot"
    );

    // Symmetric 2-bubble Island (total_w = 232 + 88 = 320 -> [800, 1120]) and 0-bubble Island.
    let (fp_2b, has_2b) = cover_footprint_rect(1920, true, 232., 1., 1., 10, 36, 1.0);
    assert!(has_2b);
    assert_eq!((fp_2b.left, fp_2b.right), (800, 1120));
    let (fp_0b, has_0b) = cover_footprint_rect(1920, true, 232., 0., 0., 10, 36, 1.0);
    assert!(!has_0b);
    assert_eq!((fp_0b.left, fp_0b.right), (844, 1076));

    // Wide synced lyrics + bubble still honors DIB_W clamp, matching compute_island_geometry.
    let (fp_clamped, has_clamped) = cover_footprint_rect(1920, true, DIB_W, 0., 1., 10, 36, 1.0);
    assert!(has_clamped);
    assert_eq!(fp_clamped.right - fp_clamped.left, DIB_W as i32);

    // 2. Closing-panel & toast guard: never dispatch/apply cover checks while expanded,
    //    while the closing panel still exceeds the 2 pt outer strip gap, or during a toast.
    assert!(!cover_check_allowed(true, 0.0, false));
    assert!(!cover_check_allowed(false, 0.8, false));
    assert!(!cover_check_allowed(false, 0.05, false));
    assert!(!cover_check_allowed(false, 0.01, false));
    assert!(!cover_check_allowed(false, 0.0, true));
    assert!(cover_check_allowed(false, 0.005, false));
    assert!(cover_check_allowed(false, 0.0, false));

    // 3. Manual Minimal OFF -> Auto Minimal ON handoff: provisionally seeds `covered = true`
    //    only when Auto minimal is enabled, collapsed cleanly as a sliver, not fullscreen,
    //    and a CoverWorker is present to resolve the immediate check (~5 ms) without bouncing open.
    assert!(should_seed_auto_cover_handoff(true, true, true, 1.0, true));
    assert!(!should_seed_auto_cover_handoff(
        false, true, true, 1.0, true
    ));
    assert!(!should_seed_auto_cover_handoff(
        true, false, true, 1.0, true
    ));
    assert!(!should_seed_auto_cover_handoff(
        true, true, false, 1.0, true
    ));
    assert!(!should_seed_auto_cover_handoff(true, true, true, 0.2, true));
    assert!(!should_seed_auto_cover_handoff(
        true, true, true, 1.0, false
    ));

    let mut s = create_test_state();
    s.smoke = false;
    s.settings.minimal_mode = true;
    s.settings.minimal_when_covering = true;
    s.fullscreen_mode = FullscreenMode::None;
    s.expanded = false;
    s.progress = 0.0;
    s.mini_t = 1.0;
    s.covered = false;
    let (tx, _job_rx) = std::sync::mpsc::channel();
    let (_res_tx, rx) = std::sync::mpsc::channel();
    s.cover_worker = Some(CoverWorker { tx, rx });

    unsafe {
        s.change_setting(null_mut(), tray::item::MINIMAL_MANUAL);
    }
    assert!(!s.settings.minimal_mode);
    assert!(
        s.covered,
        "sliver should stay held until immediate cover check completes"
    );
    assert!(s.is_minimal_active());
    assert!(s.cover_immediate);
    assert!(s.cover_checked.is_none());

    // If the immediate check sees a clear screen 5 ms later, it opens right away.
    let next = apply_cover_observation(
        s.covered,
        &mut s.cover_pending,
        &mut s.cover_count,
        &mut s.cover_immediate,
        0.005,
        false,
    );
    assert!(!next);
    assert!(!s.cover_immediate);
}

#[test]
fn single_instance_policy_skips_smoke_and_helper_modes() {
    assert!(should_enforce_single_instance(["wisp.exe"]));
    assert!(should_enforce_single_instance([
        "wisp.exe",
        "--update-health",
        r"C:\tmp\started.ok",
    ]));
    assert!(!should_enforce_single_instance([
        "wisp.exe",
        "--smoke-test"
    ]));
    assert!(!should_enforce_single_instance([
        "wisp.exe",
        "--apply-update",
        "stage",
        "target",
        "1234",
    ]));
}

#[test]
fn second_instance_activate_respects_fullscreen_and_existing_expansion() {
    let now = std::time::Instant::now();
    let mut s = create_test_state();
    s.pace
        .store(PACE_IDLE, std::sync::atomic::Ordering::Relaxed);

    for mode in [FullscreenMode::Exclusive, FullscreenMode::Borderless] {
        s.fullscreen_mode = mode;
        s.expanded = false;
        s.alert_until = None;
        assert!(!unsafe { s.handle_second_instance_activate(null_mut(), now) });
        assert!(!s.expanded);
        assert!(s.alert_until.is_none());
    }

    // Modal file dialogs and open tray menus must not be covered by a second-launch activation.
    s.fullscreen_mode = FullscreenMode::None;
    for (modal, menu) in [(true, false), (false, true)] {
        s.modal_dialog_open = modal;
        s.menu_active = menu;
        s.expanded = false;
        s.alert_until = None;
        assert!(!unsafe { s.handle_second_instance_activate(null_mut(), now) });
        assert!(!s.expanded);
        assert!(s.alert_until.is_none());
    }
    s.modal_dialog_open = false;
    s.menu_active = false;

    // Collapsed on normal desktop (even while covered/minimal): opens and sets 3 s auto-close.
    s.fullscreen_mode = FullscreenMode::None;
    s.expanded = false;
    s.covered = true;
    s.mini_t = 1.;
    s.alert_until = None;
    s.pace
        .store(PACE_IDLE, std::sync::atomic::Ordering::Relaxed);
    assert!(unsafe { s.handle_second_instance_activate(null_mut(), now) });
    assert!(s.expanded);
    assert_eq!(s.alert_until, Some(now + std::time::Duration::from_secs(3)));
    assert_eq!(
        s.pace.load(std::sync::atomic::Ordering::Relaxed),
        PACE_MOTION
    );

    // Already manually expanded: stays open without arming an auto-collapse timer.
    s.expanded = true;
    s.alert_until = None;
    assert!(unsafe { s.handle_second_instance_activate(null_mut(), now) });
    assert!(s.expanded);
    assert!(s.alert_until.is_none());

    // Already expanded with a longer alert (e.g., Pomodoro 5 s): preserves the longer alert.
    let longer = now + std::time::Duration::from_secs(5);
    s.expanded = true;
    s.alert_until = Some(longer);
    assert!(unsafe { s.handle_second_instance_activate(null_mut(), now) });
    assert_eq!(s.alert_until, Some(longer));
}
