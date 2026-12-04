#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod art;
mod editor;
mod model;
mod platform;
mod snow;
mod squirrel;
mod updates;

use art::Assets;
use chrono::{DateTime, Datelike, Duration as CalendarDuration, Local};
use image::{RgbaImage, imageops};
use model::{
    MAX_HEIGHT, MIN_HEIGHT, Placement, ReminderScreen, Scheduled, Settings, SquirrelMode,
    TREE_RATIO, Theme, countdown, wide,
};
use platform::{Monitor, Surface, monitor_for, point_from, scale, text};
use std::{
    cell::RefCell,
    error::Error,
    io,
    mem::size_of,
    path::PathBuf,
    ptr::{null, null_mut},
    sync::mpsc::{Receiver, TryRecvError},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{
        Diagnostics::Debug::MessageBeep, LibraryLoader::GetModuleHandleW, RemoteDesktop::*,
        Threading::CreateMutexW,
    },
    UI::{HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
};

const TRAY: u32 = WM_APP + 1;
const TRAY_KEY_SELECT: u32 = NIN_SELECT | NINF_KEY;
const CLOCK_TIMER: usize = 1;
const GLOW_TIMER: usize = 2;
const EFFECT_TIMER: usize = 3;
const SQUIRREL_TIMER: usize = 4;
const UPDATE_TIMER: usize = 5;
const MENU_SETTINGS: u32 = 1;
const MENU_POSITION: u32 = 2;
const MENU_VISIBILITY: u32 = 3;
const MENU_SNOOZE: u32 = 4;
const MENU_QUIET: u32 = 5;
const MENU_QUIT: u32 = 6;
const MENU_HIDE_HOUR: u32 = 7;
const MENU_FEED: u32 = 8;
const MENU_UPDATES: u32 = 9;
const MENU_AUTO_UPDATE: u32 = 10;
const MENU_RELEASE_PAGE: u32 = 11;
const MENU_CHECK_UPDATE: u32 = 12;
const CLASS_TREE: &str = "Elochka.Desktop";
const CLASS_EFFECT: &str = "Elochka.Effect";
const CLASS_SQUIRREL: &str = "Elochka.Squirrel";
const CLASS_SQUIRREL_BUBBLE: &str = "Elochka.SquirrelBubble";
const LAYERED: u32 = WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST;
const EFFECT_LENGTH: f32 = 2.10;

thread_local! { static APP: RefCell<Option<App>> = const { RefCell::new(None) }; }

pub(crate) fn with_app<T>(use_app: impl FnOnce(&mut App) -> T) -> Option<T> {
    APP.with(|cell| Some(use_app(cell.try_borrow_mut().ok()?.as_mut()?)))
}

struct InstanceLock(HANDLE);

impl Drop for InstanceLock {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}

struct TreeFrame {
    base: RgbaImage,
    frame: RgbaImage,
    lit: Option<RgbaImage>,
    light_stamp: Option<(u128, u32, bool)>,
    surface: Surface,
    label: Option<String>,
    december: u32,
}

#[derive(Clone, Copy)]
struct Edge {
    x: i32,
    y: i32,
}

#[derive(Clone, Copy)]
struct Resize {
    origin: POINT,
    original_height: u32,
    edge: Edge,
    max_height: f32,
    anchor: POINT,
    keep_left: bool,
    keep_top: bool,
}

#[derive(Clone, Copy)]
struct Move {
    grab: (f32, f32),
    position: POINT,
    changed: bool,
}

#[derive(Clone, Copy)]
enum Drag {
    Resize(Resize),
    Move(Move),
}

struct Effect {
    window: HWND,
    dim: HWND,
    surface: Surface,
    frame: RgbaImage,
    title: RgbaImage,
    x: i32,
    y: i32,
    start: Instant,
    full: bool,
    highlight_tree: bool,
    lunch: bool,
}

struct SquirrelTarget {
    window: HWND,
    surface: Option<Surface>,
    mask: RgbaImage,
    position: POINT,
    pressed: bool,
}

impl SquirrelTarget {
    fn new(instance: HINSTANCE, owner: HWND) -> Option<Self> {
        let window = unsafe {
            CreateWindowExW(
                LAYERED,
                wide(CLASS_SQUIRREL).as_ptr(),
                wide("Угостить белочку").as_ptr(),
                WS_POPUP,
                0,
                0,
                1,
                1,
                owner,
                null_mut(),
                instance,
                null(),
            )
        };
        (!window.is_null()).then(|| Self {
            window,
            surface: None,
            mask: RgbaImage::new(0, 0),
            position: POINT::default(),
            pressed: false,
        })
    }

    fn show(&mut self, sprite: &art::PositionedSprite, origin: POINT) -> bool {
        let position = POINT {
            x: origin.x + sprite.x,
            y: origin.y + sprite.y,
        };
        let image = &sprite.image;
        let visible = unsafe { IsWindowVisible(self.window) != 0 };
        if visible
            && self.position.x == position.x
            && self.position.y == position.y
            && self.mask == *image
        {
            return true;
        }
        if self.mask.dimensions() != image.dimensions() || self.surface.is_none() {
            self.surface = Surface::new(image.width() as i32, image.height() as i32).ok();
        }
        let Some(surface) = &mut self.surface else {
            self.hide();
            return false;
        };
        surface.load(image);
        surface.overlay(self.window, position.x, position.y, 255);
        self.mask.clone_from(image);
        self.position = position;
        if !visible {
            unsafe {
                ShowWindow(self.window, SW_SHOWNOACTIVATE);
            }
        }
        true
    }

    fn hit(&self, point: POINT) -> bool {
        self.mask
            .get_pixel_checked(point.x as u32, point.y as u32)
            .is_some_and(|pixel| pixel[3] != 0)
    }

    fn hovered(&self, cursor: POINT) -> bool {
        (unsafe { IsWindowVisible(self.window) != 0 })
            && self.hit(POINT {
                x: cursor.x - self.position.x,
                y: cursor.y - self.position.y,
            })
    }

    fn hide(&mut self) {
        self.pressed = false;
        unsafe {
            if GetCapture() == self.window {
                ReleaseCapture();
            }
            if IsWindowVisible(self.window) != 0 {
                ShowWindow(self.window, SW_HIDE);
            }
        }
    }
}

impl Drop for SquirrelTarget {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.window);
        }
    }
}

struct SquirrelBubble {
    window: HWND,
    surface: Option<Surface>,
    last_view: Option<(squirrel::BubbleLayout, &'static str, bool)>,
}

impl SquirrelBubble {
    fn new(instance: HINSTANCE, owner: HWND) -> Option<Self> {
        let window = create_popup(instance, CLASS_SQUIRREL_BUBBLE, owner, 0, 0, 1, 1).ok()?;
        Some(Self {
            window,
            surface: None,
            last_view: None,
        })
    }

    fn show(&mut self, layout: squirrel::BubbleLayout, phrase: &'static str, hungry: bool) {
        let view = (layout, phrase, hungry);
        if self.last_view != Some(view) {
            if self.surface.as_ref().is_none_or(|surface| {
                surface.width != layout.width || surface.height != layout.height
            }) {
                self.surface = Surface::new(layout.width, layout.height).ok();
            }
            let Some(surface) = &mut self.surface else {
                self.hide();
                self.last_view = None;
                return;
            };
            surface.load(&art::squirrel_bubble(layout, phrase, hungry));
            surface.overlay(self.window, layout.x, layout.y, 255);
            self.last_view = Some(view);
        }
        unsafe {
            if IsWindowVisible(self.window) == 0 {
                ShowWindow(self.window, SW_SHOWNOACTIVATE);
            }
        }
    }

    fn hide(&self) {
        unsafe {
            if IsWindowVisible(self.window) != 0 {
                ShowWindow(self.window, SW_HIDE);
            }
        }
    }
}

impl Drop for SquirrelBubble {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.window);
        }
    }
}

pub(crate) struct App {
    instance: HINSTANCE,
    window: HWND,
    icon: HICON,
    taskbar_created: u32,
    pub(crate) settings: Settings,
    pub(crate) settings_error: Option<String>,
    settings_path: PathBuf,
    pub(crate) assets: Assets,
    tree: Option<TreeFrame>,
    snowfall: snow::Snowfall,
    squirrel: squirrel::Squirrel,
    squirrel_target: Option<SquirrelTarget>,
    squirrel_bubble: Option<SquirrelBubble>,
    monitor: Monitor,
    editing_position: bool,
    drag: Option<Drag>,
    clock_started: Instant,
    next: Option<Scheduled>,
    snooze: Option<Scheduled>,
    fired: [Option<chrono::NaiveDate>; 3],
    locked: bool,
    quiet_until: Option<Instant>,
    hidden_until: Option<Instant>,
    last: Option<(usize, Instant)>,
    effect: Option<Effect>,
    pub(crate) editor: Option<editor::Editor>,
    update_work: Option<Receiver<updates::Work>>,
}

impl App {
    fn run(startup: &updates::Startup) -> Result<(), Box<dyn Error>> {
        if matches!(startup, updates::Startup::Normal) && updates::launching_update() {
            return Ok(());
        }
        unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        let lock = unsafe { CreateMutexW(null(), 0, wide("Local\\Elochka.Desktop").as_ptr()) };
        if lock.is_null() {
            return Err(io::Error::last_os_error().into());
        }
        let already_running = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
        let _lock = InstanceLock(lock);
        let instance = unsafe { GetModuleHandleW(null()) };
        if already_running {
            let prior = unsafe { FindWindowW(wide(CLASS_TREE).as_ptr(), null()) };
            if !prior.is_null() {
                unsafe { PostMessageW(prior, TRAY, 0, NIN_SELECT as LPARAM) };
            }
            return Ok(());
        }
        let settings_path = model::config_path()?;
        let first_launch = !settings_path.exists();
        let (settings, settings_error) = Settings::load(&settings_path);
        let assets = Assets::load()?;
        let monitor = monitor_for(&settings.monitor);
        let mut icon_surface = Surface::new(32, 32)?;
        icon_surface.load(&assets.compose(32, 32, Theme::Classic, settings.design()));
        let icon = icon_surface.icon();
        let icon = if icon.is_null() {
            unsafe { LoadIconW(null_mut(), IDI_APPLICATION) }
        } else {
            icon
        };
        register(instance, CLASS_TREE, Some(tree_proc), icon, null_mut())?;
        register(instance, CLASS_EFFECT, Some(DefWindowProcW), icon, unsafe {
            GetStockObject(BLACK_BRUSH)
        })?;
        register(
            instance,
            CLASS_SQUIRREL,
            Some(squirrel_proc),
            icon,
            null_mut(),
        )?;
        register(
            instance,
            CLASS_SQUIRREL_BUBBLE,
            Some(DefWindowProcW),
            icon,
            null_mut(),
        )?;
        editor::register_window(instance, icon)?;
        let window = create_popup(instance, CLASS_TREE, null_mut(), 0, 0, 1, 1)?;
        let mut app = Self {
            instance,
            window,
            icon,
            taskbar_created: unsafe { RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()) },
            settings,
            settings_error,
            settings_path,
            assets,
            tree: None,
            snowfall: snow::Snowfall::default(),
            squirrel: squirrel::Squirrel::new(Local::now().num_days_from_ce() as usize),
            squirrel_target: None,
            squirrel_bubble: None,
            monitor,
            editing_position: false,
            drag: None,
            clock_started: Instant::now(),
            next: None,
            snooze: None,
            fired: [None; 3],
            locked: false,
            quiet_until: None,
            hidden_until: None,
            last: None,
            effect: None,
            editor: None,
            update_work: None,
        };
        app.restore_clock();
        APP.with(|cell| *cell.borrow_mut() = Some(app));
        with_app(|app| {
            app.add_tray();
            unsafe { WTSRegisterSessionNotification(app.window, NOTIFY_FOR_THIS_SESSION) };
            app.refresh_tree(true);
            app.sync_glow_timer();
            if first_launch {
                app.save();
                app.open_editor();
            }
            app.check_updates_if_due(Local::now().timestamp());
        });
        startup.started()?;
        let mut message = MSG::default();
        loop {
            let result = unsafe { GetMessageW(&mut message, null_mut(), 0, 0) };
            if result <= 0 {
                APP.with(|cell| cell.borrow_mut().take());
                return if result == 0 {
                    Ok(())
                } else {
                    Err(io::Error::last_os_error().into())
                };
            }
            let editor = with_app(|app| app.editor.as_ref().map(|editor| editor.window)).flatten();
            if editor.is_some_and(|window| unsafe { IsDialogMessageW(window, &message) } != 0) {
                continue;
            }
            unsafe {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
    }

    pub(crate) fn save(&mut self) -> bool {
        match self.settings.save(&self.settings_path) {
            Ok(()) => {
                self.settings_error = None;
                true
            }
            Err(error) => {
                self.settings_error = Some(format!("Не удалось сохранить настройки. {error}"));
                false
            }
        }
    }

    pub(crate) fn settings_changed(&mut self) {
        self.monitor = monitor_for(&self.settings.monitor);
        self.restore_clock();
        self.refresh_tree(true);
        self.sync_glow_timer();
        self.update_tray();
    }

    pub(crate) fn decorate(&self, image: &mut RgbaImage, now: DateTime<Local>) {
        if self.settings.squirrel != SquirrelMode::Off && self.settings.squirrel_days.len() >= 14 {
            art::squirrel_nest(image, self.settings.design().silhouette);
        }
        if !self.settings.plaque {
            return;
        }
        let retro = self.settings.theme == Theme::Retro;
        let (x, y, width, height) = art::plaque(image, retro);
        let edge = height / 5 + (height / 8).max(1) + 2;
        let inset = (height / 14).max(2);
        let title_h = height * 38 / 100;
        let gap = (height / 21).max(1);
        let bounds = |top, bottom| RECT {
            left: x + edge,
            right: x + width - edge,
            top,
            bottom,
        };
        let draw = |image: &mut RgbaImage, value: &str, area, face, maximum, color, bold| {
            let size = platform::fit_font_size(value, area, face, maximum, bold);
            text(image, value, area, face, size, color, bold);
        };
        let value = countdown(now, self.settings.detailed);
        let face = if retro { "Consolas" } else { "Cambria" };
        if value.starts_with('С') {
            draw(
                image,
                &value,
                bounds(y + inset, y + height - inset),
                face,
                (height * 40 / 100).max(9),
                [255, 238, 196, 255],
                true,
            );
        } else {
            let row_end = y + inset + title_h;
            draw(
                image,
                "До Нового года",
                bounds(y + inset, row_end),
                "Segoe UI",
                (height * 30 / 100).max(9),
                [255, 229, 183, 255],
                true,
            );
            draw(
                image,
                &value,
                bounds(row_end + gap, y + height - inset),
                face,
                (height * 47 / 100).max(10),
                [255, 240, 200, 255],
                true,
            );
        }
    }

    fn tree_size(&self) -> (i32, i32) {
        let area = self.monitor.work;
        let padding = self.inset() * 2;
        let maximum = (area.bottom - area.top - padding)
            .min(((area.right - area.left - padding) as f32 / TREE_RATIO) as i32);
        let height = scale(self.settings.height as i32, self.monitor.dpi).min(maximum.max(1));
        (((height as f32 * TREE_RATIO).round() as i32).max(1), height)
    }

    fn inset(&self) -> i32 {
        scale(9, self.monitor.dpi)
    }

    fn tree_position(&self, size: (i32, i32)) -> POINT {
        if let Some(Drag::Move(drag)) = self.drag {
            return drag.position;
        }
        self.settings
            .placement
            .origin(self.monitor.work, self.inset(), size)
    }

    fn refresh_tree(&mut self, rebuild: bool) {
        if self.settings.hidden || self.hidden_until.is_some() {
            unsafe { ShowWindow(self.window, SW_HIDE) };
            if let Some(bubble) = &self.squirrel_bubble {
                bubble.hide();
            }
            if let Some(target) = &mut self.squirrel_target {
                target.hide();
            }
            self.tree = None;
            if self.settings.hidden {
                self.snowfall.reset();
            }
            return;
        }
        let (width, height) = self.tree_size();
        let position = self.tree_position((width, height));
        let now = Local::now();
        if rebuild || self.tree.is_none() {
            let mut base = self.assets.compose(
                width as u32,
                height as u32,
                self.settings.theme,
                self.settings.design(),
            );
            self.decorate(&mut base, now);
            if let Ok(surface) = Surface::new(width, height) {
                self.tree = Some(TreeFrame {
                    frame: base.clone(),
                    surface,
                    base,
                    lit: None,
                    light_stamp: None,
                    label: self
                        .settings
                        .plaque
                        .then(|| countdown(now, self.settings.detailed)),
                    december: model::december_day(now),
                });
            }
        }
        let Some(scene) = &mut self.tree else {
            return;
        };
        if scene.surface.height != height || scene.surface.width != width {
            let Ok(surface) = Surface::new(width, height) else {
                return;
            };
            scene.surface = surface;
            scene.frame = RgbaImage::new(width as u32, height as u32);
            scene.lit = None;
            scene.light_stamp = None;
        }
        let design = self.settings.design();
        scene.december = model::december_day(now);
        let elapsed = self.clock_started.elapsed();
        let highlight = self
            .effect
            .as_ref()
            .is_some_and(|effect| effect.highlight_tree);
        if design.snow
            && !self.editing_position
            && scene.base.dimensions() == scene.frame.dimensions()
            && (design.brightness > 0 || design.december_lights && scene.december > 0)
        {
            // Snow advances every frame. Restore separately cached lights at their own cadence.
            let phase = if design.lights_move() {
                elapsed.as_millis() / 83
            } else {
                0
            };
            let stamp = (phase, scene.december, highlight);
            let lit = scene.lit.get_or_insert_with(|| scene.base.clone());
            if scene.light_stamp != Some(stamp) {
                lit.as_mut().copy_from_slice(scene.base.as_raw());
                art::glow(
                    lit,
                    design,
                    self.settings.theme,
                    Some(elapsed.as_secs_f32()),
                    scene.december,
                    highlight,
                );
                scene.light_stamp = Some(stamp);
            }
            scene.frame.as_mut().copy_from_slice(lit.as_raw());
        } else {
            if scene.base.dimensions() == scene.frame.dimensions() {
                scene.frame.as_mut().copy_from_slice(scene.base.as_raw());
            } else {
                let filter = if self.settings.theme == Theme::Retro {
                    imageops::FilterType::Nearest
                } else {
                    imageops::FilterType::Triangle
                };
                scene.frame = imageops::resize(&scene.base, width as u32, height as u32, filter);
            }
            art::glow(
                &mut scene.frame,
                design,
                self.settings.theme,
                Some(elapsed.as_secs_f32()),
                scene.december,
                highlight,
            );
        }
        if design.snow {
            self.snowfall.draw(
                &mut scene.frame,
                Instant::now(),
                self.settings.plaque,
                !self.editing_position,
                design.snow_density,
            );
        } else {
            self.snowfall.reset();
        }
        let mut target_visible = false;
        let mut speech = None;
        let now = Instant::now();
        if self.settings.squirrel != SquirrelMode::Off
            && !self.editing_position
            && !self.locked
            && !self.effect.as_ref().is_some_and(|effect| effect.full)
            && let Some(pose) = self.squirrel.pose(design.silhouette, now)
        {
            use squirrel::Mood;
            let theme = self.settings.theme;
            let sprite = if let Some(classic_pose) =
                self.squirrel.classic_pose(theme, design.silhouette, now)
            {
                self.assets
                    .classic_squirrel(width as u32, height as u32, classic_pose)
            } else {
                self.assets
                    .squirrel(width as u32, height as u32, pose, theme)
            };
            if pose.mood == Mood::Hungry && pose.opacity >= 0.27 {
                if self.squirrel_target.is_none() {
                    self.squirrel_target = SquirrelTarget::new(self.instance, self.window);
                }
                target_visible = self
                    .squirrel_target
                    .as_mut()
                    .is_some_and(|target| target.show(&sprite, position));
            }
            if let Some(phrase) = pose.phrase
                && (target_visible
                    || pose.mood == Mood::Eating && pose.frame == 3 && pose.opacity >= 0.27)
            {
                let (x, y) = (position.x + sprite.x, position.y + sprite.y);
                let pet = RECT {
                    left: x,
                    top: y,
                    right: x + sprite.image.width() as i32,
                    bottom: y + sprite.image.height() as i32,
                };
                let hungry = pose.mood == Mood::Hungry;
                let layout = squirrel::BubbleLayout::new(
                    self.monitor.work,
                    pet,
                    self.monitor.dpi,
                    height,
                    phrase,
                    hungry,
                );
                speech = Some((layout, phrase, hungry));
            }
            if !target_visible {
                imageops::overlay(
                    &mut scene.frame,
                    &sprite.image,
                    i64::from(sprite.x),
                    i64::from(sprite.y),
                );
            }
        }
        if !target_visible && let Some(target) = &mut self.squirrel_target {
            target.hide();
        }
        if self.editing_position {
            for pixel in scene.frame.pixels_mut() {
                if pixel[3] == 0 {
                    *pixel = image::Rgba([31, 22, 18, 1]);
                }
            }
            art::resize_outline(&mut scene.frame);
        }
        scene.surface.load(&scene.frame);
        scene
            .surface
            .overlay(self.window, position.x, position.y, 255);
        unsafe {
            if IsWindowVisible(self.window) == 0 {
                ShowWindow(self.window, SW_SHOWNOACTIVATE);
            }
        }
        if let Some((layout, phrase, hungry)) = speech {
            if self.squirrel_bubble.is_none() {
                self.squirrel_bubble = SquirrelBubble::new(self.instance, self.window);
            }
            if let Some(bubble) = &mut self.squirrel_bubble {
                bubble.show(layout, phrase, hungry);
            }
        } else if let Some(bubble) = &self.squirrel_bubble {
            bubble.hide();
        }
    }

    fn sync_glow_timer(&self) {
        let design = self.settings.design();
        unsafe {
            let lights_move = design.lights_move();
            let hidden = self.settings.hidden || self.hidden_until.is_some();
            if hidden || self.editing_position || !(lights_move || design.snow) {
                KillTimer(self.window, GLOW_TIMER);
            } else {
                SetTimer(
                    self.window,
                    GLOW_TIMER,
                    if design.snow {
                        snow::frame_interval(self.tree_size().1)
                    } else {
                        128
                    },
                    None,
                );
            }
            if hidden
                || self.editing_position
                || self.locked
                || self.settings.squirrel == SquirrelMode::Off
            {
                KillTimer(self.window, SQUIRREL_TIMER);
            } else {
                SetTimer(
                    self.window,
                    SQUIRREL_TIMER,
                    if self
                        .squirrel
                        .classic_pose(self.settings.theme, design.silhouette, Instant::now())
                        .is_some_and(|pose| pose.clip == squirrel::ClassicClip::Jump)
                    {
                        32
                    } else if self.squirrel.active() {
                        56
                    } else {
                        180
                    },
                    None,
                );
            }
        }
    }

    fn squirrel_tick(&mut self) {
        if self.settings.squirrel == SquirrelMode::Off
            || self.locked
            || self.editing_position
            || self.settings.hidden
            || self.hidden_until.is_some()
        {
            return;
        }
        let mut point = POINT::default();
        let cursor = unsafe { GetCursorPos(&mut point) != 0 };
        let over_tree = cursor
            && self.tree.as_ref().is_some_and(|scene| {
                let origin = self.tree_position(self.tree_size());
                scene
                    .base
                    .get_pixel_checked((point.x - origin.x) as u32, (point.y - origin.y) as u32)
                    .is_some_and(|pixel| pixel[3] >= 128)
            });
        let over_pet = cursor
            && self
                .squirrel_target
                .as_ref()
                .is_some_and(|target| target.hovered(point));
        let was_active = self.squirrel.active();
        let today = Local::now().format("%Y-%m-%d").to_string();
        let changed = self.squirrel.poll(
            self.settings.squirrel,
            over_tree,
            over_pet,
            Instant::now(),
            self.settings.squirrel_days.len(),
            self.settings.squirrel_days.contains(&today),
        );
        if self.squirrel.active() || changed {
            self.refresh_tree(false);
        }
        if was_active != self.squirrel.active() {
            self.sync_glow_timer();
        }
    }

    pub(crate) fn feed_squirrel(&mut self) {
        if self.settings.squirrel == SquirrelMode::Off {
            return;
        }
        let today = Local::now().format("%Y-%m-%d").to_string();
        if self.settings.squirrel_days.insert(today) {
            self.save();
        }
        if !self.settings.hidden
            && self.hidden_until.is_none()
            && !self.locked
            && !self.editing_position
        {
            self.squirrel
                .feed(Instant::now(), self.settings.squirrel_days.len());
            self.refresh_tree(true);
            self.sync_glow_timer();
        }
        if let Some(editor) = &self.editor {
            editor.sync_squirrel(self);
        }
    }

    pub(crate) fn set_squirrel_mode(&mut self, mode: SquirrelMode) {
        if self.settings.squirrel != mode {
            self.settings.squirrel = mode;
            self.squirrel.reset();
        }
    }

    fn set_position_editing(&mut self, active: bool) {
        if active {
            self.settings.hidden = false;
            self.hidden_until = None;
            self.squirrel.reset();
        }
        self.end_drag();
        self.editing_position = active;
        unsafe {
            let style = if active {
                LAYERED & !WS_EX_NOACTIVATE
            } else {
                LAYERED | WS_EX_TRANSPARENT
            };
            SetWindowLongPtrW(self.window, GWL_EXSTYLE, style as isize);
            SetWindowPos(
                self.window,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOACTIVATE | SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE,
            );
        }
        self.refresh_tree(true);
        self.sync_glow_timer();
        if !active {
            self.save();
        }
        if let Some(editor) = &self.editor {
            editor.sync_desktop(self);
        }
    }

    fn edge(&self, point: POINT) -> Option<Edge> {
        let grip = scale(10, self.monitor.dpi);
        let (width, height) = self.tree_size();
        let side = |position, length| {
            if position < grip {
                -1
            } else if position >= length - grip {
                1
            } else {
                0
            }
        };
        let edge = Edge {
            x: side(point.x, width),
            y: side(point.y, height),
        };
        (edge.x != 0 || edge.y != 0).then_some(edge)
    }

    fn begin_drag(&mut self, point: POINT) {
        if !self.editing_position || self.drag.is_some() {
            return;
        }
        let (width, height) = self.tree_size();
        let position = self.tree_position((width, height));
        let mut cursor = POINT::default();
        unsafe {
            if GetCursorPos(&mut cursor) == 0 {
                return;
            }
            SetCapture(self.window);
        }
        self.drag = Some(match self.edge(point) {
            Some(edge) => {
                let work = self.monitor.work;
                let inset = self.inset();
                let right = position.x + width;
                let bottom = position.y + height;
                let keep_left =
                    edge.x > 0 || edge.x == 0 && position.x - work.left < work.right - right;
                let keep_top =
                    edge.y > 0 || edge.y == 0 && position.y - work.top < work.bottom - bottom;
                let (anchor_x, room_x) = if keep_left {
                    (position.x, work.right - position.x)
                } else {
                    (right, right - work.left)
                };
                let (anchor_y, room_y) = if keep_top {
                    (position.y, work.bottom - position.y)
                } else {
                    (bottom, bottom - work.top)
                };
                let vertical = room_y - inset;
                let horizontal = (room_x - inset) as f32 / TREE_RATIO;
                let max_height = (horizontal.min(vertical as f32) * 96.0 / self.monitor.dpi as f32)
                    .clamp(MIN_HEIGHT as f32, MAX_HEIGHT as f32);
                Drag::Resize(Resize {
                    origin: cursor,
                    original_height: (height as f32 * 96.0 / self.monitor.dpi as f32).round()
                        as u32,
                    edge,
                    max_height,
                    anchor: POINT {
                        x: anchor_x,
                        y: anchor_y,
                    },
                    keep_left,
                    keep_top,
                })
            }
            None => Drag::Move(Move {
                grab: (
                    point.x as f32 / width as f32,
                    point.y as f32 / height as f32,
                ),
                position,
                changed: false,
            }),
        });
    }

    fn drag_tree(&mut self) {
        let Some(drag) = self.drag else {
            return;
        };
        let mut point = POINT::default();
        if unsafe { GetCursorPos(&mut point) } == 0 {
            return;
        }
        match drag {
            Drag::Resize(resize) => self.drag_resize(resize, point),
            Drag::Move(movement) => self.drag_move(movement, point),
        }
    }

    fn drag_resize(&mut self, drag: Resize, point: POINT) {
        let dx = ((point.x - drag.origin.x) * drag.edge.x) as f32;
        let dy = ((point.y - drag.origin.y) * drag.edge.y) as f32;
        let change = match (drag.edge.x, drag.edge.y) {
            (0, _) => dy,
            (_, 0) => dx / TREE_RATIO,
            _ => (dx * TREE_RATIO + dy) / (1.0 + TREE_RATIO * TREE_RATIO),
        } * 96.0
            / self.monitor.dpi as f32;
        let height = (drag.original_height as f32 + change)
            .round()
            .clamp(MIN_HEIGHT as f32, drag.max_height.round()) as u32;
        if height != self.settings.height {
            self.settings.height = height;
            let size = self.tree_size();
            let position = POINT {
                x: drag.anchor.x - if drag.keep_left { 0 } else { size.0 },
                y: drag.anchor.y - if drag.keep_top { 0 } else { size.1 },
            };
            self.settings.placement =
                Placement::from_origin(self.monitor.work, self.inset(), size, position);
            self.refresh_tree(false);
        }
    }

    fn drag_move(&mut self, mut drag: Move, point: POINT) {
        let original_size = self.tree_size();
        if !self.monitor.contains(point)
            && let Some(monitor) = Monitor::at(point)
        {
            drag.changed |= self.monitor.name != monitor.name;
            self.monitor = monitor;
        }
        let size = self.tree_size();
        let position = POINT {
            x: point.x - (drag.grab.0 * size.0 as f32).round() as i32,
            y: point.y - (drag.grab.1 * size.1 as f32).round() as i32,
        };
        let moved = drag.position.x != position.x || drag.position.y != position.y;
        drag.changed |= moved;
        drag.position = position;
        self.drag = Some(Drag::Move(drag));
        if size != original_size {
            self.refresh_tree(false);
        } else if moved {
            unsafe {
                SetWindowPos(
                    self.window,
                    null_mut(),
                    position.x,
                    position.y,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
        }
    }

    fn end_drag(&mut self) {
        let Some(drag) = self.drag.take() else {
            return;
        };
        unsafe {
            if GetCapture() == self.window {
                ReleaseCapture();
            }
        }
        if let Drag::Move(drag) = drag
            && drag.changed
        {
            self.settings.monitor.clone_from(&self.monitor.name);
            self.settings.placement = Placement::from_origin(
                self.monitor.work,
                self.inset(),
                self.tree_size(),
                drag.position,
            );
            self.save();
            if let Some(editor) = &mut self.editor {
                editor.sync_monitor(&self.monitor.name);
            }
        }
        self.refresh_tree(true);
    }

    fn display_changed(&mut self) {
        if self.drag.take().is_some() && unsafe { GetCapture() } == self.window {
            unsafe {
                ReleaseCapture();
            }
        }
        self.monitor = monitor_for(&self.settings.monitor);
        if let Some(editor) = &mut self.editor {
            editor.update_monitors(&self.monitor.name, &self.settings.reminder_screen);
        }
        self.refresh_tree(true);
        self.sync_glow_timer();
    }

    fn restore_clock(&mut self) {
        let now = Local::now();
        self.next = model::next_reminder(&self.settings, now);
        self.snooze = self
            .snooze
            .filter(|event| event.at > now && self.settings.reminders_enabled);
        self.arm_clock(now);
    }

    fn arm_clock(&self, now: DateTime<Local>) {
        let mut wait = model::until_next_minute(now);
        if let Some(deadline) = self.hidden_until {
            let remaining = deadline.saturating_duration_since(Instant::now());
            wait = wait.min((remaining.as_millis() + 1).min(60_000) as u32);
        }
        for event in [self.next, self.snooze].into_iter().flatten() {
            let ms = (event.at - now).num_milliseconds().clamp(10, 60_000) as u32;
            wait = wait.min(ms);
        }
        unsafe {
            SetTimer(self.window, CLOCK_TIMER, wait.max(10), None);
        }
    }

    fn clock(&mut self) {
        let now = Local::now();
        self.check_updates_if_due(now.timestamp());
        let due = |event: Option<Scheduled>| event.filter(|event| event.at <= now);
        if let Some(event) = due(self.next) {
            let slot = &mut self.fired[event.index];
            if *slot != Some(event.at.date_naive()) {
                *slot = Some(event.at.date_naive());
                if !self.locked && (now - event.at).num_seconds() <= 15 {
                    self.remind(event.index);
                }
            }
            self.next = model::next_reminder(&self.settings, now);
        }
        if let Some(event) = due(self.snooze) {
            self.snooze = None;
            if !self.locked && (now - event.at).num_seconds() <= 15 {
                self.remind(event.index);
            }
        }
        if self
            .hidden_until
            .is_some_and(|deadline| Instant::now() >= deadline)
        {
            self.hidden_until = None;
            self.refresh_tree(true);
            self.sync_glow_timer();
            if let Some(editor) = &self.editor {
                editor.sync_desktop(self);
            }
        }
        if !self.editing_position
            && let Some(tree) = &self.tree
        {
            let current = self
                .settings
                .plaque
                .then(|| countdown(now, self.settings.detailed));
            let label_changed = tree.label != current;
            if label_changed
                || self.settings.design().december_lights
                    && tree.december != model::december_day(now)
            {
                self.refresh_tree(label_changed);
            }
        }
        self.update_tray();
        self.arm_clock(now);
    }

    fn tray_data(&self) -> NOTIFYICONDATAW {
        NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.window,
            uID: 1,
            ..Default::default()
        }
    }

    fn add_tray(&self) {
        let mut data = self.tray_data();
        data.uFlags = NIF_ICON | NIF_MESSAGE;
        data.hIcon = self.icon;
        data.uCallbackMessage = TRAY;
        unsafe {
            Shell_NotifyIconW(NIM_ADD, &data);
            data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
            Shell_NotifyIconW(NIM_SETVERSION, &data);
        }
        self.update_tray();
    }

    fn update_tray(&self) {
        let now = Local::now();
        let mut tooltip = format!("Ёлочка · {}", countdown(now, self.settings.detailed));
        if let Some(release) = self.settings.updates.available() {
            tooltip.push_str(&format!("\nОбновление до v{}", release.version));
        }
        if let Some(until) = self.hidden_until {
            let left = until
                .saturating_duration_since(Instant::now())
                .as_secs()
                .div_ceil(60);
            tooltip.push_str(&format!("\nСкрыта ещё {left} мин"));
        }
        if let Some((index, _)) = self
            .last
            .filter(|(_, time)| time.elapsed() < Duration::from_secs(300))
        {
            tooltip.push_str(&format!(
                "\nСегодня: {}",
                self.settings.reminders[index].label
            ));
        }
        if let Some(event) = self
            .next
            .into_iter()
            .chain(self.snooze)
            .min_by_key(|event| event.at)
        {
            let reminder = &self.settings.reminders[event.index];
            if event.at.date_naive() == now.date_naive() {
                let minutes = ((event.at - now).num_seconds() + 59).max(0) / 60;
                tooltip.push_str(&format!("\n{} через {minutes} мин", reminder.label));
            } else {
                tooltip.push_str(&format!(
                    "\n{} в {}",
                    reminder.label,
                    event.at.format("%H:%M")
                ));
            }
        }
        let mut data = self.tray_data();
        data.uFlags = NIF_TIP | NIF_SHOWTIP;
        for (target, source) in data.szTip[..127].iter_mut().zip(tooltip.encode_utf16()) {
            *target = source;
        }
        unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) };
    }

    fn update_notice(&self, message: &str, warning: bool, automatic: bool) {
        let mut data = self.tray_data();
        data.uFlags = NIF_INFO;
        data.dwInfoFlags = if warning { NIIF_WARNING } else { NIIF_INFO };
        if automatic {
            data.dwInfoFlags |= NIIF_RESPECT_QUIET_TIME;
        }
        for (target, source) in data.szInfoTitle[..63]
            .iter_mut()
            .zip("Ёлочка".encode_utf16())
        {
            *target = source;
        }
        for (target, source) in data.szInfo[..255].iter_mut().zip(message.encode_utf16()) {
            *target = source;
        }
        unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) };
    }

    fn start_update_work(&mut self, job: impl FnOnce() -> updates::Work + Send + 'static) -> bool {
        if self.update_work.is_some() {
            return false;
        }
        match updates::start(job) {
            Ok(work) => {
                self.update_work = Some(work);
                unsafe { SetTimer(self.window, UPDATE_TIMER, 250, None) };
                true
            }
            Err(error) => {
                self.update_notice(
                    &format!("Не удалось начать проверку обновлений.\n{error}"),
                    true,
                    false,
                );
                false
            }
        }
    }

    fn check_updates_if_due(&mut self, now: i64) {
        if self.settings.updates.due(now) {
            self.check_updates(false);
        }
    }

    fn check_updates(&mut self, manual: bool) {
        if self.start_update_work(move || updates::Work::Checked {
            manual,
            result: updates::check(),
        }) {
            self.settings.updates.checked_at = Some(Local::now().timestamp());
            self.save();
        }
    }

    fn poll_update(&mut self) {
        let Some(work) = self.update_work.as_ref() else {
            return;
        };
        let result = work.try_recv();
        if matches!(result, Err(TryRecvError::Empty)) {
            return;
        }
        self.update_work = None;
        unsafe { KillTimer(self.window, UPDATE_TIMER) };
        match result {
            Ok(updates::Work::Checked {
                manual,
                result: Ok(available),
            }) => {
                let previous = self.settings.updates.available();
                self.settings.updates.available = available;
                self.save();
                self.update_tray();
                if let Some(release) = available {
                    if manual || previous.is_none_or(|old| old.version != release.version) {
                        self.update_notice(
                            &format!(
                                "Доступна версия {}. В меню трея выберите «Обновить до v{}».",
                                release.version, release.version
                            ),
                            false,
                            !manual,
                        );
                    }
                } else if manual {
                    self.update_notice("Установлена последняя версия.", false, false);
                }
            }
            Ok(updates::Work::Checked {
                manual: true,
                result: Err(error),
            }) => {
                self.update_notice(
                    &format!("Не удалось проверить обновления.\n{error}"),
                    true,
                    false,
                );
            }
            Ok(updates::Work::Installed(Ok(()))) => {
                if self.editing_position {
                    self.set_position_editing(false);
                }
                unsafe { PostQuitMessage(0) };
            }
            Ok(updates::Work::Installed(Err(error))) => {
                self.update_notice(
                    &format!("Не удалось установить обновление.\n{error}"),
                    true,
                    false,
                );
            }
            Err(TryRecvError::Disconnected) => {
                self.update_notice("Проверка обновлений прервалась.", true, false)
            }
            _ => {}
        }
    }

    fn update_menu(&self, menu: HMENU) {
        unsafe {
            let submenu = CreatePopupMenu();
            if submenu.is_null() {
                return;
            }
            let item = |id: u32, text: &str, flags: u32| {
                AppendMenuW(submenu, flags | MF_STRING, id as usize, wide(text).as_ptr());
            };
            let available = self.settings.updates.available();
            let active = self.update_work.is_some();
            let action = if active {
                "Выполняется…".into()
            } else if let Some(release) = available {
                format!("Обновить до v{}", release.version)
            } else {
                "Проверить сейчас".into()
            };
            item(MENU_UPDATES, &action, if active { MF_GRAYED } else { 0 });
            if available.is_some() && !active {
                item(MENU_CHECK_UPDATE, "Проверить сейчас", 0);
            }
            item(
                MENU_AUTO_UPDATE,
                "Проверять раз в день",
                if self.settings.updates.automatic {
                    MF_CHECKED
                } else {
                    0
                },
            );
            item(MENU_RELEASE_PAGE, "Открыть GitHub Releases…", 0);
            let title = if let Some(release) = available {
                format!("Обновления · доступна v{}", release.version)
            } else {
                concat!("Обновления · v", env!("CARGO_PKG_VERSION")).into()
            };
            if AppendMenuW(menu, MF_POPUP, submenu as usize, wide(&title).as_ptr()) == 0 {
                DestroyMenu(submenu);
            }
        }
    }

    fn menu(&mut self) {
        unsafe {
            let menu = CreatePopupMenu();
            if menu.is_null() {
                return;
            }
            let item = |id, name: &str, flags| {
                AppendMenuW(menu, flags | MF_STRING, id as usize, wide(name).as_ptr())
            };
            item(MENU_SETTINGS, "Настройки ёлочки…", MF_STRING);
            item(
                MENU_POSITION,
                if self.editing_position {
                    "Готово"
                } else {
                    "Размер и положение"
                },
                MF_STRING,
            );
            if self.hidden_until.is_none() {
                item(
                    MENU_VISIBILITY,
                    if self.settings.hidden {
                        "Показать ёлку"
                    } else {
                        "Скрыть ёлку"
                    },
                    MF_STRING,
                );
            }
            item(
                MENU_HIDE_HOUR,
                if self.hidden_until.is_some() {
                    "Вернуть ёлочку"
                } else {
                    "Скрыть на час"
                },
                if self.settings.hidden {
                    MF_GRAYED
                } else {
                    MF_STRING
                },
            );
            if self.settings.squirrel != SquirrelMode::Off {
                item(MENU_FEED, "Угостить белочку", MF_STRING);
            }
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
            let snooze = self
                .last
                .is_some_and(|(_, time)| time.elapsed() < Duration::from_secs(300));
            item(
                MENU_SNOOZE,
                "Напомнить через 5 минут",
                if snooze { MF_STRING } else { MF_GRAYED },
            );
            item(
                MENU_QUIET,
                if self.quiet() {
                    "Отменить тихий час"
                } else {
                    "Тихо на час"
                },
                MF_STRING,
            );
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
            self.update_menu(menu);
            item(MENU_QUIT, "Выйти", MF_STRING);
            let mut point = POINT::default();
            GetCursorPos(&mut point);
            SetForegroundWindow(self.window);
            let command = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY,
                point.x,
                point.y,
                0,
                self.window,
                null(),
            );
            DestroyMenu(menu);
            PostMessageW(self.window, WM_NULL, 0, 0);
            if command != 0 {
                PostMessageW(self.window, WM_COMMAND, command as WPARAM, 0);
            }
        }
    }

    fn command(&mut self, command: u32) {
        match command {
            MENU_SETTINGS => self.open_editor(),
            MENU_UPDATES => {
                if let Some(release) = self.settings.updates.available() {
                    if self.start_update_work(move || {
                        updates::Work::Installed(updates::install(release))
                    }) {
                        self.update_notice(
                            "Скачиваю обновление. После проверки ёлочка перезапустится.",
                            false,
                            false,
                        );
                    }
                } else {
                    self.check_updates(true);
                }
            }
            MENU_AUTO_UPDATE => {
                self.settings.updates.automatic = !self.settings.updates.automatic;
                self.save();
                self.check_updates_if_due(Local::now().timestamp());
            }
            MENU_CHECK_UPDATE => self.check_updates(true),
            MENU_RELEASE_PAGE => unsafe {
                ShellExecuteW(
                    self.window,
                    wide("open").as_ptr(),
                    wide(updates::RELEASE_PAGE).as_ptr(),
                    null(),
                    null(),
                    SW_SHOWNORMAL,
                );
            },
            MENU_POSITION => self.set_position_editing(!self.editing_position),
            MENU_VISIBILITY => {
                if self.editing_position {
                    self.set_position_editing(false);
                }
                if self.hidden_until.take().is_none() {
                    self.settings.hidden = !self.settings.hidden;
                    self.save();
                }
                self.squirrel.reset();
                self.refresh_tree(true);
                self.sync_glow_timer();
                self.arm_clock(Local::now());
                self.update_tray();
            }
            MENU_HIDE_HOUR if !self.settings.hidden => {
                if self.editing_position {
                    self.set_position_editing(false);
                }
                self.hidden_until = self
                    .hidden_until
                    .is_none()
                    .then(|| Instant::now() + Duration::from_secs(3600));
                if self.hidden_until.is_some() {
                    self.remove_effect();
                    self.squirrel.reset();
                }
                self.refresh_tree(true);
                self.sync_glow_timer();
                self.arm_clock(Local::now());
                self.update_tray();
            }
            MENU_FEED => self.feed_squirrel(),
            MENU_SNOOZE => {
                if let Some((index, _)) = self
                    .last
                    .take()
                    .filter(|(_, time)| time.elapsed() < Duration::from_secs(300))
                {
                    let now = Local::now();
                    self.snooze = Some(Scheduled {
                        at: now + CalendarDuration::minutes(5),
                        index,
                    });
                    self.arm_clock(now);
                    self.update_tray();
                }
            }
            MENU_QUIET => {
                self.quiet_until =
                    (!self.quiet()).then(|| Instant::now() + Duration::from_secs(3600))
            }
            MENU_QUIT => unsafe { PostQuitMessage(0) },
            _ => {}
        }
        if let Some(editor) = &self.editor {
            editor.sync_desktop(self);
        }
    }

    fn quiet(&self) -> bool {
        self.quiet_until.is_some_and(|until| until > Instant::now())
    }

    fn open_editor(&mut self) {
        if let Some(mut editor) = self.editor.take() {
            unsafe {
                ShowWindow(editor.window, SW_SHOWNORMAL);
                SetForegroundWindow(editor.window);
            }
            editor.sync_preview_timer(self);
            self.editor = Some(editor);
        } else {
            editor::open(self);
        }
    }

    fn remind(&mut self, index: usize) {
        let mut state = QUNS_ACCEPTS_NOTIFICATIONS;
        self.last = Some((index, Instant::now()));
        self.update_tray();
        unsafe { SHQueryUserNotificationState(&mut state) };
        if self.hidden_until.is_some() || state != QUNS_ACCEPTS_NOTIFICATIONS && state != QUNS_APP {
            return;
        }
        let reminder = self.settings.reminders[index].clone();
        let quiet = self.quiet();
        self.start_effect(
            &reminder.label,
            reminder.lunch,
            self.settings.fullscreen && !quiet,
            self.settings.sound && !quiet,
            &self.settings.reminder_screen.clone(),
        );
    }

    pub(crate) fn preview_reminder(
        &mut self,
        label: &str,
        lunch: bool,
        full: bool,
        sound: bool,
        screen: &ReminderScreen,
    ) {
        self.start_effect(label, lunch, full, sound, screen);
    }

    fn start_effect(
        &mut self,
        label: &str,
        lunch: bool,
        full: bool,
        sound: bool,
        screen: &ReminderScreen,
    ) {
        if self.hidden_until.is_some() {
            return;
        }
        self.remove_effect();
        let target = match screen {
            ReminderScreen::Tree => None,
            ReminderScreen::Foreground => Monitor::for_window(unsafe { GetForegroundWindow() }),
            ReminderScreen::Fixed(name) => platform::monitors()
                .into_iter()
                .find(|monitor| &monitor.name == name),
        };
        let target = target.as_ref().unwrap_or(&self.monitor);
        let monitor = target.screen;
        let highlight_tree = !full && target.name == self.monitor.name && !self.settings.hidden;
        let (mw, mh) = (monitor.right - monitor.left, monitor.bottom - monitor.top);
        let (width, height) = if full {
            (mw.clamp(160, 1010), mh.clamp(120, 605))
        } else {
            (scale(242, target.dpi), scale(65, target.dpi))
        };
        let (x, y) = if full {
            (
                monitor.left + (mw - width) / 2,
                monitor.top + (mh - height) / 2,
            )
        } else if highlight_tree {
            let work = self.monitor.work;
            let size = self.tree_size();
            let tree = self.tree_position(size);
            let gap = scale(10, self.monitor.dpi);
            let above = tree.y - height - gap;
            let vertical = if above >= work.top {
                above
            } else {
                tree.y + size.1 + gap
            };
            (
                (tree.x + (size.0 - width) / 2)
                    .clamp(work.left, (work.right - width).max(work.left)),
                vertical.clamp(work.top, (work.bottom - height).max(work.top)),
            )
        } else {
            let work = target.work;
            let inset = scale(16, target.dpi);
            (
                (work.right - width - inset).max(work.left),
                (work.bottom - height - inset).max(work.top),
            )
        };
        let Ok(surface) = Surface::new(width, height) else {
            return;
        };
        let Ok(window) = create_popup(self.instance, CLASS_EFFECT, null_mut(), x, y, width, height)
        else {
            return;
        };
        let mut dim = null_mut();
        let mut title = RgbaImage::new(width as u32, height as u32);
        if full {
            if let Ok(window) = create_popup(
                self.instance,
                CLASS_EFFECT,
                null_mut(),
                monitor.left,
                monitor.top,
                mw,
                mh,
            ) {
                dim = window;
                unsafe {
                    SetLayeredWindowAttributes(dim, 0, 72, LWA_ALPHA);
                    ShowWindow(dim, SW_SHOWNOACTIVATE);
                }
            }
            let headline = if lunch {
                "ОБЕД"
            } else {
                "ОТРАБОТАНО"
            };
            let size = (width / 11).min(height / 7);
            let line = RECT {
                left: 0,
                top: height * 51 / 100,
                right: width,
                bottom: height * 76 / 100,
            };
            let shadow = RECT {
                top: line.top + 3,
                bottom: line.bottom + 3,
                ..line
            };
            text(
                &mut title,
                headline,
                shadow,
                "Segoe UI Black",
                size,
                [21, 21, 25, 220],
                true,
            );
            let accent = if lunch {
                [244, 238, 210, 255]
            } else {
                [226, 77, 82, 255]
            };
            text(
                &mut title,
                headline,
                line,
                "Segoe UI Black",
                size,
                accent,
                true,
            );
            text(
                &mut title,
                label,
                RECT {
                    top: line.bottom - size / 6,
                    bottom: height * 86 / 100,
                    ..line
                },
                "Segoe UI",
                (size / 3).max(14),
                [245, 246, 239, 255],
                false,
            );
        } else {
            art::fill(&mut title, 0, 0, width, height, [45, 32, 28, 240]);
            art::fill(&mut title, 0, 0, width, 2, [246, 196, 116, 255]);
            text(
                &mut title,
                label,
                RECT {
                    left: 9,
                    top: 2,
                    right: width - 9,
                    bottom: height,
                },
                "Georgia",
                height / 3,
                [255, 231, 183, 255],
                true,
            );
        }
        if sound {
            unsafe { MessageBeep(MB_OK) };
        }
        self.effect = Some(Effect {
            window,
            dim,
            surface,
            frame: title.clone(),
            title,
            x,
            y,
            start: Instant::now(),
            full,
            highlight_tree,
            lunch,
        });
        self.refresh_tree(false);
        self.effect_tick();
        unsafe {
            SetTimer(
                self.window,
                EFFECT_TIMER,
                if full { 38 } else { 2125 },
                None,
            );
        }
    }

    fn effect_tick(&mut self) {
        let Some(effect) = &mut self.effect else {
            return;
        };
        let elapsed = effect.start.elapsed().as_secs_f32();
        if elapsed >= EFFECT_LENGTH {
            let highlight = !effect.full;
            self.remove_effect();
            if highlight {
                self.refresh_tree(false);
            }
            return;
        }
        if effect.full {
            effect.frame.as_mut().fill(0);
            art::effect(
                &mut effect.frame,
                elapsed,
                effect.lunch,
                self.settings.theme == Theme::Retro,
            );
            if elapsed > 0.26 || effect.lunch {
                imageops::overlay(&mut effect.frame, &effect.title, 0, 0);
            }
        }
        let opacity = ((EFFECT_LENGTH - elapsed) * 4.0 * 255.0).clamp(0.0, 255.0) as u8;
        effect.surface.load(&effect.frame);
        effect
            .surface
            .overlay(effect.window, effect.x, effect.y, opacity);
        unsafe {
            if IsWindowVisible(effect.window) == 0 {
                SetWindowPos(
                    effect.window,
                    HWND_TOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_SHOWWINDOW | SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE,
                );
            }
        }
    }

    fn remove_effect(&mut self) {
        if let Some(effect) = self.effect.take() {
            unsafe {
                KillTimer(self.window, EFFECT_TIMER);
                DestroyWindow(effect.window);
                if !effect.dim.is_null() {
                    DestroyWindow(effect.dim);
                }
            }
        }
    }
}

impl Drop for App {
    fn drop(&mut self) {
        self.remove_effect();
        self.squirrel_target = None;
        self.squirrel_bubble = None;
        unsafe {
            WTSUnRegisterSessionNotification(self.window);
            Shell_NotifyIconW(NIM_DELETE, &self.tray_data());
            DestroyWindow(self.window);
        }
    }
}

pub(crate) fn register(
    instance: HINSTANCE,
    class: &str,
    proc: WNDPROC,
    icon: HICON,
    brush: HBRUSH,
) -> io::Result<()> {
    let name = wide(class);
    let class = WNDCLASSW {
        lpfnWndProc: proc,
        hInstance: instance,
        lpszClassName: name.as_ptr(),
        hCursor: unsafe { LoadCursorW(null_mut(), IDC_ARROW) },
        hIcon: icon,
        hbrBackground: brush,
        ..Default::default()
    };
    if unsafe { RegisterClassW(&class) } == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

fn create_popup(
    instance: HINSTANCE,
    class: &str,
    owner: HWND,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
) -> io::Result<HWND> {
    let window = unsafe {
        CreateWindowExW(
            LAYERED | WS_EX_TRANSPARENT,
            wide(class).as_ptr(),
            wide("Ёлочка").as_ptr(),
            WS_POPUP,
            x,
            y,
            width,
            height,
            owner,
            null_mut(),
            instance,
            null(),
        )
    };
    if window.is_null() {
        Err(io::Error::last_os_error())
    } else {
        Ok(window)
    }
}

unsafe extern "system" fn squirrel_proc(
    window: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_SETCURSOR => {
            unsafe {
                SetCursor(LoadCursorW(null_mut(), IDC_HAND));
            }
            1
        }
        WM_LBUTTONDOWN | WM_LBUTTONUP | WM_CAPTURECHANGED | WM_CANCELMODE => {
            with_app(|app| {
                let Some(target) = &mut app.squirrel_target else {
                    return;
                };
                if msg == WM_LBUTTONDOWN {
                    target.pressed = target.hit(point_from(lparam));
                    if target.pressed {
                        unsafe {
                            SetCapture(window);
                        }
                    }
                } else {
                    let was_pressed = std::mem::take(&mut target.pressed);
                    let clicked = msg == WM_LBUTTONUP
                        && was_pressed
                        && target.hit(point_from(lparam))
                        && unsafe { IsWindowVisible(window) != 0 };
                    if unsafe { GetCapture() } == window {
                        unsafe {
                            ReleaseCapture();
                        }
                    }
                    if clicked {
                        app.feed_squirrel();
                    }
                }
            });
            0
        }
        _ => unsafe { DefWindowProcW(window, msg, wparam, lparam) },
    }
}

unsafe extern "system" fn tree_proc(
    window: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let handled = with_app(|app| {
        if msg == app.taskbar_created && app.taskbar_created != 0 {
            app.add_tray();
            return true;
        }
        match msg {
            TRAY => match lparam as u16 as u32 {
                WM_CONTEXTMENU | WM_RBUTTONUP => app.menu(),
                NIN_SELECT | TRAY_KEY_SELECT | WM_LBUTTONDBLCLK => app.open_editor(),
                _ => {}
            },
            WM_COMMAND => app.command(wparam as u16 as u32),
            WM_TIMER => match wparam {
                CLOCK_TIMER => app.clock(),
                GLOW_TIMER => app.refresh_tree(false),
                EFFECT_TIMER => app.effect_tick(),
                SQUIRREL_TIMER => app.squirrel_tick(),
                UPDATE_TIMER => app.poll_update(),
                _ => {}
            },
            WM_TIMECHANGE | WM_POWERBROADCAST => {
                app.restore_clock();
                app.refresh_tree(true);
            }
            WM_WTSSESSION_CHANGE => match wparam as u32 {
                WTS_SESSION_LOCK => {
                    app.locked = true;
                    app.remove_effect();
                    app.squirrel.reset();
                    app.refresh_tree(false);
                    app.sync_glow_timer();
                }
                WTS_SESSION_UNLOCK => {
                    app.locked = false;
                    app.restore_clock();
                    app.clock();
                    app.sync_glow_timer();
                }
                _ => {}
            },
            WM_DISPLAYCHANGE | WM_SETTINGCHANGE => app.display_changed(),
            WM_DPICHANGED if app.drag.is_none() => app.display_changed(),
            WM_LBUTTONDOWN => app.begin_drag(point_from(lparam)),
            WM_MOUSEMOVE => app.drag_tree(),
            WM_LBUTTONUP | WM_CAPTURECHANGED | WM_CANCELMODE => app.end_drag(),
            WM_KEYDOWN if app.editing_position && wparam == VK_ESCAPE as WPARAM => {
                app.set_position_editing(false);
            }
            WM_SETCURSOR if app.editing_position => {
                let mut point = POINT::default();
                unsafe {
                    GetCursorPos(&mut point);
                    ScreenToClient(window, &mut point);
                }
                let cursor = match app.edge(point) {
                    Some(Edge { x: 0, .. }) => IDC_SIZENS,
                    Some(Edge { y: 0, .. }) => IDC_SIZEWE,
                    Some(Edge { x, y }) if x == y => IDC_SIZENWSE,
                    Some(_) => IDC_SIZENESW,
                    None => IDC_SIZEALL,
                };
                unsafe {
                    SetCursor(LoadCursorW(null_mut(), cursor));
                }
            }
            WM_CLOSE => unsafe { PostQuitMessage(0) },
            _ => return false,
        }
        true
    })
    .unwrap_or(false);
    if handled {
        if msg == WM_SETCURSOR || msg == WM_POWERBROADCAST {
            1
        } else {
            0
        }
    } else {
        unsafe { DefWindowProcW(window, msg, wparam, lparam) }
    }
}

fn main() {
    let startup = updates::Startup::from_args();
    if let updates::Startup::Apply(result) = startup {
        if let Err(error) = result {
            eprintln!("Ошибка обновления «Ёлочки»: {error}");
        }
        return;
    }
    if let Err(error) = App::run(&startup) {
        eprintln!("Ошибка запуска «Ёлочки»: {error}");
        unsafe {
            MessageBoxW(
                null_mut(),
                wide(&format!("Не удалось запустить «Ёлочку».\n{error}")).as_ptr(),
                wide("Ёлочка").as_ptr(),
                MB_OK | MB_ICONERROR,
            );
        }
    }
}
