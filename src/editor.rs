use crate::{
    App, SquirrelPackStatus, art,
    model::{
        Design, Garland, Lights, Look, MAX_STRAND_POINTS, Ornament, OrnamentKind, Reminder,
        ReminderScreen, SavedDesign, Silhouette, SquirrelMode, Stand, Strand, TREE_RATIO, Theme,
        Topper, wide,
    },
    platform::{
        Surface, button_checked, control_text, font, monitor_for, monitors, point_from, scale,
        set_checked, set_window_long_ptr,
    },
    register,
    snow::Snowfall,
    squirrel::Reward,
    support, with_app,
};
use chrono::Local;
use image::{Rgba, RgbaImage};
use std::{
    cell::Cell,
    io,
    mem::size_of,
    ptr::{null, null_mut},
    rc::Rc,
    time::Instant,
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{
        Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute},
        Gdi::*,
    },
    UI::{
        Controls::{Dialogs::*, *},
        Input::KeyboardAndMouse::*,
        Shell::{DefSubclassProc, SetWindowSubclass},
        WindowsAndMessaging::*,
    },
};

const CLASS: &str = "Elochka.Settings";
const DESIGN_PAGE: u8 = 1;
const OFFICE_PAGE: u8 = 2;
const LOOKS_PAGE: u8 = 3;
const TOYS_PAGE: u8 = 4;
const LIGHT_PANE: u8 = 5;
const TOY_PANE: u8 = 6;
const SCENE_PANE: u8 = 7;
const STRAND_PANE: u8 = 8;
const GLASS_PAGE: u8 = 9;
const TOY_CATALOG: u8 = 10;
const TEXTURE_PAGE: u8 = 11;
const COASTAL_PAGE: u8 = 12;
const QUICK_PAGE: u8 = 13;
const TREE_PAGES: u8 = 14;
const QUICK_LIBRARY: u8 = 15;
const REWARD_PAGE: u8 = 16;
const REWARD_CATEGORY: usize = 4;
const PREVIEW_TIMER: usize = 11;
const GALLERY_DRAG: u32 = WM_APP + 18;
const LOOK_NAVIGATE: u32 = WM_APP + 19;
const TRACK_GET: u32 = WM_USER;
const TRACK_SET: u32 = WM_USER + 5;
const TRACK_RANGE: u32 = WM_USER + 6;
const SHOW_DESIGN: u32 = 100;
const SHOW_OFFICE: u32 = 101;
const STATUS: u32 = 102;
const CLOSE: u32 = 103;
const THEME: u32 = 110;
const SAVED: u32 = 112;
const NAME: u32 = 113;
const SAVE_SET: u32 = 114;
const ANGLE: u32 = 115;
const TOY_SIZE: u32 = 116;
const REMOVE: u32 = 117;
const TOPPER: u32 = 118;
const LIGHTS: u32 = 119;
const BRIGHTNESS: u32 = 120;
const HALO: u32 = 121;
const DECEMBER: u32 = 122;
const PLAQUE: u32 = 123;
const DETAIL: u32 = 124;
const MONITOR: u32 = 125;
const SPEED: u32 = 126;
const SNOW: u32 = 127;
const CUSTOM_COLOR: u32 = 128;
const DAYLIGHT: u32 = 129;
const ENABLE: u32 = 130;
const FULL: u32 = 131;
const SOUND: u32 = 132;
const STARTUP: u32 = 133;
const APPLY: u32 = 134;
const TEST_REMINDER: u32 = 135;
const REMINDER_LIST: u32 = 136;
const REMINDER_ADD: u32 = 137;
const REMINDER_REMOVE: u32 = 138;
const REMINDER_LUNCH: u32 = 139;
const DAY: u32 = 140;
const TIME: u32 = 150;
const LABEL: u32 = 160;
const SHOW_LOOKS: u32 = 170;
const SHOW_TOYS: u32 = 171;
const SHOW_LIGHTS: u32 = 172;
const SHOW_TOY: u32 = 173;
const ZOOM: u32 = 174;
const UNDO: u32 = 175;
const DUPLICATE: u32 = 176;
const BEHIND: u32 = 177;
const PLAY: u32 = 178;
const BRIGHTNESS_VALUE: u32 = 179;
const HALO_VALUE: u32 = 180;
const SPEED_VALUE: u32 = 181;
const ANGLE_VALUE: u32 = 182;
const SIZE_VALUE: u32 = 183;
const ITEM_TITLE: u32 = 184;
const DARK_SETTINGS: u32 = 185;
const SHOW_QUICK: u32 = 186;
const MOVE_TREE: u32 = 187;
const HOUR_HIDE: u32 = 188;
const QUICK_SNOW: u32 = 189;
const SAVED_QUICK: u32 = 190;
const LOOK_SCROLL: u32 = 191;
const DESKTOP_HELP: u32 = 192;
const QUICK_EDIT: u32 = 193;
const TOY_EMPTY: u32 = 194;
const QUICK_SQUIRREL: u32 = 195;
const SUPPORT: u32 = 196;
const SUPPORT_NOTE: u32 = 197;
const LOOK_FIRST: u32 = 200;
const TOY_FIRST: u32 = 400;
const MODE_FIRST: u32 = 300;
const SHOW_SCENE: u32 = 250;
const SHOW_STRANDS: u32 = 251;
const TOY_CATEGORY: u32 = 252;
const SHAPE: u32 = 253;
const STAND: u32 = 254;
const PRESENTS: u32 = 255;
const SNOW_DENSITY: u32 = 256;
const SNOW_VALUE: u32 = 257;
const REMINDER_SCREEN: u32 = 258;
const SQUIRREL: u32 = 259;
const FEED: u32 = 260;
const SQUIRREL_STATUS: u32 = 261;
const STRAND_SELECT: u32 = 262;
const STRAND_ADD: u32 = 263;
const STRAND_REMOVE: u32 = 264;
const STRAND_DENSITY: u32 = 265;
const STRAND_VALUE: u32 = 266;
const STRAND_COLOR: u32 = 267;
const STRAND_MODE: u32 = 268;
const STRAND_REDRAW: u32 = 269;
const STRAND_GUIDE: u32 = 270;
const STRAND_PLAY: u32 = 271;
const RESET_TOPPER: u32 = 272;
const DIM_NEEDLES: u32 = 273;
const SQUIRREL_REWARD: u32 = 274;
const SHOW_REWARDS: u32 = 275;
const REWARD_LIGHT: u32 = 278;
const PACK_STATUS: u32 = 279;
const PACK_PRIMARY: u32 = 280;
const PACK_FILE: u32 = 281;

const WINDOW_W: i32 = 1140;
const WINDOW_H: i32 = 748;
const LOOKS_VISIBLE: usize = 5;
const LOOK_TOP: i32 = 112;
const LOOK_STEP: i32 = 76;

fn installed_pack_hint(compatible: bool, mode: SquirrelMode) -> String {
    if !compatible {
        "Пак для классической ели".to_owned()
    } else if mode == SquirrelMode::Off {
        "Пак установлен. Включите белочку".to_owned()
    } else {
        format!("{} · Установлен", crate::long_visits::NAME)
    }
}

#[test]
fn installed_pack_points_to_the_missing_prerequisite() {
    assert_eq!(
        installed_pack_hint(true, SquirrelMode::Off),
        "Пак установлен. Включите белочку"
    );
    for mode in SquirrelMode::ALL {
        assert_eq!(installed_pack_hint(false, mode), "Пак для классической ели");
    }
    for mode in [SquirrelMode::Hover, SquirrelMode::Rare] {
        assert_eq!(
            installed_pack_hint(true, mode),
            "Лесные визиты · Установлен"
        );
    }
}

struct Palette {
    paper: u32,
    shelf: u32,
    field: u32,
    ink: u32,
    muted: u32,
    disabled: u32,
    line: u32,
    accent: u32,
    selected: u32,
    pressed: u32,
    primary: u32,
}

const LIGHT: Palette = Palette {
    paper: rgb(255, 249, 239),
    shelf: rgb(245, 235, 220),
    field: rgb(255, 253, 247),
    ink: rgb(48, 40, 30),
    muted: rgb(110, 90, 67),
    disabled: rgb(146, 134, 119),
    line: rgb(211, 192, 164),
    accent: rgb(161, 113, 55),
    selected: rgb(238, 219, 190),
    pressed: rgb(223, 201, 169),
    primary: rgb(59, 85, 67),
};

const DARK: Palette = Palette {
    paper: rgb(29, 32, 30),
    shelf: rgb(36, 40, 37),
    field: rgb(46, 50, 46),
    ink: rgb(246, 237, 220),
    muted: rgb(203, 190, 169),
    disabled: rgb(153, 148, 136),
    line: rgb(89, 87, 75),
    accent: rgb(218, 171, 106),
    selected: rgb(72, 62, 48),
    pressed: rgb(91, 77, 55),
    primary: rgb(59, 91, 69),
};

const fn rgb(red: u8, green: u8, blue: u8) -> u32 {
    red as u32 | (green as u32) << 8 | (blue as u32) << 16
}

#[derive(Clone, Copy)]
struct ChromeColors {
    palette: &'static Palette,
    paper: HBRUSH,
    shelf: HBRUSH,
    field: HBRUSH,
}

impl ChromeColors {
    fn new(palette: &'static Palette) -> Self {
        Self {
            palette,
            paper: unsafe { CreateSolidBrush(palette.paper) },
            shelf: unsafe { CreateSolidBrush(palette.shelf) },
            field: unsafe { CreateSolidBrush(palette.field) },
        }
    }

    fn release(self) {
        unsafe {
            DeleteObject(self.paper);
            DeleteObject(self.shelf);
            DeleteObject(self.field);
        }
    }
}

// Native controls can ask for colors synchronously while the editor is processing an input event.
struct WindowChrome {
    colors: Cell<ChromeColors>,
    page: Cell<u8>,
    dpi: Cell<u32>,
}

impl Drop for WindowChrome {
    fn drop(&mut self) {
        self.colors.get().release();
    }
}

struct Control {
    id: u32,
    window: HWND,
    page: u8,
    checkbox: bool,
    bounds: [i32; 4],
    combo: bool,
}

struct Snapshot {
    theme: Theme,
    designs: [Design; 2],
}

pub struct Editor {
    pub window: HWND,
    instance: HINSTANCE,
    font: HFONT,
    small_font: HFONT,
    heading: HFONT,
    chrome: Rc<WindowChrome>,
    dpi: u32,
    page: u8,
    controls: Vec<Control>,
    preview: Option<Surface>,
    preview_base: Option<art::TreeArt>,
    preview_clock: (Option<String>, u32),
    reward_phase: Option<usize>,
    preview_frame: Option<RgbaImage>,
    stage: Option<Surface>,
    board_frame: Option<Surface>,
    look_thumbs: Vec<Option<Surface>>,
    toy_thumbs: [Vec<Option<Surface>>; 2],
    firefly_thumb: Option<Surface>,
    support_thumb: Option<Surface>,
    selected_look: Option<Look>,
    look_scroll: usize,
    look_wheel: i32,
    has_saved: Cell<bool>,
    gallery: u8,
    pane: u8,
    daylight: bool,
    actual_zoom: bool,
    active_ornament: Option<usize>,
    dragging: bool,
    drag_changed: bool,
    topper_grab: Option<[f32; 2]>,
    gallery_drag: Option<OrnamentKind>,
    gallery_preview: Option<(f32, f32)>,
    preview_snow: Snowfall,
    preview_started: Option<Instant>,
    preview_timer_ms: Option<u32>,
    history: Vec<Snapshot>,
    range_drag: Option<u32>,
    displays: Vec<String>,
    reminder_displays: Vec<String>,
    reminders: Vec<Reminder>,
    active_reminder: Option<usize>,
    strand_index: usize,
    listed_strands: Option<usize>,
    drawing_strand: bool,
    replacing_strand: bool,
    strand_points: Vec<[f32; 2]>,
}

pub fn register_window(instance: HINSTANCE, icon: HICON) -> io::Result<()> {
    register(instance, CLASS, Some(procedure), icon, null_mut())
}

fn fitted_dpi(area: RECT, frame_width: i32, frame_height: i32, requested: u32) -> u32 {
    let fit = (((area.bottom - area.top - frame_height - 12) * 96 / WINDOW_H)
        .min((area.right - area.left - frame_width - 12) * 96 / WINDOW_W))
    .max(1) as u32;
    requested.clamp(1, fit)
}

#[test]
fn editor_fits_small_and_offset_displays_at_high_dpi() {
    for (width, height, dpi) in [(1366, 728, 144), (1920, 1040, 144), (3840, 2100, 192)] {
        let area = RECT {
            left: -width,
            top: 24,
            right: 0,
            bottom: height + 24,
        };
        let fit = fitted_dpi(area, 16, 40, dpi);
        assert!(scale(WINDOW_W, fit) + 16 <= width);
        assert!(scale(WINDOW_H, fit) + 40 <= height);
        assert!(fit <= dpi);
        if width == 3840 {
            assert_eq!(fit, 192);
        }
    }
}

pub fn open(app: &mut App) {
    let monitor = monitor_for(&app.settings.monitor);
    let area = monitor.work;
    let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_CLIPCHILDREN;
    let ex_style = WS_EX_CONTROLPARENT | WS_EX_DLGMODALFRAME;
    let mut frame = RECT::default();
    unsafe { AdjustWindowRectEx(&mut frame, style, 0, ex_style) };
    let frame_width = frame.right - frame.left;
    let frame_height = frame.bottom - frame.top;
    let dpi = fitted_dpi(area, frame_width, frame_height, monitor.dpi);
    let (width, height) = (
        scale(WINDOW_W, dpi) + frame_width,
        scale(WINDOW_H, dpi) + frame_height,
    );
    let (x, y) = (
        area.left + (area.right - area.left - width) / 2,
        area.top + (area.bottom - area.top - height) / 2,
    );
    let window = unsafe {
        CreateWindowExW(
            ex_style,
            wide(CLASS).as_ptr(),
            wide("Настройки ёлочки").as_ptr(),
            style,
            x,
            y,
            width,
            height,
            null_mut(),
            null_mut(),
            app.instance,
            null(),
        )
    };
    if window.is_null() {
        return;
    }
    unsafe {
        InitCommonControlsEx(&INITCOMMONCONTROLSEX {
            dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_BAR_CLASSES,
        });
    }
    let palette = if app.settings.dark_settings {
        &DARK
    } else {
        &LIGHT
    };
    let chrome = Rc::new(WindowChrome {
        colors: Cell::new(ChromeColors::new(palette)),
        page: Cell::new(QUICK_PAGE),
        dpi: Cell::new(dpi),
    });
    unsafe {
        set_window_long_ptr(window, GWLP_USERDATA, Rc::as_ptr(&chrome) as isize);
    }
    let mut editor = Editor {
        window,
        dpi,
        instance: app.instance,
        font: font("Segoe UI", scale(14, dpi), false),
        small_font: font("Segoe UI", scale(12, dpi), false),
        heading: font("Georgia", scale(25, dpi), true),
        chrome,
        page: QUICK_PAGE,
        controls: Vec::new(),
        preview: None,
        preview_base: None,
        preview_clock: (None, 0),
        reward_phase: None,
        preview_frame: None,
        stage: None,
        board_frame: None,
        look_thumbs: Vec::new(),
        toy_thumbs: [Vec::new(), Vec::new()],
        firefly_thumb: None,
        support_thumb: None,
        selected_look: app.settings.current_builtin(),
        look_scroll: 0,
        look_wheel: 0,
        has_saved: Cell::new(false),
        gallery: TOYS_PAGE,
        pane: TOY_PANE,
        daylight: false,
        actual_zoom: false,
        active_ornament: None,
        dragging: false,
        drag_changed: false,
        topper_grab: None,
        gallery_drag: None,
        gallery_preview: None,
        preview_snow: Snowfall::default(),
        preview_started: None,
        preview_timer_ms: None,
        history: Vec::new(),
        range_drag: None,
        displays: Vec::new(),
        reminder_displays: Vec::new(),
        reminders: Vec::new(),
        active_reminder: None,
        strand_index: 0,
        listed_strands: None,
        drawing_strand: false,
        replacing_strand: false,
        strand_points: Vec::new(),
    };
    editor.layout(app);
    editor.apply_palette(app.settings.dark_settings);
    editor.make_thumbnails(&app.assets);
    editor.sync_design(app);
    editor.sync_office(app);
    if let Some(look) = editor.selected_look
        && let Some(index) = Look::ALL
            .iter()
            .position(|(candidate, _, _)| look == *candidate)
    {
        editor.look_scroll = index.saturating_sub(LOOKS_VISIBLE - 1);
    }
    editor.set_page(QUICK_PAGE);
    editor.refresh(app);
    unsafe {
        EnableWindow(editor.hwnd(UNDO), 0);
    }
    if let Some(message) = &app.settings_error {
        editor.status(message);
    }
    app.editor = Some(editor);
    unsafe {
        ShowWindow(window, SW_SHOWNORMAL);
        SetForegroundWindow(window);
    }
    if let Some(mut editor) = app.editor.take() {
        editor.sync_preview_timer(app);
        app.editor = Some(editor);
    }
}

impl Editor {
    // Relayout existing controls rather than reopening the editor: drafts,
    // undo history, selection and the scroll position belong to this window.
    fn change_dpi(&mut self, app: &App, requested: u32, suggested: RECT) {
        let center = POINT {
            x: suggested.left + (suggested.right - suggested.left) / 2,
            y: suggested.top + (suggested.bottom - suggested.top) / 2,
        };
        let Some(monitor) = crate::platform::Monitor::at(center) else {
            return;
        };
        let area = monitor.work;
        let mut client = RECT::default();
        unsafe {
            // Let Windows apply the new nonclient frame before measuring it.
            if SetWindowPos(
                self.window,
                null_mut(),
                suggested.left,
                suggested.top,
                suggested.right - suggested.left,
                suggested.bottom - suggested.top,
                SWP_NOZORDER | SWP_NOACTIVATE,
            ) == 0
                || GetClientRect(self.window, &mut client) == 0
            {
                return;
            }
        }
        let fw = (suggested.right - suggested.left - client.right).max(0);
        let fh = (suggested.bottom - suggested.top - client.bottom).max(0);
        let dpi = fitted_dpi(area, fw, fh, requested);
        let width = scale(WINDOW_W, dpi) + fw;
        let height = scale(WINDOW_H, dpi) + fh;
        let x = suggested
            .left
            .clamp(area.left, (area.right - width).max(area.left));
        let y = suggested
            .top
            .clamp(area.top, (area.bottom - height).max(area.top));
        unsafe {
            SetWindowPos(
                self.window,
                null_mut(),
                x,
                y,
                width,
                height,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
        if dpi != self.dpi {
            self.dpi = dpi;
            self.chrome.dpi.set(dpi);
            let old = [self.font, self.small_font, self.heading];
            self.font = font("Segoe UI", scale(14, dpi), false);
            self.small_font = font("Segoe UI", scale(12, dpi), false);
            self.heading = font("Georgia", scale(25, dpi), true);
            for control in &self.controls {
                let hwnd = control.window;
                let [x, y, w, h] = control.bounds.map(|value| scale(value, dpi));
                unsafe {
                    let heading = SendMessageW(hwnd, WM_GETFONT, 0, 0) as HFONT == old[2];
                    let face = if heading { self.heading } else { self.font };
                    SendMessageW(hwnd, WM_SETFONT, face as WPARAM, 0);
                    SetWindowPos(hwnd, null_mut(), x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
                    if control.combo {
                        self.combo_heights(hwnd);
                    }
                }
            }
            for face in old {
                unsafe {
                    DeleteObject(face);
                }
            }
            self.stage = None;
            self.board_frame = None;
            self.make_thumbnails(&app.assets);
            self.apply_palette(app.settings.dark_settings);
            self.update_look_gallery();
        }
        self.desktop_changed(app, true);
        self.redraw_tiles();
        unsafe {
            InvalidateRect(self.window, null(), 0);
        }
    }

    fn apply_palette(&mut self, dark: bool) {
        let palette = if dark { &DARK } else { &LIGHT };
        if !std::ptr::eq(self.chrome.colors.get().palette, palette) {
            self.chrome
                .colors
                .replace(ChromeColors::new(palette))
                .release();
        }
        self.set_text(
            DARK_SETTINGS,
            if dark {
                "Светлая тема"
            } else {
                "Тёмная тема"
            },
        );
        let enabled = i32::from(dark);
        let theme = wide("DarkMode_Explorer");
        let theme = if dark { theme.as_ptr() } else { null() };
        let combo_theme = wide("DarkMode_CFD");
        let combo_theme = if dark { combo_theme.as_ptr() } else { null() };
        let no_theme = wide("");
        unsafe {
            let value = (&enabled as *const i32).cast();
            let size = size_of::<i32>() as u32;
            if DwmSetWindowAttribute(
                self.window,
                DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
                value,
                size,
            ) < 0
            {
                DwmSetWindowAttribute(self.window, 19, value, size);
            }
            for control in &self.controls {
                let mut combo = COMBOBOXINFO {
                    cbSize: size_of::<COMBOBOXINFO>() as u32,
                    ..Default::default()
                };
                if GetComboBoxInfo(control.window, &mut combo) != 0 {
                    SetWindowTheme(control.window, combo_theme, null());
                    SetWindowTheme(combo.hwndList, theme, null());
                } else if control.checkbox {
                    if dark {
                        SetWindowTheme(control.window, no_theme.as_ptr(), no_theme.as_ptr());
                    } else {
                        SetWindowTheme(control.window, null(), null());
                    }
                } else {
                    SetWindowTheme(control.window, theme, null());
                }
                if matches!(control.id, NAME | TIME | LABEL | REMINDER_LIST) {
                    let ex = GetWindowLongPtrW(control.window, GWL_EXSTYLE) as u32;
                    let changed = if dark {
                        ex & !WS_EX_CLIENTEDGE
                    } else {
                        ex | WS_EX_CLIENTEDGE
                    };
                    if changed != ex {
                        set_window_long_ptr(control.window, GWL_EXSTYLE, changed as isize);
                        SetWindowPos(
                            control.window,
                            null_mut(),
                            0,
                            0,
                            0,
                            0,
                            SWP_FRAMECHANGED
                                | SWP_NOMOVE
                                | SWP_NOSIZE
                                | SWP_NOZORDER
                                | SWP_NOACTIVATE,
                        );
                    }
                    let margin = scale(5, self.dpi) as LPARAM;
                    SendMessageW(
                        control.window,
                        EM_SETMARGINS,
                        (EC_LEFTMARGIN | EC_RIGHTMARGIN) as WPARAM,
                        margin | (margin << 16),
                    );
                }
            }
            RedrawWindow(
                self.window,
                null(),
                null_mut(),
                RDW_INVALIDATE | RDW_ERASE | RDW_FRAME | RDW_ALLCHILDREN,
            );
        }
    }

    fn layout(&mut self, app: &App) {
        self.tile(0, SHOW_QUICK, "Ёлка", [303, 16, 94, 34]);
        self.tile(0, SHOW_DESIGN, "Редактор", [405, 16, 112, 34]);
        self.tile(0, SHOW_OFFICE, "Напоминания", [525, 16, 147, 34]);
        self.tile(0, DARK_SETTINGS, "Тёмная тема", [821, 16, 140, 34]);
        self.tile(TREE_PAGES, UNDO, "Отменить шаг", [988, 16, 121, 34]);
        self.label(0, STATUS, "", [20, 674, 760, 28]);
        self.tile(0, CLOSE, "Закрыть", [994, 670, 115, 32]);

        self.section(QUICK_PAGE, "Наборы", [18, 65, 199, 36]);
        self.section(QUICK_PAGE, "На рабочем столе", [852, 70, 258, 37]);
        self.label(
            QUICK_PAGE,
            0,
            "Набор применяется сразу.",
            [854, 111, 254, 26],
        );
        self.tile(
            QUICK_PAGE,
            MOVE_TREE,
            "Размер и положение",
            [852, 155, 257, 38],
        );
        self.label(QUICK_PAGE, DESKTOP_HELP, "", [854, 198, 254, 24]);
        self.tile(QUICK_PAGE, HOUR_HIDE, "Скрыть на час", [852, 231, 257, 36]);
        self.label(QUICK_PAGE, 0, "Экран ёлки", [854, 289, 254, 23]);
        self.combo(QUICK_PAGE, MONITOR, [852, 315, 257, 165], &[]);
        self.check(
            QUICK_PAGE,
            PLAQUE,
            "Отсчёт до Нового года",
            [854, 370, 254, 27],
        );
        self.check(
            QUICK_PAGE,
            DETAIL,
            "Дни, часы и минуты",
            [872, 402, 236, 27],
        );
        self.check(QUICK_PAGE, QUICK_SNOW, "Снег и сугроб", [854, 442, 254, 27]);
        self.tile(
            QUICK_PAGE,
            QUICK_EDIT,
            "Украшать вручную",
            [852, 522, 257, 38],
        );
        self.tile(
            QUICK_PAGE,
            QUICK_SQUIRREL,
            "Белочка и кормление",
            [852, 570, 257, 38],
        );
        self.label(QUICK_LIBRARY, 0, "Мои наборы", [18, 514, 195, 24]);
        self.combo(QUICK_LIBRARY, SAVED_QUICK, [18, 545, 196, 190], &[]);

        let p = DESIGN_PAGE;
        self.tile(p, SHOW_LOOKS, "Наборы", [18, 66, 94, 35]);
        self.tile(p, SHOW_TOYS, "Игрушки", [120, 66, 94, 35]);
        self.combo(
            TOY_CATALOG,
            TOY_CATEGORY,
            [18, 109, 196, 145],
            &[
                "Обычные",
                "Советское стекло",
                "Фактуры",
                "Неоновое побережье",
                "Подарки белочки",
            ],
        );
        self.select(TOY_CATEGORY, 0);
        for (index, (_, title, _)) in Look::ALL.iter().enumerate() {
            let card = self.tile(
                LOOKS_PAGE,
                LOOK_FIRST + index as u32,
                title,
                [18, LOOK_TOP, 176, 69],
            );
            if !card.is_null() {
                unsafe {
                    SetWindowSubclass(card, Some(look_button), LOOK_FIRST as usize + index, index);
                }
            }
        }
        self.control(
            LOOKS_PAGE,
            LOOK_SCROLL,
            "SCROLLBAR",
            "",
            [200, LOOK_TOP, 14, LOOK_STEP * LOOKS_VISIBLE as i32 - 7],
            WS_TABSTOP | SBS_VERT as u32,
        );
        let mut catalog_slots = [0; 5];
        for (index, &(kind, title)) in OrnamentKind::ALL.iter().enumerate() {
            let id = TOY_FIRST + index as u32;
            let (category, page) = if Reward::for_ornament(kind).is_some() {
                (REWARD_CATEGORY, REWARD_PAGE)
            } else if kind.is_vintage() {
                (1, GLASS_PAGE)
            } else if kind.is_textured() {
                (2, TEXTURE_PAGE)
            } else if kind.is_coastal() {
                (3, COASTAL_PAGE)
            } else {
                (0, TOYS_PAGE)
            };
            let slot = catalog_slots[category];
            catalog_slots[category] += 1;
            let bounds = if matches!(page, TOYS_PAGE | COASTAL_PAGE) {
                [18 + (slot % 3) * 66, 142 + (slot / 3) * 78, 64, 73]
            } else {
                [18 + (slot % 2) * 99, 142 + (slot / 2) * 78, 94, 73]
            };
            let window = self.tile(page, id, title, bounds);
            if !window.is_null() {
                unsafe {
                    SetWindowSubclass(window, Some(toy_button), id as usize, id as usize);
                }
            }
        }
        self.tile(REWARD_PAGE, REWARD_LIGHT, "Светлячки", [18, 302, 196, 48]);
        self.label(
            TOY_CATALOG,
            0,
            "Нажмите или перетащите.",
            [18, 458, 195, 33],
        );
        self.label(p, 0, "Мои наборы", [18, 494, 195, 21]);
        self.combo(p, SAVED, [18, 519, 196, 190], &[]);
        self.input(p, NAME, [18, 551, 196, 27], 40);
        self.tile(p, SAVE_SET, "Сохранить набор", [18, 584, 196, 34]);
        self.combo(p, THEME, [18, 626, 196, 93], &["Классическая ель", "Ретро"]);

        self.tile(TREE_PAGES, DAYLIGHT, "Светлый фон", [235, 614, 140, 34]);
        self.tile(TREE_PAGES, ZOOM, "Размер на экране", [382, 614, 177, 34]);
        self.tile(p, SHOW_LIGHTS, "Гирлянда", [852, 66, 72, 35]);
        self.tile(p, SHOW_STRANDS, "Нити", [928, 66, 47, 35]);
        self.tile(p, SHOW_TOY, "Игрушка", [979, 66, 68, 35]);
        self.tile(p, SHOW_SCENE, "Сцена", [1051, 66, 58, 35]);
        self.label(LIGHT_PANE, 0, "Режим свечения", [854, 111, 249, 24]);
        for (index, (_, title)) in Garland::ALL.iter().enumerate() {
            self.tile(
                LIGHT_PANE,
                MODE_FIRST + index as u32,
                title,
                [852, 136 + index as i32 * 31, 257, 28],
            );
        }
        self.label(LIGHT_PANE, 0, "Цвет лампочек", [854, 323, 249, 20]);
        self.combo(
            LIGHT_PANE,
            LIGHTS,
            [852, 345, 172, 172],
            &Lights::ALL.map(|(_, label)| label),
        );
        self.tile(LIGHT_PANE, CUSTOM_COLOR, "Цвет…", [1031, 344, 78, 27]);

        self.label(LIGHT_PANE, BRIGHTNESS_VALUE, "Яркость", [854, 386, 249, 24]);
        self.slider(LIGHT_PANE, BRIGHTNESS, [852, 409, 257, 28], 0, 100);
        self.label(LIGHT_PANE, HALO_VALUE, "Ореол", [854, 445, 249, 24]);
        self.slider(LIGHT_PANE, HALO, [852, 468, 257, 28], 0, 100);
        self.label(LIGHT_PANE, SPEED_VALUE, "Скорость", [854, 504, 249, 24]);
        self.slider(LIGHT_PANE, SPEED, [852, 527, 257, 28], 50, 200);
        self.tile(LIGHT_PANE, PLAY, "Показать движение", [852, 567, 257, 33]);
        self.check(
            LIGHT_PANE,
            DECEMBER,
            "Декабрьские огоньки",
            [854, 614, 254, 23],
        );

        self.label(
            TOY_PANE,
            TOY_EMPTY,
            "Выберите игрушку на ёлке.",
            [854, 116, 252, 26],
        );
        self.label(TOY_PANE, ITEM_TITLE, "Игрушка", [854, 116, 252, 26]);
        self.label(TOY_PANE, SIZE_VALUE, "Размер", [854, 162, 249, 24]);
        self.slider(TOY_PANE, TOY_SIZE, [852, 187, 257, 29], 60, 150);
        self.label(TOY_PANE, ANGLE_VALUE, "Поворот", [854, 229, 249, 24]);
        self.slider(TOY_PANE, ANGLE, [852, 253, 257, 29], -180, 180);
        self.check(
            TOY_PANE,
            BEHIND,
            "За передними ветками",
            [854, 302, 250, 29],
        );
        self.tile(TOY_PANE, DUPLICATE, "Дублировать", [852, 348, 129, 35]);
        self.tile(TOY_PANE, REMOVE, "Снять", [989, 348, 120, 35]);

        self.label(SCENE_PANE, 0, "Дерево", [854, 111, 107, 23]);
        self.check(SCENE_PANE, DIM_NEEDLES, "Тёмная хвоя", [958, 111, 151, 23]);
        self.combo(
            SCENE_PANE,
            SHAPE,
            [852, 135, 257, 108],
            &["Ель", "Стройная пихта", "Раскидистая сосна"],
        );
        self.label(SCENE_PANE, 0, "Подставка", [854, 172, 252, 23]);
        self.combo(
            SCENE_PANE,
            STAND,
            [852, 196, 257, 152],
            &[
                "Исходная",
                "Деревянная крестовина",
                "Плетёная корзина",
                "Мешковина",
                "Керамическая чаша",
            ],
        );
        self.check(
            SCENE_PANE,
            PRESENTS,
            "Подарки под ёлкой",
            [854, 229, 252, 25],
        );
        self.check(SCENE_PANE, SNOW, "Снег и сугроб", [854, 261, 254, 23]);
        self.label(SCENE_PANE, SNOW_VALUE, "Снежинки", [854, 286, 252, 23]);
        self.slider(SCENE_PANE, SNOW_DENSITY, [852, 308, 257, 28], 8, 56);
        self.label(SCENE_PANE, 0, "Верхушка", [854, 349, 252, 23]);
        self.combo(
            SCENE_PANE,
            TOPPER,
            [852, 373, 257, 225],
            &Topper::ALL.map(|(_, label)| label),
        );
        self.tile(
            SCENE_PANE,
            RESET_TOPPER,
            "Вернуть на макушку",
            [852, 404, 257, 31],
        );
        self.label(SCENE_PANE, 0, "Белочка", [854, 445, 252, 23]);
        self.combo(
            SCENE_PANE,
            SQUIRREL,
            [852, 468, 257, 110],
            &["Выключена", "Только при наведении", "Редкие появления"],
        );
        self.tile(SCENE_PANE, FEED, "Угостить орехом", [852, 504, 124, 32]);
        self.label(SCENE_PANE, SQUIRREL_STATUS, "", [854, 541, 255, 22]);
        self.label(SCENE_PANE, SQUIRREL_REWARD, "", [854, 564, 255, 24]);
        self.tile(
            SCENE_PANE,
            SHOW_REWARDS,
            "Подарки белочки",
            [983, 504, 126, 32],
        );
        self.label(SCENE_PANE, PACK_STATUS, "", [854, 602, 255, 24]);
        self.tile(SCENE_PANE, PACK_PRIMARY, "Скачать пак", [852, 629, 124, 32]);
        self.tile(SCENE_PANE, PACK_FILE, "Из файла…", [983, 629, 126, 32]);

        self.label(STRAND_PANE, STRAND_GUIDE, "", [853, 110, 256, 25]);
        self.tile(
            STRAND_PANE,
            STRAND_ADD,
            "Нарисовать новую нить",
            [852, 140, 257, 34],
        );
        self.combo(STRAND_PANE, STRAND_SELECT, [852, 189, 257, 144], &[]);
        self.tile(
            STRAND_PANE,
            STRAND_REDRAW,
            "Перерисовать",
            [852, 226, 124, 32],
        );
        self.tile(STRAND_PANE, STRAND_REMOVE, "Удалить", [981, 226, 128, 32]);
        self.label(STRAND_PANE, STRAND_VALUE, "Лампочки", [854, 278, 252, 24]);
        self.slider(STRAND_PANE, STRAND_DENSITY, [852, 305, 257, 29], 2, 36);
        self.label(STRAND_PANE, 0, "Цвет нити", [854, 348, 252, 24]);
        self.combo(
            STRAND_PANE,
            STRAND_COLOR,
            [852, 374, 257, 190],
            &std::iter::once("Общий цвет")
                .chain(Lights::ALL.map(|(_, label)| label))
                .collect::<Vec<_>>(),
        );
        self.label(STRAND_PANE, 0, "Режим нити", [854, 418, 252, 24]);
        self.combo(
            STRAND_PANE,
            STRAND_MODE,
            [852, 444, 257, 185],
            &std::iter::once("Общий режим")
                .chain(Garland::ALL.map(|(_, label)| label))
                .collect::<Vec<_>>(),
        );
        self.tile(
            STRAND_PANE,
            STRAND_PLAY,
            "Показать движение",
            [852, 492, 257, 33],
        );

        let p = OFFICE_PAGE;
        self.section(p, "Расписание", [26, 76, 500, 39]);
        self.section(p, "Как показывать", [625, 76, 485, 39]);
        self.check(p, ENABLE, "Включить напоминания", [28, 127, 510, 27]);
        self.label(p, 0, "Дни", [28, 175, 48, 25]);
        for (index, day) in ["Пн", "Вт", "Ср", "Чт", "Пт", "Сб", "Вс"]
            .iter()
            .enumerate()
        {
            self.check(
                p,
                DAY + index as u32,
                day,
                [85 + index as i32 * 64, 174, 59, 26],
            );
        }
        let list = self.control(
            p,
            REMINDER_LIST,
            "LISTBOX",
            "",
            [28, 220, 519, 140],
            WS_TABSTOP | WS_VSCROLL | (LBS_NOTIFY | LBS_NOINTEGRALHEIGHT) as u32,
        );
        unsafe {
            set_window_long_ptr(list, GWL_EXSTYLE, WS_EX_CLIENTEDGE as isize);
        }
        self.tile(p, REMINDER_ADD, "Добавить", [28, 374, 125, 34]);
        self.tile(p, REMINDER_REMOVE, "Удалить", [163, 374, 125, 34]);
        self.label(p, 0, "Время", [28, 424, 94, 22]);
        self.label(p, 0, "Текст напоминания", [137, 424, 220, 22]);
        self.input(p, TIME, [28, 450, 90, 32], 5);
        self.input(p, LABEL, [137, 450, 410, 32], 60);
        self.check(p, REMINDER_LUNCH, "Анимация обеда", [28, 497, 270, 27]);
        self.label(p, 0, "Экран напоминаний", [626, 129, 410, 25]);
        self.combo(p, REMINDER_SCREEN, [625, 156, 420, 220], &[]);
        self.check(p, FULL, "Полноэкранные эффекты", [626, 209, 420, 27]);
        self.check(p, SOUND, "Звук напоминания", [626, 244, 420, 27]);
        self.check(
            p,
            STARTUP,
            "Запускать при входе в Windows",
            [626, 306, 420, 27],
        );
        self.tile(p, APPLY, "Сохранить напоминания", [28, 545, 222, 37]);
        self.tile(p, TEST_REMINDER, "Показать выбранное", [625, 370, 215, 37]);
        if support::enabled() {
            self.label(
                p,
                0,
                "Мне орешек уже дали. А автору на кофе?",
                [733, 469, 376, 25],
            );
            self.label(p, SUPPORT_NOTE, support::CAPTION, [733, 498, 376, 48]);
            self.tile(p, SUPPORT, support::ACTION, [733, 557, 215, 37]);
        }
        self.update_monitors(&app.settings.monitor, &app.settings.reminder_screen);
    }

    fn control(
        &mut self,
        page: u8,
        id: u32,
        class: &str,
        caption: &str,
        bounds: [i32; 4],
        style: u32,
    ) -> HWND {
        let [x, y, width, height] = bounds.map(|value| scale(value, self.dpi));
        let ex = if class == "EDIT" { WS_EX_CLIENTEDGE } else { 0 };
        let window = unsafe {
            let window = CreateWindowExW(
                ex,
                wide(class).as_ptr(),
                wide(caption).as_ptr(),
                WS_CHILD | style,
                x,
                y,
                width,
                height,
                self.window,
                id as usize as HMENU,
                self.instance,
                null(),
            );
            if !window.is_null() {
                SendMessageW(window, WM_SETFONT, self.font as WPARAM, 0);
            }
            window
        };
        let checkbox = class == "BUTTON" && (style & 0x0F) == BS_AUTOCHECKBOX as u32;
        self.controls.push(Control {
            id,
            window,
            page,
            checkbox,
            bounds,
            combo: class == "COMBOBOX",
        });
        window
    }

    fn label(&mut self, page: u8, id: u32, caption: &str, bounds: [i32; 4]) {
        self.control(page, id, "STATIC", caption, bounds, 0);
    }

    fn section(&mut self, page: u8, caption: &str, bounds: [i32; 4]) {
        let label = self.control(page, 0, "STATIC", caption, bounds, 0);
        unsafe {
            SendMessageW(label, WM_SETFONT, self.heading as WPARAM, 0);
        }
    }

    fn tile(&mut self, page: u8, id: u32, title: &str, bounds: [i32; 4]) -> HWND {
        self.control(
            page,
            id,
            "BUTTON",
            title,
            bounds,
            WS_TABSTOP | BS_OWNERDRAW as u32,
        )
    }

    fn slider(&mut self, page: u8, id: u32, bounds: [i32; 4], minimum: i32, maximum: i32) {
        let window = self.control(
            page,
            id,
            "msctls_trackbar32",
            "",
            bounds,
            WS_TABSTOP | TBS_NOTICKS,
        );
        let range = u32::from(minimum as u16) | (u32::from(maximum as u16) << 16);
        unsafe {
            SendMessageW(window, TRACK_RANGE, 1, range as LPARAM);
        }
    }

    fn set_value(&self, id: u32, value: i32) {
        unsafe {
            SendMessageW(self.hwnd(id), TRACK_SET, 1, value as LPARAM);
        }
    }

    fn make_thumbnails(&mut self, assets: &art::Assets) {
        let side = scale(48, self.dpi).max(1);
        let icon = |image: RgbaImage| {
            let mut surface = Surface::new(image.width() as i32, image.height() as i32).ok()?;
            surface.load(&image);
            Some(surface)
        };
        let fly_side = scale(27, self.dpi).max(1) as u32;
        self.firefly_thumb = icon(image::imageops::resize(
            art::firefly_sprite(),
            fly_side,
            fly_side,
            image::imageops::FilterType::Lanczos3,
        ));
        if support::enabled() {
            let edge = scale(88, self.dpi).max(1) as u32;
            let sprite = assets.feeding_squirrel();
            self.support_thumb = icon(image::imageops::resize(
                sprite,
                edge,
                (sprite.height() * edge / sprite.width()).max(1),
                image::imageops::FilterType::Lanczos3,
            ));
        }
        self.look_thumbs = Look::ALL
            .iter()
            .map(|(look, _, _)| {
                let theme = look.theme(Theme::Classic);
                let design = Design::preset(*look);
                let height = scale(53, self.dpi).max(1) as u32;
                let width = (height as f32 * TREE_RATIO).round() as u32;
                let mut tree = assets.compose(width, height, theme, &design);
                art::glow(
                    &mut tree.image,
                    tree.ornament_mask.as_ref(),
                    &design,
                    theme,
                    None,
                    0,
                    false,
                );
                icon(tree.image)
            })
            .collect();
        for theme in [Theme::Classic, Theme::Retro] {
            self.toy_thumbs[theme.index()] = OrnamentKind::ALL
                .iter()
                .map(|(kind, _)| icon(assets.ornament_icon(*kind, theme, side as u32)))
                .collect();
        }
    }

    fn check(&mut self, page: u8, id: u32, caption: &str, bounds: [i32; 4]) {
        self.control(
            page,
            id,
            "BUTTON",
            caption,
            bounds,
            WS_TABSTOP | BS_AUTOCHECKBOX as u32,
        );
    }

    fn combo(&mut self, page: u8, id: u32, bounds: [i32; 4], values: &[&str]) {
        let window = self.control(
            page,
            id,
            "COMBOBOX",
            "",
            bounds,
            WS_TABSTOP
                | WS_VSCROLL
                | (CBS_DROPDOWNLIST | CBS_OWNERDRAWFIXED | CBS_HASSTRINGS) as u32,
        );
        for value in values {
            unsafe {
                SendMessageW(window, CB_ADDSTRING, 0, wide(value).as_ptr() as LPARAM);
            }
        }
        self.combo_heights(window);
        self.select(id, 0);
    }

    fn combo_heights(&self, window: HWND) {
        unsafe {
            SendMessageW(window, CB_SETITEMHEIGHT, 0, scale(23, self.dpi) as LPARAM);
            SendMessageW(
                window,
                CB_SETITEMHEIGHT,
                WPARAM::MAX,
                scale(21, self.dpi) as LPARAM,
            );
        }
    }

    fn input(&mut self, page: u8, id: u32, bounds: [i32; 4], max: usize) {
        let window = self.control(
            page,
            id,
            "EDIT",
            "",
            bounds,
            WS_TABSTOP | ES_AUTOHSCROLL as u32,
        );
        unsafe {
            SendMessageW(window, EM_SETLIMITTEXT, max, 0);
        }
    }

    fn hwnd(&self, id: u32) -> HWND {
        self.controls
            .iter()
            .find(|control| control.id == id)
            .map_or(null_mut(), |control| control.window)
    }

    fn selected(&self, id: u32) -> usize {
        (unsafe { SendMessageW(self.hwnd(id), CB_GETCURSEL, 0, 0) }).max(0) as usize
    }

    fn select(&self, id: u32, item: usize) {
        unsafe {
            SendMessageW(self.hwnd(id), CB_SETCURSEL, item, 0);
        }
    }

    pub(crate) fn update_monitors(&mut self, selected: &str, reminder: &ReminderScreen) {
        let window = self.hwnd(MONITOR);
        let reminder_window = self.hwnd(REMINDER_SCREEN);
        unsafe {
            SendMessageW(window, CB_RESETCONTENT, 0, 0);
            SendMessageW(reminder_window, CB_RESETCONTENT, 0, 0);
            for label in ["Экран ёлочки", "Экран активного окна"] {
                SendMessageW(
                    reminder_window,
                    CB_ADDSTRING,
                    0,
                    wide(label).as_ptr() as LPARAM,
                );
            }
        }
        self.displays.clear();
        for (index, screen) in monitors().into_iter().enumerate() {
            let suffix = if screen.primary {
                " · основной"
            } else {
                ""
            };
            let label = format!("Монитор {}{suffix}", index + 1);
            unsafe {
                SendMessageW(window, CB_ADDSTRING, 0, wide(&label).as_ptr() as LPARAM);
                SendMessageW(
                    reminder_window,
                    CB_ADDSTRING,
                    0,
                    wide(&label).as_ptr() as LPARAM,
                );
            }
            self.displays.push(screen.name);
        }
        self.reminder_displays.clone_from(&self.displays);
        if let ReminderScreen::Fixed(name) = reminder
            && !self.reminder_displays.contains(name)
        {
            self.reminder_displays.push(name.clone());
            unsafe {
                SendMessageW(
                    reminder_window,
                    CB_ADDSTRING,
                    0,
                    wide("Монитор отключён").as_ptr() as LPARAM,
                );
            }
        }
        self.sync_monitor(selected);
        self.select(
            REMINDER_SCREEN,
            match reminder {
                ReminderScreen::Tree => 0,
                ReminderScreen::Foreground => 1,
                ReminderScreen::Fixed(name) => {
                    2 + self
                        .reminder_displays
                        .iter()
                        .position(|value| value == name)
                        .unwrap_or_default()
                }
            },
        );
    }

    fn reminder_screen(&self) -> ReminderScreen {
        match self.selected(REMINDER_SCREEN) {
            1 => ReminderScreen::Foreground,
            i if i >= 2 => self
                .reminder_displays
                .get(i - 2)
                .cloned()
                .map_or(ReminderScreen::Tree, ReminderScreen::Fixed),
            _ => ReminderScreen::Tree,
        }
    }

    pub(crate) fn sync_monitor(&self, name: &str) {
        self.select(
            MONITOR,
            self.displays
                .iter()
                .position(|device| device == name)
                .unwrap_or(0),
        );
    }

    fn set_text(&self, id: u32, value: &str) {
        let window = self.hwnd(id);
        if window.is_null() {
            return;
        }
        unsafe {
            SetWindowTextW(window, wide(value).as_ptr());
            InvalidateRect(window, null(), 1);
        }
    }

    fn status(&self, message: &str) {
        self.set_text(STATUS, message);
    }

    fn set_page(&mut self, page: u8) {
        self.page = page;
        self.chrome.page.set(page);
        self.update_visibility();
    }

    fn has_preview(&self) -> bool {
        matches!(self.page, QUICK_PAGE | DESIGN_PAGE)
    }

    fn shows_looks(&self) -> bool {
        self.page == QUICK_PAGE || self.page == DESIGN_PAGE && self.gallery == LOOKS_PAGE
    }

    fn update_visibility(&self) {
        for control in &self.controls {
            if control.page == LOOKS_PAGE {
                continue;
            }
            let visible = match control.page {
                0 => true,
                TREE_PAGES => {
                    self.has_preview() && (control.id != UNDO || !self.history.is_empty())
                }
                QUICK_LIBRARY => self.page == QUICK_PAGE && self.has_saved.get(),
                TOY_PANE => {
                    self.page == DESIGN_PAGE
                        && self.pane == TOY_PANE
                        && (control.id == TOY_EMPTY) == self.active_ornament.is_none()
                }
                TOY_CATALOG => self.page == DESIGN_PAGE && self.gallery != LOOKS_PAGE,
                page => {
                    page == self.page
                        || self.page == DESIGN_PAGE && (page == self.gallery || page == self.pane)
                }
            };
            unsafe {
                ShowWindow(control.window, if visible { SW_SHOW } else { SW_HIDE });
            }
        }
        self.update_look_gallery();
        unsafe {
            InvalidateRect(self.window, null(), 0);
        }
        self.redraw_tiles();
    }

    fn update_look_gallery(&self) {
        let show = self.shows_looks();
        let from = self.look_scroll;
        let to = from + LOOKS_VISIBLE;
        for index in 0..Look::ALL.len() {
            let hwnd = self.hwnd(LOOK_FIRST + index as u32);
            let visible = show && (from..to).contains(&index);
            unsafe {
                if visible {
                    let y = LOOK_TOP + (index - from) as i32 * LOOK_STEP;
                    SetWindowPos(
                        hwnd,
                        null_mut(),
                        scale(18, self.dpi),
                        scale(y, self.dpi),
                        0,
                        0,
                        SWP_NOZORDER | SWP_NOSIZE | SWP_NOACTIVATE,
                    );
                }
                ShowWindow(hwnd, if visible { SW_SHOW } else { SW_HIDE });
            }
        }
        let scrollbar = self.hwnd(LOOK_SCROLL);
        let info = SCROLLINFO {
            cbSize: size_of::<SCROLLINFO>() as u32,
            fMask: SIF_RANGE | SIF_PAGE | SIF_POS,
            nMin: 0,
            nMax: Look::ALL.len() as i32 - 1,
            nPage: LOOKS_VISIBLE as u32,
            nPos: from as i32,
            ..Default::default()
        };
        unsafe {
            SetScrollInfo(scrollbar, SB_CTL, &info, 1);
            ShowWindow(
                scrollbar,
                if show && Look::ALL.len() > LOOKS_VISIBLE {
                    SW_SHOW
                } else {
                    SW_HIDE
                },
            );
        }
    }

    fn scroll_looks_to(&mut self, position: i32) {
        let next = position.clamp(0, Look::ALL.len().saturating_sub(LOOKS_VISIBLE) as i32) as usize;
        if self.look_scroll != next {
            self.look_scroll = next;
            self.update_look_gallery();
            let bounds = self.rect(
                16,
                LOOK_TOP,
                217,
                LOOK_TOP + LOOK_STEP * LOOKS_VISIBLE as i32,
            );
            unsafe {
                InvalidateRect(self.window, &bounds, 0);
            }
        }
    }

    fn look_scrollbar(&mut self, notice: WPARAM) {
        let current = self.look_scroll as i32;
        let next = match notice as u16 as i32 {
            SB_LINEUP => current - 1,
            SB_LINEDOWN => current + 1,
            SB_PAGEUP => current - LOOKS_VISIBLE as i32,
            SB_PAGEDOWN => current + LOOKS_VISIBLE as i32,
            SB_TOP => 0,
            SB_BOTTOM => Look::ALL.len() as i32,
            SB_THUMBPOSITION => (notice >> 16) as u16 as i32,
            SB_THUMBTRACK => {
                let mut info = SCROLLINFO {
                    cbSize: size_of::<SCROLLINFO>() as u32,
                    fMask: SIF_TRACKPOS,
                    ..Default::default()
                };
                unsafe {
                    GetScrollInfo(self.hwnd(LOOK_SCROLL), SB_CTL, &mut info);
                }
                info.nTrackPos
            }
            _ => return,
        };
        self.scroll_looks_to(next);
    }

    fn look_wheel(&mut self, notice: WPARAM, offset: LPARAM) -> bool {
        if !self.shows_looks() {
            return false;
        }
        let mut pointer = point_from(offset);
        unsafe {
            ScreenToClient(self.window, &mut pointer);
        }
        let viewport = self.rect(
            17,
            LOOK_TOP,
            216,
            LOOK_TOP + LOOK_STEP * LOOKS_VISIBLE as i32,
        );
        if !(viewport.left..viewport.right).contains(&pointer.x)
            || !(viewport.top..viewport.bottom).contains(&pointer.y)
        {
            return false;
        }
        self.look_wheel += (notice >> 16) as u16 as i16 as i32;
        let steps = self.look_wheel / 120;
        self.look_wheel %= 120;
        self.scroll_looks_to(self.look_scroll as i32 - steps);
        true
    }

    fn navigate_looks(&mut self, index: usize, key: u16) {
        if !self.shows_looks() {
            return;
        }
        let last = Look::ALL.len().saturating_sub(1);
        let next = match key {
            VK_UP => index.saturating_sub(1),
            VK_DOWN => (index + 1).min(last),
            VK_PRIOR => index.saturating_sub(LOOKS_VISIBLE),
            VK_NEXT => (index + LOOKS_VISIBLE).min(last),
            VK_HOME => 0,
            VK_END => last,
            _ => return,
        };
        if next < self.look_scroll {
            self.scroll_looks_to(next as i32);
        } else if next >= self.look_scroll + LOOKS_VISIBLE {
            self.scroll_looks_to((next + 1 - LOOKS_VISIBLE) as i32);
        }
        unsafe {
            SetFocus(self.hwnd(LOOK_FIRST + next as u32));
        }
    }

    pub(crate) fn sync_desktop(&self, app: &App) {
        self.set_text(
            MOVE_TREE,
            if app.editing_position {
                "Готово"
            } else {
                "Размер и положение"
            },
        );
        self.set_text(
            DESKTOP_HELP,
            if app.editing_position {
                "Перетащите ёлку или её край."
            } else {
                ""
            },
        );
        self.set_text(
            HOUR_HIDE,
            if app.settings.hidden {
                "Показать ёлку"
            } else if app.hidden_until.is_some() {
                "Вернуть ёлку"
            } else {
                "Скрыть на час"
            },
        );
        unsafe {
            EnableWindow(self.hwnd(DETAIL), i32::from(app.settings.plaque));
        }
    }

    fn redraw_tiles(&self) {
        for control in &self.controls {
            if control.id != 0 && unsafe { IsWindowVisible(control.window) } != 0 {
                unsafe {
                    InvalidateRect(control.window, null(), 0);
                }
            }
        }
    }

    fn sync_design(&mut self, app: &App) {
        let design = app.settings.design();
        self.select(THEME, app.settings.theme.index());
        self.select(
            TOPPER,
            Topper::ALL
                .iter()
                .position(|(kind, _)| *kind == design.topper)
                .unwrap_or_default(),
        );
        unsafe {
            EnableWindow(
                self.hwnd(RESET_TOPPER),
                i32::from(design.topper_offset != [0.0; 2]),
            );
        }
        self.select(LIGHTS, design.lights.index());
        self.set_value(BRIGHTNESS, i32::from(design.brightness));
        self.set_value(HALO, i32::from(design.glow));
        self.set_value(SPEED, i32::from(design.speed));
        self.sync_slider_labels(design);
        self.sync_motion_controls(design);
        self.select(
            SHAPE,
            Silhouette::ALL
                .iter()
                .position(|shape| *shape == design.silhouette)
                .unwrap_or_default(),
        );
        self.select(
            STAND,
            Stand::ALL
                .iter()
                .position(|stand| *stand == design.stand)
                .unwrap_or_default(),
        );
        set_checked(self.hwnd(PRESENTS), design.presents);
        set_checked(self.hwnd(DIM_NEEDLES), design.dim_needles);
        self.set_value(SNOW_DENSITY, i32::from(design.snow_density));
        set_checked(self.hwnd(DECEMBER), design.december_lights);
        set_checked(self.hwnd(SNOW), design.snow);
        set_checked(self.hwnd(QUICK_SNOW), design.snow);
        set_checked(self.hwnd(PLAQUE), app.settings.plaque);
        set_checked(self.hwnd(DETAIL), app.settings.detailed);
        self.sync_saved(app);
        self.sync_desktop(app);
        self.sync_item(app);
        self.sync_squirrel(app);
        self.sync_strands(design);
    }

    fn sync_motion_controls(&mut self, design: &Design) {
        let moving = design.lights_move();
        if !moving && self.preview_started.take().is_some() {
            self.motion_caption();
        }
        unsafe {
            EnableWindow(self.hwnd(SPEED), i32::from(moving));
            EnableWindow(self.hwnd(PLAY), i32::from(moving));
            EnableWindow(self.hwnd(STRAND_PLAY), i32::from(moving));
            EnableWindow(self.hwnd(SNOW_DENSITY), i32::from(design.snow));
        }
    }

    fn motion_caption(&self) {
        let caption = if self.preview_started.is_some() {
            "Пауза"
        } else {
            "Показать движение"
        };
        self.set_text(PLAY, caption);
        self.set_text(STRAND_PLAY, caption);
    }

    pub(crate) fn sync_squirrel(&self, app: &App) {
        let mode = app.settings.squirrel;
        let days = app.settings.squirrel_days.len();
        self.select(
            SQUIRREL,
            SquirrelMode::ALL
                .iter()
                .position(|item| *item == mode)
                .unwrap_or_default(),
        );
        self.sync_toy_catalog(app);
        if mode == SquirrelMode::Off && days == 0 {
            self.set_text(SQUIRREL_STATUS, "Выберите режим белочки");
        } else {
            self.set_text(SQUIRREL_STATUS, &format!("Дней с угощениями — {days}"));
        }
        let next = Reward::next_after(days).map_or_else(
            || "Все подарки открыты".to_owned(),
            |reward| format!("{} · день {}", reward.name(), reward.day()),
        );
        self.set_text(SQUIRREL_REWARD, &next);
        let fireflies = Reward::Fireflies;
        let unlocked = fireflies.unlocked(days);
        let mode_button = MODE_FIRST + Garland::Fireflies.index() as u32;
        let locked = format!("Светлячки · день {}", fireflies.day());
        self.set_text(
            mode_button,
            if unlocked {
                "Светлячки"
            } else {
                &locked
            },
        );
        self.set_text(
            REWARD_LIGHT,
            if unlocked {
                "Включить светлячки"
            } else {
                &locked
            },
        );
        for id in [mode_button, REWARD_LIGHT] {
            unsafe {
                EnableWindow(self.hwnd(id), i32::from(unlocked));
            }
        }
        self.sync_squirrel_pack(app);
    }

    pub(crate) fn sync_squirrel_pack(&self, app: &App) {
        let name = crate::long_visits::NAME;
        let (status, primary, primary_enabled, file_enabled) = match app.squirrel_pack_status() {
            SquirrelPackStatus::Available if !app.pack_compatible() => (
                "Для пака: Ёлка → Классика".to_owned(),
                "Скачать пак",
                false,
                true,
            ),
            SquirrelPackStatus::Available => {
                (format!("{name} · 399 МиБ"), "Скачать пак", true, true)
            }
            SquirrelPackStatus::Transferring(percent) => {
                let detail = if percent == 100 {
                    "Проверка…".to_owned()
                } else {
                    format!("{percent}%")
                };
                (format!("{name} · {detail}"), "Установка…", false, false)
            }
            SquirrelPackStatus::Installed {
                compatible,
                playable,
            } => (
                installed_pack_hint(compatible, app.settings.squirrel),
                "Показать визит",
                playable,
                true,
            ),
        };
        self.set_text(PACK_STATUS, &status);
        self.set_text(PACK_PRIMARY, primary);
        unsafe {
            EnableWindow(self.hwnd(FEED), i32::from(app.can_feed_squirrel()));
            EnableWindow(self.hwnd(PACK_PRIMARY), i32::from(primary_enabled));
            EnableWindow(self.hwnd(PACK_FILE), i32::from(file_enabled));
            InvalidateRect(self.hwnd(PACK_PRIMARY), null(), 1);
            InvalidateRect(self.hwnd(PACK_FILE), null(), 1);
            InvalidateRect(self.hwnd(PACK_STATUS), null(), 1);
        }
    }

    fn sync_strands(&mut self, design: &Design) {
        let window = self.hwnd(STRAND_SELECT);
        let count = design.strands.len();
        self.strand_index = self.strand_index.min(count.saturating_sub(1));
        let strand = design.strands.get(self.strand_index);
        unsafe {
            if self.listed_strands != Some(count) {
                SendMessageW(window, CB_RESETCONTENT, 0, 0);
                for i in 0..count.max(1) {
                    let title = if count == 0 {
                        "Стандартная гирлянда".to_owned()
                    } else {
                        format!("Нить {}", i + 1)
                    };
                    SendMessageW(window, CB_ADDSTRING, 0, wide(&title).as_ptr() as LPARAM);
                }
                self.listed_strands = Some(count);
            }
            for id in [
                STRAND_DENSITY,
                STRAND_COLOR,
                STRAND_MODE,
                STRAND_REMOVE,
                STRAND_REDRAW,
            ] {
                EnableWindow(self.hwnd(id), i32::from(strand.is_some()));
            }
        }
        self.select(STRAND_SELECT, self.strand_index);
        self.set_value(
            STRAND_DENSITY,
            strand.map_or(18, |strand| i32::from(strand.density)),
        );
        self.set_text(
            STRAND_VALUE,
            &strand.map_or("Лампочки".into(), |strand| {
                format!("Лампочки   {}", strand.density)
            }),
        );
        self.select(
            STRAND_COLOR,
            strand
                .and_then(|strand| strand.lights)
                .map_or(0, |lights| lights.index() + 1),
        );
        self.select(
            STRAND_MODE,
            strand
                .and_then(|strand| strand.mode)
                .map_or(0, |mode| mode.index() + 1),
        );
        self.set_text(
            STRAND_ADD,
            if self.drawing_strand {
                "Отменить рисование"
            } else {
                "Нарисовать новую нить"
            },
        );
        self.set_text(
            STRAND_GUIDE,
            if self.drawing_strand {
                "Зажми ЛКМ и веди по веткам."
            } else if strand.is_some() {
                "Настройки выбранной нити."
            } else {
                "Своя нить заменит стандартную."
            },
        );
    }

    fn sync_saved(&self, app: &App) {
        self.has_saved.set(!app.settings.saved.is_empty());
        for id in [SAVED, SAVED_QUICK] {
            let window = self.hwnd(id);
            unsafe {
                SendMessageW(window, CB_RESETCONTENT, 0, 0);
                SendMessageW(
                    window,
                    CB_ADDSTRING,
                    0,
                    wide("Выбрать свой набор").as_ptr() as LPARAM,
                );
                for saved in &app.settings.saved {
                    SendMessageW(
                        window,
                        CB_ADDSTRING,
                        0,
                        wide(&saved.name).as_ptr() as LPARAM,
                    );
                }
            }
            self.select(id, 0);
        }
    }

    fn sync_slider_labels(&self, design: &Design) {
        for (id, label, value) in [
            (BRIGHTNESS_VALUE, "Яркость", design.brightness),
            (HALO_VALUE, "Ореол", design.glow),
            (SPEED_VALUE, "Скорость", design.speed),
        ] {
            self.set_text(id, &format!("{label}   {value}%"));
        }
        self.set_text(SNOW_VALUE, &format!("Снежинки   {}", design.snow_density));
    }

    fn sync_item(&self, app: &App) {
        let item = self
            .active_ornament
            .and_then(|index| app.settings.design().ornaments.get(index));
        if let Some(item) = item {
            let degrees = (item.angle + 180.0).rem_euclid(360.0) as i32 - 180;
            self.set_text(ITEM_TITLE, OrnamentKind::ALL[item.kind.index()].1);
            self.set_value(TOY_SIZE, i32::from(item.size));
            self.set_value(ANGLE, degrees);
            self.set_text(SIZE_VALUE, &format!("Размер   {}%", item.size));
            self.set_text(ANGLE_VALUE, &format!("Поворот   {degrees}°"));
            set_checked(self.hwnd(BEHIND), item.behind);
        }
    }

    fn sync_office(&mut self, app: &App) {
        set_checked(self.hwnd(ENABLE), app.settings.reminders_enabled);
        set_checked(self.hwnd(FULL), app.settings.fullscreen);
        set_checked(self.hwnd(SOUND), app.settings.sound);
        set_checked(
            self.hwnd(STARTUP),
            crate::platform::startup_link().is_ok_and(|path| path.is_file()),
        );
        for (index, enabled) in app.settings.weekdays.iter().copied().enumerate() {
            set_checked(self.hwnd(DAY + index as u32), enabled);
        }
        self.reminders.clone_from(&app.settings.reminders);
        self.active_reminder = (!self.reminders.is_empty()).then_some(0);
        self.sync_reminders();
    }

    fn sync_reminders(&self) {
        let list = self.hwnd(REMINDER_LIST);
        unsafe {
            SendMessageW(list, LB_RESETCONTENT, 0, 0);
            for reminder in &self.reminders {
                let label = if reminder.label.is_empty() {
                    "Новое напоминание"
                } else {
                    &reminder.label
                };
                let row = wide(&format!("{}     {label}", reminder.time()));
                SendMessageW(list, LB_ADDSTRING, 0, row.as_ptr() as LPARAM);
            }
            if let Some(index) = self.active_reminder {
                SendMessageW(list, LB_SETCURSEL, index, 0);
            }
        }
        let selected = self
            .active_reminder
            .and_then(|index| self.reminders.get(index));
        self.set_text(TIME, &selected.map(Reminder::time).unwrap_or_default());
        self.set_text(
            LABEL,
            selected.map_or("", |reminder| reminder.label.as_str()),
        );
        set_checked(
            self.hwnd(REMINDER_LUNCH),
            selected.is_some_and(|reminder| reminder.lunch),
        );
        for id in [TIME, LABEL, REMINDER_LUNCH, REMINDER_REMOVE, TEST_REMINDER] {
            unsafe {
                EnableWindow(self.hwnd(id), i32::from(selected.is_some()));
            }
        }
    }

    fn read_reminder(&self) -> Option<Reminder> {
        let time = control_text(self.hwnd(TIME));
        let parsed = time.trim().split_once(':').and_then(|(hour, minute)| {
            let hour = hour.parse::<u32>().ok()?;
            let minute = minute.parse::<u32>().ok()?;
            (hour < 24 && minute < 60).then_some((hour, minute))
        });
        let Some((hour, minute)) = parsed else {
            self.status("Укажите время от 00:00 до 23:59.");
            unsafe {
                SetFocus(self.hwnd(TIME));
            }
            return None;
        };
        let label = control_text(self.hwnd(LABEL));
        let label = label.trim();
        if label.is_empty() {
            self.status("Введите текст напоминания.");
            unsafe {
                SetFocus(self.hwnd(LABEL));
            }
            return None;
        }
        Some(Reminder {
            hour,
            minute,
            label: label.to_owned(),
            lunch: button_checked(self.hwnd(REMINDER_LUNCH)),
        })
    }

    fn capture_reminder(&mut self) -> bool {
        if let Some(index) = self.active_reminder {
            let Some(reminder) = self.read_reminder() else {
                return false;
            };
            self.reminders[index] = reminder;
        }
        true
    }

    fn save_office(&mut self, app: &mut App) -> bool {
        if !self.capture_reminder() {
            return false;
        }
        let selected = self
            .active_reminder
            .map(|index| self.reminders[index].clone());
        let mut configured = self.reminders.clone();
        configured.sort_by_key(|event| (event.hour, event.minute));
        if configured
            .windows(2)
            .any(|event| (event[0].hour, event[0].minute) == (event[1].hour, event[1].minute))
        {
            self.status("Укажите разное время для каждого напоминания.");
            return false;
        }
        let enable_startup = button_checked(self.hwnd(STARTUP));
        let link_exists = crate::platform::startup_link().is_ok_and(|path| path.is_file());
        if link_exists != enable_startup
            && let Err(error) = crate::platform::set_startup(enable_startup)
        {
            self.status(&format!("Ошибка автозапуска. {error}"));
            return false;
        }
        let previous = app.settings.clone();
        app.settings.reminders = configured;
        for (index, enabled) in app.settings.weekdays.iter_mut().enumerate() {
            *enabled = button_checked(self.hwnd(DAY + index as u32));
        }
        app.settings.reminders_enabled = button_checked(self.hwnd(ENABLE));
        app.settings.fullscreen = button_checked(self.hwnd(FULL));
        app.settings.sound = button_checked(self.hwnd(SOUND));
        app.settings.reminder_screen = self.reminder_screen();
        let saved = app.save();
        if saved {
            self.reminders.clone_from(&app.settings.reminders);
            self.active_reminder = selected
                .and_then(|selected| self.reminders.iter().position(|event| *event == selected));
            self.sync_reminders();
            app.settings_changed();
        } else {
            app.settings = previous;
            if link_exists != enable_startup {
                let restored = crate::platform::set_startup(link_exists);
                set_checked(
                    self.hwnd(STARTUP),
                    crate::platform::startup_link().is_ok_and(|path| path.is_file()),
                );
                if let Err(error) = restored {
                    self.status(&format!(
                        "Не удалось сохранить настройки и вернуть автозапуск. {error}"
                    ));
                    return false;
                }
            }
        }
        self.status(
            app.settings_error
                .as_deref()
                .unwrap_or("Настройки сохранены"),
        );
        saved
    }

    fn rect(&self, left: i32, top: i32, right: i32, bottom: i32) -> RECT {
        let s = |v| scale(v, self.dpi);
        RECT {
            left: s(left),
            top: s(top),
            right: s(right),
            bottom: s(bottom),
        }
    }

    fn board(&self) -> RECT {
        self.rect(233, 66, 833, 603)
    }

    fn tree_bounds(&self, app: &App) -> RECT {
        let board = self.board();
        let large = board.bottom - board.top - scale(40, self.dpi);
        let height = if self.actual_zoom {
            app.tree_size().1.min(large)
        } else {
            large
        }
        .max(1);
        let width = (height as f32 * TREE_RATIO).round().max(1.0) as i32;
        let left = (board.left + board.right - width) / 2;
        let top = (board.top + board.bottom - height) / 2;
        RECT {
            left,
            top,
            right: left + width,
            bottom: top + height,
        }
    }

    fn prepare_stage(&mut self) {
        let board = self.board();
        let (w, h) = (board.right - board.left, board.bottom - board.top);
        let Ok(mut surface) = Surface::new(w, h) else {
            return;
        };
        let mut image = RgbaImage::new(w as u32, h as u32);
        let (center, perimeter) = if self.daylight {
            ([255.0, 250.0, 233.0], [220.0, 216.0, 201.0])
        } else {
            ([67.0, 89.0, 74.0], [23.0, 43.0, 36.0])
        };
        for (x, y, pixel) in image.enumerate_pixels_mut() {
            let dx = x as f32 / w as f32 - 0.50;
            let dy = y as f32 / h as f32 - 0.38;
            let mix = (dx * dx * 2.7 + dy * dy * 1.55).sqrt().min(1.0);
            let color = |i: usize| (center[i] + (perimeter[i] - center[i]) * mix) as u8;
            *pixel = Rgba([color(0), color(1), color(2), 255]);
        }
        surface.load(&image);
        if self.board_frame.is_none() {
            self.board_frame = Surface::new(w, h).ok();
        }
        self.stage = Some(surface);
    }

    fn preview_stamp(app: &App, now: chrono::DateTime<Local>) -> (Option<String>, u32) {
        let label = app
            .settings
            .plaque
            .then(|| crate::model::countdown(now, app.settings.detailed));
        let day = if app.settings.design().december_lights {
            crate::model::december_day(now)
        } else {
            0
        };
        (label, day)
    }

    pub(crate) fn desktop_changed(&mut self, app: &App, force: bool) {
        if self.has_preview()
            && !app.locked
            && (force || self.preview_clock != Self::preview_stamp(app, Local::now()))
        {
            self.refresh(app);
        } else {
            self.sync_preview_timer(app);
        }
    }

    fn refresh(&mut self, app: &App) {
        self.rebuild_preview(app);
        self.render_preview(app);
        self.sync_preview_timer(app);
    }

    fn rebuild_preview(&mut self, app: &App) {
        if self.stage.is_none() {
            self.prepare_stage();
        }
        let rect = self.tree_bounds(app);
        let (width, height) = (rect.right - rect.left, rect.bottom - rect.top);
        self.reward_phase = app.reward_phase();
        let mut base = app.assets.compose_animated(
            (width as u32, height as u32),
            app.settings.theme,
            app.settings.design(),
            app.settings.plaque,
            self.reward_phase,
        );
        let now = Local::now();
        app.decorate(&mut base, now);
        self.preview_clock = Self::preview_stamp(app, now);
        if self
            .preview
            .as_ref()
            .is_none_or(|surface| surface.width != width || surface.height != height)
        {
            self.preview = Surface::new(width, height).ok();
            self.preview_frame = Some(base.image.clone());
        }
        self.preview_base = Some(base);
    }

    fn render_preview(&mut self, app: &App) {
        let board = self.board();
        let tree = self.tree_bounds(app);
        let strike = Instant::now();
        if self
            .preview_started
            .is_some_and(|start| (strike - start).as_secs_f32() >= 10.0)
        {
            self.preview_started = None;
            self.motion_caption();
        }
        // A desktop resize can arrive during an animated reward. Never mix
        // a newly composed base with a frame/surface from the old size.
        if self.preview.as_ref().is_some_and(|surface| {
            self.reward_phase != app.reward_phase()
                || surface.width != tree.right - tree.left
                || surface.height != tree.bottom - tree.top
        }) {
            self.rebuild_preview(app);
        }
        let (Some(base), Some(frame), Some(surface)) = (
            &self.preview_base,
            &mut self.preview_frame,
            &mut self.preview,
        ) else {
            return;
        };
        frame.as_mut().copy_from_slice(base.image.as_raw());
        let design = app.settings.design();
        art::glow(
            frame,
            base.ornament_mask.as_ref(),
            design,
            app.settings.theme,
            self.preview_started
                .map(|start| (strike - start).as_secs_f32()),
            crate::model::december_day(Local::now()),
            false,
        );
        if design.snow {
            self.preview_snow.draw(
                frame,
                strike,
                app.settings.plaque,
                true,
                design.snow_density,
            );
        } else {
            self.preview_snow.reset();
        }
        if self.pane != STRAND_PANE
            && let Some(item) = self
                .active_ornament
                .and_then(|index| design.ornaments.get(index))
        {
            let x = (item.x * frame.width() as f32) as i32;
            let y = (item.y * frame.height() as f32) as i32;
            let r = (frame.height() as f32 * 0.033 * f32::from(item.size) / 100.0).max(7.0) as i32;
            let color = [255, 225, 167, 248];
            art::fill(frame, x - r, y - r, 1, r * 2, color);
            art::fill(frame, x - r, y - r, r * 2, 1, color);
            art::fill(frame, x + r, y - r, 1, r * 2, color);
            art::fill(frame, x - r, y + r, r * 2, 1, color);
        }
        if let (Some(kind), Some((x, y))) = (self.gallery_drag, self.gallery_preview) {
            let side = (frame.height() as f32 * 0.070) as u32;
            let item = app.assets.ornament_icon(kind, app.settings.theme, side);
            let x = (x * frame.width() as f32) as i64 - i64::from(side) / 2;
            let y = (y * frame.height() as f32) as i64 - i64::from(side) / 2;
            image::imageops::overlay(frame, &item, x, y);
        }
        if self.pane == STRAND_PANE && (self.drawing_strand || self.preview_started.is_none()) {
            let points = if self.drawing_strand {
                Some(self.strand_points.as_slice())
            } else {
                design
                    .strands
                    .get(self.strand_index)
                    .map(|strand| strand.points.as_slice())
            };
            if let Some(points) = points {
                art::strand_guide(frame, points);
            }
        }
        surface.load(frame);
        if let (Some(stage), Some(board_frame)) = (&self.stage, &self.board_frame) {
            stage.copy_to(board_frame.dc, 0, 0);
            surface.paint(board_frame.dc, tree.left - board.left, tree.top - board.top);
        }
        unsafe {
            InvalidateRect(self.window, &board, 0);
        }
    }

    pub(crate) fn sync_preview_timer(&mut self, app: &App) {
        let snow = app.settings.design().snow;
        let interval = unsafe {
            (self.has_preview()
                && !app.locked
                && (self.preview_started.is_some() || snow || app.settings.design().rewards_move())
                && IsIconic(self.window) == 0
                && IsWindowVisible(self.window) != 0)
                .then(|| {
                    if snow {
                        let rect = self.tree_bounds(app);
                        crate::snow::frame_interval(rect.bottom - rect.top)
                    } else if self.preview_started.is_some() {
                        45
                    } else {
                        art::REWARD_FRAME_MS
                    }
                })
        };
        if interval == self.preview_timer_ms {
            return;
        }
        self.preview_timer_ms = interval;
        unsafe {
            match interval {
                Some(ms) => {
                    SetTimer(self.window, PREVIEW_TIMER, ms, None);
                }
                None => {
                    KillTimer(self.window, PREVIEW_TIMER);
                }
            }
        }
    }

    fn paint(&self, app: &App, print_dc: HDC) {
        let colors = self.chrome.colors.get();
        let mut paint = PAINTSTRUCT::default();
        unsafe {
            let dc = if print_dc.is_null() {
                BeginPaint(self.window, &mut paint)
            } else {
                print_dc
            };
            let mut bounds = RECT::default();
            GetClientRect(self.window, &mut bounds);
            let board = self.board();
            let composed = self
                .has_preview()
                .then_some(self.board_frame.as_ref())
                .flatten();
            let clip = if composed.is_some() {
                let saved = SaveDC(dc);
                ExcludeClipRect(dc, board.left, board.top, board.right, board.bottom);
                Some(saved)
            } else {
                None
            };
            FillRect(dc, &bounds, colors.paper);
            if self.has_preview() {
                FillRect(dc, &self.rect(0, 59, 224, 667), colors.shelf);
                Self::line(dc, &self.rect(224, 59, 225, 667), colors.palette.line);
                Self::line(dc, &self.rect(841, 59, 842, 667), colors.palette.line);
                if composed.is_none() {
                    if let Some(stage) = &self.stage {
                        stage.copy_to(dc, board.left, board.top);
                    }
                    let tree = self.tree_bounds(app);
                    if let Some(preview) = &self.preview {
                        preview.paint(dc, tree.left, tree.top);
                    }
                }
            } else {
                Self::line(dc, &self.rect(586, 84, 587, 454), colors.palette.line);
                if self.page == OFFICE_PAGE && support::enabled() {
                    Self::line(dc, &self.rect(625, 444, 1109, 445), colors.palette.line);
                    if let Some(thumb) = &self.support_thumb {
                        thumb.paint(dc, scale(625, self.dpi), scale(478, self.dpi));
                    }
                }
            }
            Self::line(dc, &self.rect(0, 58, WINDOW_W, 59), colors.palette.line);
            Self::line(dc, &self.rect(0, 667, WINDOW_W, 668), colors.palette.line);
            self.draw_label(
                dc,
                "Ёлочка",
                self.rect(21, 10, 288, 54),
                self.heading,
                colors.palette.ink,
                DT_LEFT,
            );
            if let (Some(saved), Some(frame)) = (clip, composed) {
                RestoreDC(dc, saved);
                frame.copy_to(dc, board.left, board.top);
            }
            if print_dc.is_null() {
                EndPaint(self.window, &paint);
            }
        }
    }

    fn line(dc: HDC, bounds: &RECT, color: u32) {
        unsafe {
            let brush = CreateSolidBrush(color);
            FillRect(dc, bounds, brush);
            DeleteObject(brush);
        }
    }

    fn draw_label(
        &self,
        dc: HDC,
        value: &str,
        mut rect: RECT,
        face: HFONT,
        color: u32,
        alignment: u32,
    ) {
        unsafe {
            let prior = SaveDC(dc);
            SelectObject(dc, face);
            SetTextColor(dc, color);
            SetBkMode(dc, TRANSPARENT as i32);
            DrawTextW(
                dc,
                wide(value).as_ptr(),
                -1,
                &mut rect,
                DT_NOPREFIX | DT_END_ELLIPSIS | DT_SINGLELINE | DT_VCENTER | alignment,
            );
            RestoreDC(dc, prior);
        }
    }

    fn draw_card_title(&self, dc: HDC, title: &str, mut bounds: RECT, color: u32) {
        let caption = wide(title);
        let flags = DT_WORDBREAK | DT_NOPREFIX | DT_EDITCONTROL;
        unsafe {
            let state = SaveDC(dc);
            SelectObject(dc, self.font);
            SetTextColor(dc, color);
            SetBkMode(dc, TRANSPARENT as i32);
            let mut measured = bounds;
            DrawTextW(dc, caption.as_ptr(), -1, &mut measured, flags | DT_CALCRECT);
            let spare = (bounds.bottom - bounds.top - (measured.bottom - measured.top)).max(0);
            bounds.top += spare / 2;
            DrawTextW(
                dc,
                caption.as_ptr(),
                -1,
                &mut bounds,
                flags | DT_END_ELLIPSIS,
            );
            RestoreDC(dc, state);
        }
    }

    fn draw_combo_item(&self, item: &DRAWITEMSTRUCT) {
        let palette = self.chrome.colors.get().palette;
        let choice = item.itemState & ODS_COMBOBOXEDIT == 0;
        let selected = choice && item.itemState & ODS_SELECTED != 0;
        let color = if selected {
            palette.selected
        } else {
            palette.field
        };
        Self::line(item.hDC, &item.rcItem, color);
        if item.itemID == u32::MAX {
            return;
        }
        let index = item.itemID as WPARAM;
        let length = unsafe { SendMessageW(item.hwndItem, CB_GETLBTEXTLEN, index, 0) };
        if length <= 0 {
            return;
        }
        let mut text = vec![0u16; length as usize + 1];
        unsafe {
            SendMessageW(
                item.hwndItem,
                CB_GETLBTEXT,
                index,
                text.as_mut_ptr() as LPARAM,
            );
        }
        let ink = if item.itemState & ODS_DISABLED != 0 {
            palette.disabled
        } else {
            palette.ink
        };
        let rect = RECT {
            left: item.rcItem.left + scale(4, self.dpi),
            right: item.rcItem.right - scale(4, self.dpi),
            ..item.rcItem
        };
        self.draw_label(
            item.hDC,
            &String::from_utf16_lossy(&text[..length as usize]),
            rect,
            self.font,
            ink,
            DT_LEFT,
        );
        if item.itemState & ODS_FOCUS != 0 {
            unsafe {
                DrawFocusRect(item.hDC, &item.rcItem);
            }
        }
    }

    fn draw_tile(&self, app: &App, item: &DRAWITEMSTRUCT) {
        if item.CtlType == ODT_COMBOBOX {
            self.draw_combo_item(item);
            return;
        }
        let colors = self.chrome.colors.get();
        let palette = colors.palette;
        let id = item.CtlID;
        let rect = item.rcItem;
        let w = rect.right - rect.left;
        let h = rect.bottom - rect.top;
        let look = id
            .checked_sub(LOOK_FIRST)
            .and_then(|i| Look::ALL.get(i as usize));
        let toy = id
            .checked_sub(TOY_FIRST)
            .and_then(|i| OrnamentKind::ALL.get(i as usize));
        let mode = if id == REWARD_LIGHT {
            Some(&Garland::ALL[Garland::Fireflies.index()])
        } else {
            id.checked_sub(MODE_FIRST)
                .and_then(|i| Garland::ALL.get(i as usize))
        };
        let selected = match id {
            SHOW_QUICK => self.page == QUICK_PAGE,
            SHOW_DESIGN => self.page == DESIGN_PAGE,
            SHOW_OFFICE => self.page == OFFICE_PAGE,
            SHOW_LOOKS => self.gallery == LOOKS_PAGE,
            SHOW_TOYS => self.gallery != LOOKS_PAGE,
            SHOW_LIGHTS => self.pane == LIGHT_PANE,
            SHOW_TOY => self.pane == TOY_PANE,
            SHOW_SCENE => self.pane == SCENE_PANE,
            SHOW_STRANDS => self.pane == STRAND_PANE,
            DAYLIGHT => self.daylight,
            ZOOM => self.actual_zoom,
            _ => {
                look.is_some_and(|(look, _, _)| Some(*look) == self.selected_look)
                    || mode.is_some_and(|(mode, _)| *mode == app.settings.design().effective_mode())
            }
        };
        let disabled = item.itemState & ODS_DISABLED != 0;
        let pressed = item.itemState & ODS_SELECTED != 0;
        let primary = matches!(id, SAVE_SET | APPLY | QUICK_EDIT);
        let hovered = look.is_some()
            && unsafe {
                let mut point = POINT::default();
                GetCursorPos(&mut point) != 0 && WindowFromPoint(point) == item.hwndItem
            };
        let background = if primary {
            palette.primary
        } else if pressed {
            palette.pressed
        } else if selected || hovered {
            palette.selected
        } else {
            palette.field
        };
        let text = if disabled {
            palette.disabled
        } else if primary {
            rgb(255, 249, 239)
        } else {
            palette.ink
        };
        let parent = if look.is_some()
            || toy.is_some()
            || [SHOW_LOOKS, SHOW_TOYS, SAVE_SET, REWARD_LIGHT].contains(&id)
        {
            colors.shelf
        } else {
            colors.paper
        };
        let s = |v| scale(v, self.dpi);
        unsafe {
            let prior = SaveDC(item.hDC);
            FillRect(item.hDC, &rect, parent);
            let brush = CreateSolidBrush(background);
            let pen = CreatePen(
                PS_SOLID,
                1,
                if selected || pressed {
                    palette.accent
                } else {
                    palette.line
                },
            );
            SelectObject(item.hDC, brush);
            SelectObject(item.hDC, pen);
            RoundRect(
                item.hDC,
                rect.left,
                rect.top,
                rect.right,
                rect.bottom,
                s(11),
                s(11),
            );
            RestoreDC(item.hDC, prior);
            DeleteObject(brush);
            DeleteObject(pen);
        }
        let mut label = rect;
        let mut alignment = DT_CENTER;
        if let Some((_, title, _)) = look {
            let thumb = self
                .look_thumbs
                .get((id - LOOK_FIRST) as usize)
                .and_then(Option::as_ref);
            let tile = RECT {
                left: rect.left + s(6),
                top: rect.top + s(7),
                right: rect.left + s(61),
                bottom: rect.bottom - s(7),
            };
            Self::line(item.hDC, &tile, rgb(40, 65, 51));
            if let Some(thumb) = thumb {
                thumb.paint(
                    item.hDC,
                    (tile.left + tile.right - thumb.width) / 2,
                    (rect.top + rect.bottom - thumb.height) / 2,
                );
            }
            label.left += s(71);
            label.right -= s(7);
            label.top += s(4);
            label.bottom -= s(4);
            self.draw_card_title(item.hDC, title, label, text);
        } else if let Some((kind, title)) = toy {
            let locked = Reward::for_ornament(*kind)
                .filter(|reward| !reward.unlocked(app.settings.squirrel_days.len()));
            let thumb = self.toy_thumbs[app.settings.theme.index()]
                .get(kind.index())
                .and_then(Option::as_ref);
            if let Some(thumb) = thumb {
                let top = if locked.is_some() { 1 } else { 4 };
                thumb.paint(
                    item.hDC,
                    rect.left + (w - thumb.width) / 2,
                    rect.top + s(top),
                );
            }
            label.top = rect.bottom - s(24);
            if let Some(reward) = locked {
                label.top = rect.bottom - s(27);
                label.bottom = rect.bottom - s(15);
                self.draw_label(
                    item.hDC,
                    title,
                    label,
                    self.small_font,
                    palette.muted,
                    DT_CENTER,
                );
                label.top = label.bottom;
                label.bottom = rect.bottom - s(2);
                let day = format!("День {}", reward.day());
                self.draw_label(
                    item.hDC,
                    &day,
                    label,
                    self.small_font,
                    palette.muted,
                    DT_CENTER,
                );
            } else {
                let face = if kind.is_coastal() {
                    self.small_font
                } else {
                    self.font
                };
                self.draw_label(item.hDC, title, label, face, text, DT_CENTER);
            }
        } else {
            if mode.is_some() {
                label.left += s(10);
                alignment = DT_LEFT;
            }
            if mode.is_some_and(|(mode, _)| *mode == Garland::Fireflies)
                && let Some(thumb) = &self.firefly_thumb
            {
                thumb.paint(
                    item.hDC,
                    rect.left + s(5),
                    (rect.top + rect.bottom - thumb.height) / 2,
                );
                label.left = rect.left + s(9) + thumb.width;
            }
            if id == CUSTOM_COLOR {
                let [r, g, b] = app.settings.design().custom_light;
                Self::line(
                    item.hDC,
                    &RECT {
                        left: rect.left + s(7),
                        top: rect.top + s(7),
                        right: rect.left + s(19),
                        bottom: rect.bottom - s(7),
                    },
                    rgb(r, g, b),
                );
                label.left += s(19);
            }
            self.draw_label(
                item.hDC,
                &control_text(item.hwndItem),
                label,
                self.font,
                text,
                alignment,
            );
        }
        if item.itemState & ODS_FOCUS != 0 && w > 8 && h > 8 {
            let focus = RECT {
                left: rect.left + 3,
                right: rect.right - 3,
                top: rect.top + 3,
                bottom: rect.bottom - 3,
            };
            unsafe {
                DrawFocusRect(item.hDC, &focus);
            }
        }
    }

    fn save_undo(&mut self, app: &App) {
        if self.history.len() == 32 {
            self.history.remove(0);
        }
        self.history.push(Snapshot {
            theme: app.settings.theme,
            designs: app.settings.designs.clone(),
        });
        unsafe {
            EnableWindow(self.hwnd(UNDO), 1);
            if self.has_preview() {
                ShowWindow(self.hwnd(UNDO), SW_SHOW);
            }
        }
    }

    fn select_item(&mut self, app: &App) {
        if self.pane != STRAND_PANE && self.active_ornament.is_some() {
            self.pane = TOY_PANE;
        }
        self.sync_item(app);
        self.sync_toy_catalog(app);
        self.update_visibility();
    }

    fn sync_toy_catalog(&self, app: &App) {
        let edit_toys = self.pane != STRAND_PANE;
        let days = app.settings.squirrel_days.len();
        for (index, (kind, _)) in OrnamentKind::ALL.iter().enumerate() {
            let enabled = edit_toys && Reward::ornament_available(*kind, days);
            unsafe {
                EnableWindow(self.hwnd(TOY_FIRST + index as u32), i32::from(enabled));
            }
        }
    }

    fn room_for_toy(&self, app: &App) -> bool {
        if app.settings.design().ornaments.len() >= 100 {
            self.status("На ёлке уже 100 игрушек. Сначала снимите одну.");
            return false;
        }
        true
    }

    fn obscured(&self, app: &App, toy: &Ornament) -> bool {
        if !app.settings.plaque {
            return false;
        }
        let bounds = self.tree_bounds(app);
        art::covers_plaque(app.tree_size(), toy)
            || art::covers_plaque(
                (bounds.right - bounds.left, bounds.bottom - bounds.top),
                toy,
            )
    }

    fn add_ornament(&mut self, app: &mut App, mut toy: Ornament, automatic: bool) {
        if !self.room_for_toy(app) {
            return;
        }
        if automatic {
            let Some(point) = self.preview_base.as_ref().and_then(|base| {
                art::free_branch(
                    &base.image,
                    app.settings.design(),
                    &toy,
                    app.settings.plaque.then(|| app.tree_size()),
                )
            }) else {
                self.status("Свободной ветки не нашлось. Перетащите игрушку на ёлку вручную.");
                return;
            };
            (toy.x, toy.y) = point;
        }
        if self.obscured(app, &toy) {
            self.status("Игрушку закроет отсчёт. Выберите ветку выше.");
            self.render_preview(app);
            return;
        }
        self.save_undo(app);
        let items = &mut app.settings.design_mut().ornaments;
        self.active_ornament = Some(items.len());
        items.push(toy);
        self.select_item(app);
        self.changed(app);
    }

    fn start_gallery_drag(&mut self, app: &App, id: u32) {
        if self.page != DESIGN_PAGE || self.pane == STRAND_PANE || !self.room_for_toy(app) {
            return;
        }
        let Some((kind, _)) = id
            .checked_sub(TOY_FIRST)
            .and_then(|index| OrnamentKind::ALL.get(index as usize))
        else {
            return;
        };
        if !Reward::ornament_available(*kind, app.settings.squirrel_days.len()) {
            return;
        }
        self.gallery_drag = Some(*kind);
        self.gallery_preview = None;
        unsafe {
            SetCapture(self.window);
        }
    }

    fn preview_point(&self, app: &App, point: POINT) -> [f32; 2] {
        let bounds = self.tree_bounds(app);
        [
            (point.x - bounds.left) as f32 / (bounds.right - bounds.left) as f32,
            (point.y - bounds.top) as f32 / (bounds.bottom - bounds.top) as f32,
        ]
    }

    fn topper_hit(&self, app: &App, [x, y]: [f32; 2]) -> bool {
        let design = app.settings.design();
        let [cx, cy] = design.topper_center();
        design.topper != Topper::None && ((x - cx) * TREE_RATIO).hypot(y - cy) < 0.071
    }

    fn preview_pointer(&mut self, app: &mut App, message: u32, point: POINT) {
        if self.page != DESIGN_PAGE {
            return;
        }
        let [x, y] = self.preview_point(app, point);
        if self.pane == STRAND_PANE {
            if self.drawing_strand {
                self.strand_pointer(app, message, [x, y]);
            }
            return;
        }
        let eligible = (0.05..=0.95).contains(&x) && (0.12..=0.94).contains(&y);
        if let Some([dx, dy]) = self.topper_grab {
            match message {
                WM_MOUSEMOVE | WM_LBUTTONUP => {
                    let [cx, cy] = app.settings.design().topper_center();
                    let nx = (x + dx).clamp(0.09, 0.91);
                    let ny = (y + dy).clamp(0.058, 0.88);
                    if (cx - nx).hypot(cy - ny) > 0.0001 {
                        if !self.drag_changed {
                            self.save_undo(app);
                            self.drag_changed = true;
                        }
                        app.settings.design_mut().move_topper(nx, ny);
                        if message == WM_MOUSEMOVE {
                            self.refresh(app);
                        }
                    }
                }
                _ => {}
            }
            if message == WM_LBUTTONUP || message == WM_CAPTURECHANGED {
                self.topper_grab = None;
                if unsafe { GetCapture() } == self.window {
                    unsafe {
                        ReleaseCapture();
                    }
                }
                if std::mem::take(&mut self.drag_changed) {
                    unsafe {
                        EnableWindow(
                            self.hwnd(RESET_TOPPER),
                            i32::from(app.settings.design().topper_offset != [0.0; 2]),
                        );
                    }
                    self.changed(app);
                }
            }
            return;
        }
        if message == WM_LBUTTONDOWN && self.topper_hit(app, [x, y]) {
            let [cx, cy] = app.settings.design().topper_center();
            self.active_ornament = None;
            self.pane = SCENE_PANE;
            self.topper_grab = Some([cx - x, cy - y]);
            self.drag_changed = false;
            unsafe {
                SetCapture(self.window);
            }
            self.sync_item(app);
            self.update_visibility();
            self.render_preview(app);
            return;
        }
        if let Some(kind) = self.gallery_drag {
            match message {
                WM_MOUSEMOVE => {
                    self.gallery_preview = (eligible
                        && !self.obscured(app, &Ornament::new(kind, x, y)))
                    .then_some((x, y));
                    self.render_preview(app);
                }
                WM_LBUTTONUP | WM_CAPTURECHANGED => {
                    self.gallery_drag = None;
                    self.gallery_preview = None;
                    if unsafe { GetCapture() } == self.window {
                        unsafe {
                            ReleaseCapture();
                        }
                    }
                    if message == WM_LBUTTONUP {
                        let gallery = self.rect(18, 112, 214, 455);
                        let over_gallery = (gallery.left..gallery.right).contains(&point.x)
                            && (gallery.top..gallery.bottom).contains(&point.y);
                        if eligible || over_gallery {
                            self.add_ornament(app, Ornament::new(kind, x, y), over_gallery);
                            return;
                        }
                    }
                    self.render_preview(app);
                }
                _ => {}
            }
            return;
        }
        if message == WM_LBUTTONDOWN && eligible {
            self.active_ornament = app.settings.design().ornaments.iter().rposition(|item| {
                (item.x - x).hypot(item.y - y) < 0.043 * f32::from(item.size) / 100.0
            });
            self.drag_changed = false;
            self.dragging = self.active_ornament.is_some();
            if self.dragging {
                unsafe {
                    SetCapture(self.window);
                }
            }
            self.select_item(app);
            self.render_preview(app);
        } else if message == WM_MOUSEMOVE && self.dragging {
            if let Some(item) = self
                .active_ornament
                .and_then(|i| app.settings.design().ornaments.get(i))
                && self.obscured(
                    app,
                    &Ornament {
                        x: x.clamp(0.05, 0.95),
                        y: y.clamp(0.12, 0.94),
                        ..item.clone()
                    },
                )
            {
                self.status("Игрушку закроет отсчёт. Выберите ветку выше.");
                return;
            }
            if !self.drag_changed {
                self.save_undo(app);
                self.drag_changed = true;
            }
            if let Some(item) = self
                .active_ornament
                .and_then(|index| app.settings.design_mut().ornaments.get_mut(index))
            {
                item.x = x.clamp(0.05, 0.95);
                item.y = y.clamp(0.12, 0.94);
                self.refresh(app);
            }
        } else if (message == WM_LBUTTONUP || message == WM_CAPTURECHANGED) && self.dragging {
            self.dragging = false;
            if unsafe { GetCapture() } == self.window {
                unsafe {
                    ReleaseCapture();
                }
            }
            if std::mem::take(&mut self.drag_changed) {
                self.changed(app);
            }
        }
    }

    fn cancel_strand(&mut self) {
        self.drawing_strand = false;
        self.replacing_strand = false;
        self.strand_points.clear();
        if unsafe { GetCapture() } == self.window {
            unsafe {
                ReleaseCapture();
            }
        }
    }

    fn strand_pointer(&mut self, app: &mut App, message: u32, point: [f32; 2]) {
        let eligible = (0.03..=0.97).contains(&point[0]) && (0.10..=0.91).contains(&point[1]);
        match message {
            WM_LBUTTONDOWN if eligible => {
                self.strand_points.clear();
                self.strand_points.push(point);
                unsafe {
                    SetCapture(self.window);
                }
            }
            WM_MOUSEMOVE | WM_LBUTTONUP if !self.strand_points.is_empty() => {
                let last = self.strand_points[self.strand_points.len() - 1];
                if eligible && (point[0] - last[0]).hypot(point[1] - last[1]) >= 0.009 {
                    if self.strand_points.len() == MAX_STRAND_POINTS {
                        let mut i = 0;
                        self.strand_points.retain(|_| {
                            i += 1;
                            i % 2 == 1
                        });
                    }
                    self.strand_points.push(point);
                }
                if message == WM_LBUTTONUP {
                    let points = std::mem::take(&mut self.strand_points);
                    let replacing = self.replacing_strand;
                    unsafe {
                        ReleaseCapture();
                    }
                    if points.len() >= 2 {
                        self.cancel_strand();
                        self.save_undo(app);
                        let design = app.settings.design_mut();
                        if replacing {
                            if let Some(strand) = design.strands.get_mut(self.strand_index) {
                                strand.points = points;
                            }
                        } else {
                            self.strand_index = design.strands.len();
                            design.strands.push(Strand {
                                points,
                                ..Strand::default()
                            });
                            if design.brightness == 0 {
                                design.brightness = 75;
                            }
                        }
                        self.sync_design(app);
                        self.changed(app);
                        return;
                    }
                }
                self.render_preview(app);
            }
            WM_CAPTURECHANGED => {
                self.strand_points.clear();
                self.render_preview(app);
            }
            _ => {}
        }
    }

    fn changed(&mut self, app: &mut App) {
        app.save();
        app.settings_changed();
        self.refresh(app);
        self.redraw_tiles();
        self.sync_desktop(app);
        self.sync_squirrel_pack(app);
        self.status(app.settings_error.as_deref().unwrap_or(""));
    }

    fn slider_changed(&mut self, app: &mut App, id: u32, phase: u32) {
        let value = unsafe { SendMessageW(self.hwnd(id), TRACK_GET, 0, 0) } as i32;
        let design = app.settings.design();
        let item = self
            .active_ornament
            .and_then(|index| design.ornaments.get(index));
        let old = match id {
            BRIGHTNESS => i32::from(design.brightness),
            HALO => i32::from(design.glow),
            SPEED => i32::from(design.speed),
            SNOW_DENSITY => i32::from(design.snow_density),
            STRAND_DENSITY => match design.strands.get(self.strand_index) {
                Some(strand) => i32::from(strand.density),
                None => return,
            },
            TOY_SIZE => match item {
                Some(item) => i32::from(item.size),
                None => return,
            },
            ANGLE => match item {
                Some(item) => (item.angle + 180.0).rem_euclid(360.0) as i32 - 180,
                None => return,
            },
            _ => return,
        };
        if old != value && self.range_drag != Some(id) {
            self.save_undo(app);
            self.range_drag = Some(id);
        }
        if self.range_drag != Some(id) {
            return;
        }
        let design = app.settings.design_mut();
        match id {
            BRIGHTNESS => design.brightness = value.clamp(0, 100) as u8,
            HALO => design.glow = value.clamp(0, 100) as u8,
            SPEED => design.speed = value.clamp(50, 200) as u8,
            SNOW_DENSITY => design.snow_density = value.clamp(8, 56) as u8,
            STRAND_DENSITY => {
                design.strands[self.strand_index].density = value.clamp(2, 36) as u8;
                self.set_text(STRAND_VALUE, &format!("Лампочки   {value}"));
            }
            TOY_SIZE | ANGLE => {
                let item = &mut design.ornaments[self.active_ornament.unwrap()];
                if id == TOY_SIZE {
                    item.size = value.clamp(60, 150) as u8;
                } else {
                    item.angle = (value as f32).rem_euclid(360.0);
                }
            }
            _ => {}
        }
        self.sync_slider_labels(app.settings.design());
        if id == BRIGHTNESS {
            self.sync_motion_controls(app.settings.design());
            self.sync_preview_timer(app);
        }
        if matches!(id, TOY_SIZE | ANGLE) {
            let item = &app.settings.design().ornaments[self.active_ornament.unwrap()];
            self.set_text(SIZE_VALUE, &format!("Размер   {}%", item.size));
            let degrees = (item.angle + 180.0).rem_euclid(360.0) as i32 - 180;
            self.set_text(ANGLE_VALUE, &format!("Поворот   {degrees}°"));
            self.refresh(app);
        } else {
            self.render_preview(app);
        }
        if phase != TB_THUMBTRACK {
            self.range_drag = None;
            self.changed(app);
        }
    }

    fn choose_light(&self, app: &App) -> Option<[u8; 3]> {
        let [r, g, b] = app.settings.design().custom_light;
        let mut swatches = [rgb(255, 243, 211); 16];
        let mut picker = CHOOSECOLORW {
            lStructSize: size_of::<CHOOSECOLORW>() as u32,
            hwndOwner: self.window,
            rgbResult: rgb(r, g, b),
            lpCustColors: swatches.as_mut_ptr(),
            Flags: CC_RGBINIT | CC_FULLOPEN,
            ..Default::default()
        };
        if unsafe { ChooseColorW(&mut picker) } == 0 {
            return None;
        }
        let raw = picker.rgbResult;
        Some([raw as u8, (raw >> 8) as u8, (raw >> 16) as u8])
    }

    fn command(&mut self, app: &mut App, id: u32, event: u32) -> bool {
        if event != BN_CLICKED && event != CBN_SELCHANGE {
            return true;
        }
        if let Some(&(look, _, _)) = id
            .checked_sub(LOOK_FIRST)
            .and_then(|index| Look::ALL.get(index as usize))
        {
            self.cancel_strand();
            self.save_undo(app);
            app.settings.theme = look.theme(app.settings.theme);
            *app.settings.design_mut() = Design::preset(look);
            self.preview_snow.reset();
            self.set_text(NAME, "");
            self.selected_look = Some(look);
            self.active_ornament = None;
            self.select_item(app);
            self.sync_design(app);
            self.changed(app);
            return true;
        }
        if let Some(&(kind, _)) = id
            .checked_sub(TOY_FIRST)
            .and_then(|index| OrnamentKind::ALL.get(index as usize))
        {
            if self.pane == STRAND_PANE
                || !Reward::ornament_available(kind, app.settings.squirrel_days.len())
            {
                return true;
            }
            self.cancel_strand();
            self.add_ornament(app, Ornament::new(kind, 0.5, 0.53), true);
            return true;
        }
        let mode = if id == REWARD_LIGHT {
            Some(Garland::Fireflies)
        } else {
            id.checked_sub(MODE_FIRST)
                .and_then(|index| Garland::ALL.get(index as usize))
                .map(|&(mode, _)| mode)
        };
        if let Some(mode) = mode {
            if mode == Garland::Fireflies
                && !Reward::Fireflies.unlocked(app.settings.squirrel_days.len())
            {
                return true;
            }
            self.cancel_strand();
            self.save_undo(app);
            let design = app.settings.design_mut();
            design.mode = mode;
            design.animate = mode != Garland::Steady;
            if mode == Garland::Steady {
                self.preview_started = None;
                self.motion_caption();
            }
            if mode == Garland::Fireflies {
                if design.brightness == 0 {
                    design.brightness = 75;
                }
                self.preview_started = Some(Instant::now());
                self.motion_caption();
                if id == REWARD_LIGHT {
                    self.pane = LIGHT_PANE;
                    self.update_visibility();
                }
            }
            self.sync_design(app);
            self.changed(app);
            return true;
        }
        match id {
            DARK_SETTINGS => {
                app.settings.dark_settings = !app.settings.dark_settings;
                self.apply_palette(app.settings.dark_settings);
                app.save();
                self.status(app.settings_error.as_deref().unwrap_or(""));
                return true;
            }
            SHOW_QUICK | SHOW_DESIGN | QUICK_EDIT | QUICK_SQUIRREL | SHOW_OFFICE => {
                self.cancel_strand();
                self.sync_strands(app.settings.design());
                if id == QUICK_SQUIRREL {
                    self.pane = SCENE_PANE;
                    self.sync_squirrel(app);
                }
                self.set_page(match id {
                    SHOW_QUICK => QUICK_PAGE,
                    SHOW_OFFICE => OFFICE_PAGE,
                    _ => DESIGN_PAGE,
                });
                if self.page != DESIGN_PAGE {
                    self.preview_started = None;
                    self.motion_caption();
                }
                if self.has_preview() {
                    self.refresh(app);
                }
                self.sync_desktop(app);
                self.sync_preview_timer(app);
                if id == QUICK_SQUIRREL {
                    unsafe { SetFocus(self.hwnd(SQUIRREL)) };
                }
                return true;
            }
            MOVE_TREE => {
                app.set_position_editing(!app.editing_position);
                self.sync_desktop(app);
                self.sync_squirrel_pack(app);
                return true;
            }
            HOUR_HIDE => {
                let command = if app.settings.hidden {
                    crate::MENU_VISIBILITY
                } else {
                    crate::MENU_HIDE_HOUR
                };
                app.command(command);
                self.sync_desktop(app);
                self.sync_squirrel_pack(app);
                return true;
            }
            SHOW_LOOKS | SHOW_TOYS | TOY_CATEGORY | SHOW_REWARDS => {
                if id == SHOW_REWARDS {
                    self.select(TOY_CATEGORY, REWARD_CATEGORY);
                }
                self.gallery = if id == SHOW_LOOKS {
                    LOOKS_PAGE
                } else {
                    match self.selected(TOY_CATEGORY) {
                        1 => GLASS_PAGE,
                        2 => TEXTURE_PAGE,
                        3 => COASTAL_PAGE,
                        REWARD_CATEGORY => REWARD_PAGE,
                        _ => TOYS_PAGE,
                    }
                };
                self.update_visibility();
                return true;
            }
            SHOW_LIGHTS | SHOW_TOY | SHOW_SCENE | SHOW_STRANDS => {
                self.pane = match id {
                    SHOW_TOY => TOY_PANE,
                    SHOW_SCENE => SCENE_PANE,
                    SHOW_STRANDS => STRAND_PANE,
                    _ => LIGHT_PANE,
                };
                self.cancel_strand();
                if self.pane == STRAND_PANE {
                    self.dragging = false;
                    self.topper_grab = None;
                    self.gallery_drag = None;
                    self.gallery_preview = None;
                    if std::mem::take(&mut self.drag_changed) {
                        self.changed(app);
                    }
                }
                self.sync_toy_catalog(app);
                self.sync_strands(app.settings.design());
                self.sync_squirrel_pack(app);
                self.update_visibility();
                self.render_preview(app);
                return true;
            }
            STRAND_ADD | STRAND_REDRAW => {
                let design = app.settings.design();
                if self.drawing_strand && id == STRAND_ADD {
                    self.cancel_strand();
                } else if (id == STRAND_REDRAW && design.strands.get(self.strand_index).is_some())
                    || id == STRAND_ADD
                {
                    self.drawing_strand = true;
                    self.replacing_strand = id == STRAND_REDRAW;
                    self.strand_points.clear();
                }
                self.sync_strands(design);
                self.render_preview(app);
                return true;
            }
            STRAND_SELECT => {
                self.cancel_strand();
                self.strand_index = self.selected(STRAND_SELECT);
                self.sync_strands(app.settings.design());
                self.render_preview(app);
                return true;
            }
            STRAND_REMOVE | STRAND_COLOR | STRAND_MODE => {
                self.cancel_strand();
                if app
                    .settings
                    .design()
                    .strands
                    .get(self.strand_index)
                    .is_none()
                {
                    return true;
                }
                let strand_mode = self
                    .selected(STRAND_MODE)
                    .checked_sub(1)
                    .and_then(|index| Garland::ALL.get(index))
                    .map(|&(mode, _)| mode);
                if id == STRAND_MODE
                    && strand_mode == Some(Garland::Fireflies)
                    && !Reward::Fireflies.unlocked(app.settings.squirrel_days.len())
                {
                    self.sync_strands(app.settings.design());
                    self.status(&format!(
                        "Светлячки откроются на {}-й день угощений.",
                        Reward::Fireflies.day()
                    ));
                    return true;
                }
                self.save_undo(app);
                let strands = &mut app.settings.design_mut().strands;
                match id {
                    STRAND_REMOVE => {
                        strands.remove(self.strand_index);
                    }
                    STRAND_COLOR => {
                        strands[self.strand_index].lights = self
                            .selected(STRAND_COLOR)
                            .checked_sub(1)
                            .and_then(|index| Lights::ALL.get(index))
                            .map(|&(lights, _)| lights);
                    }
                    _ => {
                        strands[self.strand_index].mode = strand_mode;
                    }
                }
                self.sync_design(app);
            }
            ZOOM | DAYLIGHT => {
                if id == ZOOM {
                    self.actual_zoom = !self.actual_zoom;
                    self.set_text(
                        ZOOM,
                        if self.actual_zoom {
                            "Увеличить превью"
                        } else {
                            "Размер на экране"
                        },
                    );
                } else {
                    self.daylight = !self.daylight;
                    self.stage = None;
                    self.set_text(
                        DAYLIGHT,
                        if self.daylight {
                            "Тёмный фон"
                        } else {
                            "Светлый фон"
                        },
                    );
                }
                self.refresh(app);
                self.redraw_tiles();
                return true;
            }
            PLAY | STRAND_PLAY => {
                if !app.settings.design().lights_move() {
                    return true;
                }
                self.preview_started = if self.preview_started.is_none() {
                    Some(Instant::now())
                } else {
                    None
                };
                self.motion_caption();
                self.sync_preview_timer(app);
                self.render_preview(app);
                return true;
            }
            CLOSE => {
                if self.range_drag.take().is_some() {
                    self.changed(app);
                }
                if app.editing_position {
                    app.set_position_editing(false);
                }
                return false;
            }
            APPLY => {
                self.save_office(app);
                return true;
            }
            REMINDER_LIST if event == LBN_SELCHANGE => {
                let list = self.hwnd(REMINDER_LIST);
                let raw = unsafe { SendMessageW(list, LB_GETCURSEL, 0, 0) };
                let selected = usize::try_from(raw).ok();
                if selected != self.active_reminder {
                    if self.capture_reminder() {
                        self.active_reminder = selected;
                        self.sync_reminders();
                        self.status("");
                    } else if let Some(index) = self.active_reminder {
                        unsafe {
                            SendMessageW(list, LB_SETCURSEL, index, 0);
                        }
                    }
                }
                return true;
            }
            REMINDER_ADD => {
                if self.capture_reminder() {
                    let free = (540..1440).chain(0..540).find(|minute| {
                        self.reminders
                            .iter()
                            .all(|reminder| reminder.hour * 60 + reminder.minute != *minute)
                    });
                    if let Some(minute) = free {
                        self.reminders.push(Reminder {
                            hour: minute / 60,
                            minute: minute % 60,
                            label: String::new(),
                            lunch: false,
                        });
                        self.active_reminder = Some(self.reminders.len() - 1);
                        self.sync_reminders();
                        self.status("Введите текст и время нового напоминания.");
                        unsafe {
                            SetFocus(self.hwnd(LABEL));
                        }
                    } else {
                        self.status("Все минуты суток уже заняты.");
                    }
                }
                return true;
            }
            REMINDER_REMOVE => {
                if let Some(index) = self.active_reminder {
                    self.reminders.remove(index);
                    self.active_reminder = self
                        .reminders
                        .len()
                        .checked_sub(1)
                        .map(|last| index.min(last));
                    self.sync_reminders();
                    self.status("");
                }
                return true;
            }
            SUPPORT if self.page == OFFICE_PAGE => {
                if !support::show_cards() {
                    self.status("Не удалось открыть окно поддержки.");
                }
                return true;
            }
            TEST_REMINDER => {
                if let Some(reminder) = self.read_reminder() {
                    self.status("");
                    app.preview_reminder(
                        &reminder,
                        button_checked(self.hwnd(FULL)),
                        button_checked(self.hwnd(SOUND)),
                        &self.reminder_screen(),
                    );
                }
                return true;
            }
            UNDO => {
                self.cancel_strand();
                let Some(previous) = self.history.pop() else {
                    return true;
                };
                self.set_text(NAME, "");
                app.settings.theme = previous.theme;
                app.settings.designs = previous.designs;
                self.selected_look = app.settings.current_builtin();
                self.active_ornament = None;
                self.preview_snow.reset();
                self.select_item(app);
                self.sync_design(app);
                unsafe {
                    EnableWindow(self.hwnd(UNDO), i32::from(!self.history.is_empty()));
                }
            }
            THEME => {
                self.set_text(NAME, "");
                self.cancel_strand();
                self.save_undo(app);
                app.settings.theme = if self.selected(THEME) == 0 {
                    Theme::Classic
                } else {
                    Theme::Retro
                };
                self.selected_look = None;
                self.active_ornament = None;
                self.preview_snow.reset();
                self.select_item(app);
                self.sync_design(app);
            }
            SAVED | SAVED_QUICK => {
                let Some(index) = self.selected(id).checked_sub(1) else {
                    return true;
                };
                let Some(saved) = app.settings.saved.get(index).cloned() else {
                    return true;
                };
                self.cancel_strand();
                self.save_undo(app);
                app.settings.theme = saved.theme;
                *app.settings.design_mut() = saved.design;
                self.set_text(NAME, &saved.name);
                self.selected_look = None;
                self.active_ornament = None;
                self.preview_snow.reset();
                self.select_item(app);
                self.sync_design(app);
                for combo in [SAVED, SAVED_QUICK] {
                    self.select(combo, index + 1);
                }
            }
            SAVE_SET => {
                let name = control_text(self.hwnd(NAME)).trim().to_owned();
                if name.is_empty() {
                    self.status("Введите название набора.");
                    return true;
                }
                let saved = SavedDesign {
                    name,
                    theme: app.settings.theme,
                    design: app.settings.design().clone(),
                };
                let previous = app.settings.saved.clone();
                let items = &mut app.settings.saved;
                let index = if let Some(index) =
                    items.iter().position(|item| item.name == saved.name)
                {
                    let text = format!(
                        "Заменить набор «{}»?\n\nДа — заменить.\nНет — ввести имя для копии.\nОтмена — ничего не менять.",
                        saved.name
                    );
                    let choice = unsafe {
                        MessageBoxW(
                            self.window,
                            wide(&text).as_ptr(),
                            wide("Сохранить набор").as_ptr(),
                            MB_YESNOCANCEL | MB_ICONQUESTION | MB_DEFBUTTON3,
                        )
                    };
                    if choice != IDYES {
                        if choice == IDNO {
                            self.set_text(NAME, "");
                            unsafe {
                                SetFocus(self.hwnd(NAME));
                            }
                            self.status("Введите имя копии и нажмите «Сохранить набор».");
                        }
                        return true;
                    }
                    items[index] = saved;
                    index
                } else if items.len() < 50 {
                    items.push(saved);
                    items.len() - 1
                } else {
                    self.status("Можно сохранить до 50 наборов. Выберите существующее название.");
                    return true;
                };
                if app.save() {
                    self.sync_saved(app);
                    for combo in [SAVED, SAVED_QUICK] {
                        self.select(combo, index + 1);
                    }
                    self.status("Набор сохранён");
                } else {
                    app.settings.saved = previous;
                    if let Some(message) = &app.settings_error {
                        self.status(message);
                    }
                }
                return true;
            }
            DUPLICATE | REMOVE | BEHIND => {
                let Some(index) = self.active_ornament else {
                    return true;
                };
                if app.settings.design().ornaments.get(index).is_none() {
                    return true;
                }
                if id == DUPLICATE {
                    self.add_ornament(app, app.settings.design().ornaments[index].clone(), true);
                    return true;
                }
                self.save_undo(app);
                let items = &mut app.settings.design_mut().ornaments;
                match id {
                    REMOVE => {
                        items.remove(index);
                        self.active_ornament = None;
                    }
                    BEHIND => items[index].behind = button_checked(self.hwnd(BEHIND)),
                    _ => {}
                }
                self.select_item(app);
            }
            TOPPER => {
                let Some(&(kind, _)) = Topper::ALL.get(self.selected(TOPPER)) else {
                    return true;
                };
                if kind == Topper::PolarStar
                    && !Reward::PolarStar.unlocked(app.settings.squirrel_days.len())
                {
                    self.select(
                        TOPPER,
                        Topper::ALL
                            .iter()
                            .position(|(topper, _)| *topper == app.settings.design().topper)
                            .unwrap_or_default(),
                    );
                    self.status(&format!(
                        "Полярная звезда откроется на {}-й день угощений.",
                        Reward::PolarStar.day()
                    ));
                    return true;
                }
                self.save_undo(app);
                app.settings.design_mut().topper = kind;
            }
            RESET_TOPPER => {
                self.save_undo(app);
                app.settings.design_mut().topper_offset = [0.0; 2];
                unsafe {
                    EnableWindow(self.hwnd(RESET_TOPPER), 0);
                }
            }
            SHAPE | STAND | PRESENTS | DIM_NEEDLES => {
                self.save_undo(app);
                let design = app.settings.design_mut();
                match id {
                    SHAPE => {
                        if let Some(&shape) = Silhouette::ALL.get(self.selected(SHAPE)) {
                            let scale = shape.branch_width() / design.silhouette.branch_width();
                            let fit = |x: f32| (0.5 + (x - 0.5) * scale).clamp(0.05, 0.95);
                            for item in &mut design.ornaments {
                                item.x = fit(item.x);
                            }
                            for point in design
                                .strands
                                .iter_mut()
                                .flat_map(|strand| &mut strand.points)
                            {
                                point[0] = fit(point[0]);
                            }
                            design.silhouette = shape;
                        }
                    }
                    STAND => {
                        if let Some(&stand) = Stand::ALL.get(self.selected(STAND)) {
                            design.stand = stand;
                        }
                    }
                    DIM_NEEDLES => design.dim_needles = button_checked(self.hwnd(DIM_NEEDLES)),
                    _ => design.presents = button_checked(self.hwnd(PRESENTS)),
                }
            }
            SQUIRREL => {
                if let Some(&mode) = SquirrelMode::ALL.get(self.selected(SQUIRREL)) {
                    app.set_squirrel_mode(mode);
                }
                self.sync_squirrel(app);
            }
            FEED => {
                app.feed_squirrel();
                self.status(app.settings_error.as_deref().unwrap_or(""));
                self.sync_squirrel(app);
                self.refresh(app);
                return true;
            }
            PACK_PRIMARY | PACK_FILE => {
                if id == PACK_PRIMARY {
                    app.download_or_preview_squirrel();
                } else {
                    app.choose_squirrel_pack(self.window);
                }
                self.sync_squirrel_pack(app);
                return true;
            }
            LIGHTS => {
                let Some(&(lights, _)) = Lights::ALL.get(self.selected(LIGHTS)) else {
                    return true;
                };
                self.save_undo(app);
                app.settings.design_mut().lights = lights;
            }
            CUSTOM_COLOR => {
                let Some(color) = self.choose_light(app) else {
                    return true;
                };
                self.save_undo(app);
                let design = app.settings.design_mut();
                design.custom_light = color;
                design.lights = Lights::Custom;
                self.select(LIGHTS, Lights::Custom.index());
            }
            DECEMBER | SNOW | QUICK_SNOW => {
                self.save_undo(app);
                if id == DECEMBER {
                    app.settings.design_mut().december_lights = button_checked(self.hwnd(DECEMBER));
                } else {
                    let snow = button_checked(self.hwnd(id));
                    app.settings.design_mut().snow = snow;
                    set_checked(self.hwnd(SNOW), snow);
                    set_checked(self.hwnd(QUICK_SNOW), snow);
                    unsafe {
                        EnableWindow(self.hwnd(SNOW_DENSITY), i32::from(snow));
                    }
                }
            }
            PLAQUE => app.settings.plaque = button_checked(self.hwnd(PLAQUE)),
            DETAIL => app.settings.detailed = button_checked(self.hwnd(DETAIL)),
            MONITOR => {
                if let Some(name) = self.displays.get(self.selected(MONITOR)) {
                    app.settings.monitor = name.clone();
                }
            }
            _ => return true,
        }
        self.changed(app);
        true
    }
}

impl Drop for Editor {
    fn drop(&mut self) {
        unsafe {
            set_window_long_ptr(self.window, GWLP_USERDATA, 0);
            DestroyWindow(self.window);
            DeleteObject(self.font);
            DeleteObject(self.small_font);
            DeleteObject(self.heading);
        }
    }
}

unsafe extern "system" fn toy_button(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _: usize,
    id: usize,
) -> LRESULT {
    if message == WM_LBUTTONDOWN {
        unsafe {
            SetFocus(window);
            SendMessageW(GetParent(window), GALLERY_DRAG, id, 0);
        }
        return 0;
    }
    unsafe { DefSubclassProc(window, message, wparam, lparam) }
}

unsafe extern "system" fn look_button(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _: usize,
    index: usize,
) -> LRESULT {
    let key = wparam as u16;
    let moves = matches!(key, VK_UP | VK_DOWN | VK_PRIOR | VK_NEXT | VK_HOME | VK_END);
    unsafe {
        match message {
            WM_GETDLGCODE if moves => {
                DefSubclassProc(window, message, wparam, lparam) | DLGC_WANTMESSAGE as LRESULT
            }
            WM_KEYDOWN if moves => {
                SendMessageW(GetParent(window), LOOK_NAVIGATE, index, key as LPARAM);
                0
            }
            WM_MOUSEWHEEL => SendMessageW(GetParent(window), message, wparam, lparam),
            WM_SETCURSOR => {
                SetCursor(LoadCursorW(null_mut(), IDC_HAND));
                1
            }
            WM_MOUSEMOVE | WM_MOUSELEAVE => {
                if message == WM_MOUSEMOVE {
                    let mut tracking = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: window,
                        dwHoverTime: 0,
                    };
                    TrackMouseEvent(&mut tracking);
                }
                InvalidateRect(window, null(), 0);
                DefSubclassProc(window, message, wparam, lparam)
            }
            _ => DefSubclassProc(window, message, wparam, lparam),
        }
    }
}

fn dark_slider(palette: &Palette, draw: &NMCUSTOMDRAW) -> Option<LRESULT> {
    if !std::ptr::eq(palette, &DARK)
        || draw.hdr.code != NM_CUSTOMDRAW
        || !matches!(
            draw.hdr.idFrom as u32,
            BRIGHTNESS | HALO | SPEED | ANGLE | TOY_SIZE | SNOW_DENSITY | STRAND_DENSITY
        )
    {
        return None;
    }
    if draw.dwDrawStage == CDDS_PREPAINT {
        return Some(CDRF_NOTIFYITEMDRAW as LRESULT);
    }
    if draw.dwDrawStage != CDDS_ITEMPREPAINT || draw.dwItemSpec != TBCD_CHANNEL as usize {
        return None;
    }
    let mut bounds = RECT::default();
    unsafe {
        SendMessageW(
            draw.hdr.hwndFrom,
            TBM_GETCHANNELRECT,
            0,
            (&mut bounds as *mut RECT) as LPARAM,
        );
    }
    let middle = (bounds.top + bounds.bottom) / 2;
    Editor::line(
        draw.hdc,
        &RECT {
            top: middle - 1,
            bottom: middle + 2,
            ..bounds
        },
        palette.line,
    );
    Some(CDRF_SKIPDEFAULT as LRESULT)
}

unsafe extern "system" fn procedure(
    window: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_ERASEBKGND {
        return 1;
    }
    // The editor owns this allocation until it clears GWLP_USERDATA before destroying the window.
    let chrome =
        unsafe { (GetWindowLongPtrW(window, GWLP_USERDATA) as *const WindowChrome).as_ref() };
    if let Some(chrome) = chrome {
        let colors = chrome.colors.get();
        if msg == WM_NOTIFY && lparam != 0 {
            let header = unsafe { &*(lparam as *const NMHDR) };
            if header.code == NM_CUSTOMDRAW
                && let Some(result) =
                    dark_slider(colors.palette, unsafe { &*(lparam as *const NMCUSTOMDRAW) })
            {
                return result;
            }
        }
        if matches!(
            msg,
            WM_CTLCOLORSTATIC | WM_CTLCOLORBTN | WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX
        ) {
            let mut bounds = RECT::default();
            unsafe {
                GetWindowRect(lparam as HWND, &mut bounds);
                let mut origin = POINT {
                    x: bounds.left,
                    y: bounds.top,
                };
                ScreenToClient(window, &mut origin);
                let in_shelf = matches!(chrome.page.get(), QUICK_PAGE | DESIGN_PAGE)
                    && origin.x < scale(224, chrome.dpi.get())
                    && (scale(59, chrome.dpi.get())..scale(667, chrome.dpi.get()))
                        .contains(&origin.y);
                let (brush, color) = if matches!(msg, WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX) {
                    (colors.field, colors.palette.field)
                } else if in_shelf {
                    (colors.shelf, colors.palette.shelf)
                } else {
                    (colors.paper, colors.palette.paper)
                };
                SetBkColor(wparam as HDC, color);
                let id = GetDlgCtrlID(lparam as HWND) as u32;
                let ink = if matches!(id, DESKTOP_HELP | TOY_EMPTY | SUPPORT_NOTE) {
                    colors.palette.muted
                } else {
                    colors.palette.ink
                };
                SetTextColor(wparam as HDC, ink);
                return brush as LRESULT;
            }
        }
    }
    let handled = with_app(|app| {
        let Some(mut editor) = app.editor.take() else {
            return false;
        };
        let (handled, keep) = match msg {
            WM_COMMAND => (
                true,
                editor.command(app, wparam as u16 as u32, (wparam >> 16) as u16 as u32),
            ),
            WM_PAINT | WM_PRINTCLIENT => {
                editor.paint(
                    app,
                    if msg == WM_PAINT {
                        null_mut()
                    } else {
                        wparam as HDC
                    },
                );
                (true, true)
            }
            WM_DRAWITEM if lparam != 0 => {
                editor.draw_tile(app, unsafe { &*(lparam as *const DRAWITEMSTRUCT) });
                (true, true)
            }
            WM_HSCROLL if lparam != 0 => {
                let id = unsafe { GetDlgCtrlID(lparam as HWND) } as u32;
                editor.slider_changed(app, id, wparam as u16 as u32);
                (true, true)
            }
            WM_VSCROLL if lparam as HWND == editor.hwnd(LOOK_SCROLL) => {
                editor.look_scrollbar(wparam);
                (true, true)
            }
            WM_MOUSEWHEEL => (editor.look_wheel(wparam, lparam), true),
            LOOK_NAVIGATE => {
                editor.navigate_looks(wparam, lparam as u16);
                (true, true)
            }
            WM_TIMER if wparam == PREVIEW_TIMER => {
                if !app.locked {
                    editor.render_preview(app);
                }
                editor.sync_preview_timer(app);
                (true, true)
            }
            WM_DPICHANGED if lparam != 0 => {
                let suggested = unsafe { *(lparam as *const RECT) };
                editor.change_dpi(app, (wparam & 0xffff) as u32, suggested);
                (true, true)
            }
            WM_SIZE => {
                editor.sync_preview_timer(app);
                (false, true)
            }
            WM_SETCURSOR
                if (lparam & 0xffff) == HTCLIENT as LPARAM
                    && editor.page == DESIGN_PAGE
                    && editor.pane != STRAND_PANE
                    && editor.gallery_drag.is_none() =>
            {
                let mut cursor = POINT::default();
                let hover = unsafe {
                    GetCursorPos(&mut cursor) != 0 && ScreenToClient(window, &mut cursor) != 0
                } && editor.topper_hit(app, editor.preview_point(app, cursor));
                let handled = editor.topper_grab.is_some() || hover;
                if handled {
                    unsafe {
                        SetCursor(LoadCursorW(null_mut(), IDC_HAND));
                    }
                }
                (handled, true)
            }
            GALLERY_DRAG => {
                editor.start_gallery_drag(app, wparam as u32);
                (true, true)
            }
            WM_CLOSE => (true, editor.command(app, CLOSE, BN_CLICKED)),
            WM_LBUTTONDOWN | WM_MOUSEMOVE | WM_LBUTTONUP | WM_CAPTURECHANGED => {
                editor.preview_pointer(app, msg, point_from(lparam));
                (true, true)
            }
            _ => (false, true),
        };
        if keep {
            app.editor = Some(editor);
        }
        handled
    })
    .unwrap_or(false);
    if handled {
        if msg == WM_DRAWITEM || msg == WM_SETCURSOR {
            1
        } else {
            0
        }
    } else {
        unsafe { DefWindowProcW(window, msg, wparam, lparam) }
    }
}
