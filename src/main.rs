#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod art;
mod editor;
mod long_visits;
mod model;
mod packed_squirrel;
mod platform;
mod snow;
mod squirrel;
mod support;
mod updates;

use art::Assets;
use chrono::{DateTime, Datelike, Duration as CalendarDuration, Local};
use image::{RgbaImage, imageops};
use model::{
    MAX_HEIGHT, MIN_HEIGHT, Placement, Reminder, ReminderScreen, Scheduled, Settings, SquirrelMode,
    TREE_RATIO, Theme, countdown, wide,
};
use platform::{
    Monitor, PackProgressDialog, Surface, monitor_for, point_from, scale, set_window_long_ptr, text,
};
use std::{
    cell::RefCell,
    collections::BTreeSet,
    error::Error,
    io,
    mem::size_of,
    path::{Path, PathBuf},
    ptr::{null, null_mut},
    sync::{
        Arc,
        mpsc::{Receiver, TryRecvError},
    },
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{
        Diagnostics::Debug::MessageBeep, LibraryLoader::GetModuleHandleW, RemoteDesktop::*,
        Threading::CreateMutexW,
    },
    UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
};

const TRAY: u32 = WM_APP + 1;
const RESTORE_TREE_ORDER: u32 = WM_APP + 2;
const TRAY_KEY_SELECT: u32 = NIN_SELECT | NINF_KEY;
const CLOCK_TIMER: usize = 1;
const GLOW_TIMER: usize = 2;
const EFFECT_TIMER: usize = 3;
const SQUIRREL_TIMER: usize = 4;
const UPDATE_TIMER: usize = 5;
const SQUIRREL_PACK_TIMER: usize = 6;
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
const MENU_ABOUT: u32 = 13;
const MENU_SHOW_LONG_VISIT: u32 = 15;
const MENU_INSTALL_SQUIRREL_FROM_FILE: u32 = 16;
const ABOUT_TEXT: &str = concat!(
    "Ёлочка v",
    env!("CARGO_PKG_VERSION"),
    "\n\nНовогодняя ёлка на рабочем столе Windows.\n",
    "Готовые наборы, редактор игрушек и гирлянд, снег, отсчёт до Нового года, ",
    "напоминания и анимации белочки."
);
const CLASS_TREE: &str = "Elochka.Desktop";
const CLASS_EFFECT: &str = "Elochka.Effect";
const CLASS_SQUIRREL: &str = "Elochka.Squirrel";
const CLASS_SQUIRREL_BUBBLE: &str = "Elochka.SquirrelBubble";
const LAYERED: u32 = WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST;
const EFFECT_LENGTH: f32 = 2.10;
const TAG_LENGTH: f32 = 4.50;

fn tray_text<const N: usize>(text: &str) -> [u16; N] {
    let mut buffer = [0; N];
    let mut written = 0;
    for character in text.chars() {
        let end = written + character.len_utf16();
        if end >= N || character == '\0' {
            break;
        }
        character.encode_utf16(&mut buffer[written..end]);
        written = end;
    }
    buffer
}

#[cfg(test)]
#[test]
fn tray_text_keeps_whole_utf16_characters_and_a_terminator() {
    assert_eq!(tray_text::<4>(""), [0; 4]);
    assert_eq!(tray_text::<3>("Ё🎄"), [0x0401, 0, 0]);
    assert_eq!(tray_text::<4>("Ё🎄a"), [0x0401, 0xd83c, 0xdf84, 0]);
    assert_eq!(tray_text::<4>("Ё\0a"), [0x0401, 0, 0, 0]);
}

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
    ornament_mask: Option<image::GrayImage>,
    frame: RgbaImage,
    lit: Option<RgbaImage>,
    light_stamp: Option<(u128, u32, bool)>,
    reward_phase: Option<usize>,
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
    pressed: Option<POINT>,
    opacity: u8,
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
            pressed: None,
            opacity: 255,
        })
    }

    fn show(&mut self, sprite: &art::PositionedSprite, origin: POINT, opacity: u8) -> bool {
        let position = POINT {
            x: origin.x + sprite.x,
            y: origin.y + sprite.y,
        };
        let image = &sprite.image;
        let visible = unsafe { IsWindowVisible(self.window) != 0 };
        if visible
            && self.position.x == position.x
            && self.position.y == position.y
            && self.opacity == opacity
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
        surface.overlay(self.window, position.x, position.y, opacity);
        self.mask.clone_from(image);
        self.position = position;
        self.opacity = opacity;
        if !visible {
            unsafe {
                ShowWindow(self.window, SW_SHOWNOACTIVATE);
            }
        }
        true
    }

    fn hit(&self, point: POINT) -> bool {
        sprite_pixel_opaque(&self.mask, point.x, point.y)
    }

    fn hovered(&self, cursor: POINT) -> bool {
        (unsafe { IsWindowVisible(self.window) != 0 })
            && self.hit(POINT {
                x: cursor.x - self.position.x,
                y: cursor.y - self.position.y,
            })
    }

    fn hide(&mut self) {
        self.pressed = None;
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
    snooze: Option<(DateTime<Local>, Reminder)>,
    fired: BTreeSet<chrono::NaiveDateTime>,
    locked: bool,
    quiet_until: Option<Instant>,
    hidden_until: Option<Instant>,
    last: Option<(Reminder, Instant)>,
    effect: Option<Effect>,
    pub(crate) editor: Option<editor::Editor>,
    update_work: Option<Receiver<updates::Work>>,
    squirrel_pack: Option<long_visits::Pack>,
    squirrel_pack_path: PathBuf,
    squirrel_pack_work: Option<PackWork>,
}

struct PackWork {
    result: Receiver<io::Result<()>>,
    transfer: Arc<long_visits::Transfer>,
    dialog: Option<PackProgressDialog>,
    last_percent: usize,
}

pub(crate) enum SquirrelPackStatus {
    Available,
    Transferring(usize),
    Installed { compatible: bool, playable: bool },
}

impl App {
    fn run(startup: &updates::Startup) -> Result<(), Box<dyn Error>> {
        if matches!(startup, updates::Startup::Normal) && updates::launching_update() {
            return Ok(());
        }
        let lock = unsafe { CreateMutexW(null(), 0, wide("Local\\Elochka.Desktop").as_ptr()) };
        if lock.is_null() {
            return Err(io::Error::last_os_error().into());
        }
        let already_running = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
        let _lock = InstanceLock(lock);
        if already_running {
            let prior = unsafe { FindWindowW(wide(CLASS_TREE).as_ptr(), null()) };
            if !prior.is_null() {
                unsafe { PostMessageW(prior, TRAY, 0, NIN_SELECT as LPARAM) };
            }
            return Ok(());
        }
        let settings_path = model::config_path()?;
        let settings_source = model::config_source(&settings_path);
        let first_launch = matches!(settings_source.try_exists(), Ok(false));
        let mut app = Self::create(settings_path, &settings_source)?;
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
            if support::handle_message(&message) {
                continue;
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

    fn create(settings_path: PathBuf, settings_source: &Path) -> Result<Self, Box<dyn Error>> {
        let instance = unsafe { GetModuleHandleW(null()) };
        let (settings, settings_error) = Settings::load(settings_source);
        let assets = Assets::load()?;
        let monitor = monitor_for(&settings.monitor);
        let mut icon_surface = Surface::new(32, 32)?;
        icon_surface.load(
            &assets
                .compose(32, 32, Theme::Classic, settings.design())
                .image,
        );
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
        let squirrel_pack_path = settings_path.with_file_name(long_visits::ASSET);
        long_visits::remove_staging(&squirrel_pack_path);
        let squirrel_pack = long_visits::Pack::open(&squirrel_pack_path)
            .ok()
            .filter(long_visits::Pack::is_full);
        Ok(Self {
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
            fired: BTreeSet::new(),
            locked: false,
            quiet_until: None,
            hidden_until: None,
            last: None,
            effect: None,
            editor: None,
            update_work: None,
            squirrel_pack,
            squirrel_pack_path,
            squirrel_pack_work: None,
        })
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

    pub(crate) fn decorate(&self, tree: &mut art::TreeArt, now: DateTime<Local>) {
        if !self.settings.plaque {
            return;
        }
        art::plaque(
            tree,
            self.settings.theme == Theme::Retro,
            &countdown(now, self.settings.detailed),
        );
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

    fn restore_tree_order(&self) {
        unsafe {
            if IsWindowVisible(self.window) != 0 {
                SetWindowPos(
                    self.window,
                    HWND_TOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE,
                );
            }
        }
    }

    fn restore_tree_order_if_needed(&self) {
        if !self.locked
            && !self.effect.as_ref().is_some_and(|effect| effect.full)
            && !tree_is_topmost(self.window)
        {
            self.restore_tree_order();
        }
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
        let motion = (!self.editing_position && !self.locked)
            .then(|| self.reward_phase())
            .flatten();
        let needs_base = rebuild || self.tree.is_none();
        let motion_changed = self.squirrel.packed_pose().is_none()
            && self
                .tree
                .as_ref()
                .is_some_and(|tree| tree.reward_phase != motion);
        if needs_base || motion_changed {
            let mut decorated = self.assets.compose_animated(
                (width as u32, height as u32),
                self.settings.theme,
                self.settings.design(),
                self.settings.plaque,
                motion,
            );
            self.decorate(&mut decorated, now);
            let art::TreeArt {
                image: base,
                ornament_mask,
                ..
            } = decorated;
            if !needs_base && let Some(tree) = self.tree.as_mut() {
                tree.base = base;
                tree.ornament_mask = ornament_mask;
                tree.reward_phase = motion;
                tree.light_stamp = None;
            } else if let Ok(surface) = Surface::new(width, height) {
                self.tree = Some(TreeFrame {
                    frame: base.clone(),
                    surface,
                    base,
                    ornament_mask,
                    lit: None,
                    light_stamp: None,
                    reward_phase: motion,
                    label: self
                        .settings
                        .plaque
                        .then(|| countdown(now, self.settings.detailed)),
                    december: model::december_day(now),
                });
            }
        }
        let show_squirrel = self.settings.squirrel != SquirrelMode::Off
            && !self.editing_position
            && !self.locked
            && !self.effect.as_ref().is_some_and(|effect| effect.full);
        let design = self.settings.design();
        let packed = show_squirrel.then(|| self.squirrel.packed_pose()).flatten();
        let visit_art = if show_squirrel
            && squirrel::supports_pack(design.silhouette, self.settings.theme)
            && let Some(visit) = packed.as_ref().map(|pose| pose.frame)
            && let Some(pack) = self.squirrel_pack.as_mut()
        {
            let patch = pack.decode(visit);
            let mut visit = self.assets.compose_visit(
                (width as u32, height as u32),
                design,
                self.settings.plaque,
                patch,
                visit.fade,
                motion,
            );
            self.decorate(&mut visit, now);
            Some(visit)
        } else {
            None
        };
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
        scene.december = model::december_day(now);
        let elapsed = self.clock_started.elapsed();
        let highlight = self
            .effect
            .as_ref()
            .is_some_and(|effect| effect.highlight_tree);
        let mut packed_mask = None;
        if let Some(visit) = visit_art {
            scene.frame = visit.image;
            packed_mask = visit.actor_mask;
            art::glow(
                &mut scene.frame,
                visit.ornament_mask.as_ref(),
                design,
                self.settings.theme,
                Some(elapsed.as_secs_f32()),
                scene.december,
                highlight,
            );
        } else if design.snow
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
                    scene.ornament_mask.as_ref(),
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
                scene.ornament_mask.as_ref(),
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
        if let Some(pose) = packed
            && (pose.clickable || pose.phrase.is_some())
            && let Some(sprite) = packed_mask.as_ref().and_then(actor_target)
        {
            if pose.clickable {
                if self.squirrel_target.is_none() {
                    self.squirrel_target = SquirrelTarget::new(self.instance, self.window);
                }
                // The video patch already contains the actor and foreground needles.
                // Reuse the layered window only for mouse input.
                target_visible = self
                    .squirrel_target
                    .as_mut()
                    .is_some_and(|target| target.show(&sprite, position, 1));
            }
            if let Some(phrase) = pose.phrase {
                let pet = RECT {
                    left: position.x + sprite.x,
                    top: position.y + sprite.y,
                    right: position.x + sprite.x + sprite.image.width() as i32,
                    bottom: position.y + sprite.y + sprite.image.height() as i32,
                };
                let layout = squirrel::BubbleLayout::new(
                    self.monitor.work,
                    pet,
                    self.monitor.dpi,
                    height,
                    phrase,
                    pose.clickable,
                );
                speech = Some((layout, phrase, pose.clickable));
            }
        }
        if show_squirrel && let Some(pose) = self.squirrel.pose(design.silhouette, Instant::now()) {
            use squirrel::Mood;
            let sprite =
                self.assets
                    .squirrel(width as u32, height as u32, pose, self.settings.theme);
            if pose.mood == Mood::Hungry && pose.opacity >= 0.27 {
                if self.squirrel_target.is_none() {
                    self.squirrel_target = SquirrelTarget::new(self.instance, self.window);
                }
                target_visible = self
                    .squirrel_target
                    .as_mut()
                    .is_some_and(|target| target.show(&sprite, position, 255));
            }
            if let Some(phrase) = pose.phrase
                && (target_visible || pose.shows_eating_phrase())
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
                self.restore_tree_order();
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

    pub(crate) fn reward_phase(&self) -> Option<usize> {
        self.settings
            .design()
            .rewards_move()
            .then(|| art::reward_phase(self.clock_started.elapsed().as_secs_f32()))
    }

    fn sync_glow_timer(&self) {
        let design = self.settings.design();
        unsafe {
            let lights_move = design.lights_move();
            let rewards_move = design.rewards_move();
            let hidden = self.settings.hidden || self.hidden_until.is_some();
            if self.locked
                || hidden
                || self.editing_position
                || !(lights_move || design.snow || rewards_move)
            {
                KillTimer(self.window, GLOW_TIMER);
            } else {
                SetTimer(
                    self.window,
                    GLOW_TIMER,
                    if design.snow {
                        snow::frame_interval(self.tree_size().1)
                    } else if rewards_move {
                        art::REWARD_FRAME_MS
                    } else {
                        128
                    },
                    None,
                );
            }
            if !self.squirrel_visible() {
                KillTimer(self.window, SQUIRREL_TIMER);
            } else {
                SetTimer(
                    self.window,
                    SQUIRREL_TIMER,
                    if self.squirrel.has_packed_visit() {
                        packed_squirrel::Visit::timer_ms()
                    } else {
                        if self.squirrel.active() {
                            squirrel::LEGACY_TICK_MS
                        } else {
                            squirrel::IDLE_TICK_MS
                        }
                    },
                    None,
                );
            }
        }
        self.sync_squirrel_pack_controls();
    }

    fn squirrel_tick(&mut self) {
        if !self.squirrel_visible() {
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
        let was_feedable = self.can_feed_squirrel();
        let was_queued = self.squirrel.feed_queued();
        let today = Local::now().format("%Y-%m-%d").to_string();
        let packed = self.uses_packed_squirrel();
        let changed = self.squirrel.poll_with_pack(
            self.settings.squirrel,
            over_tree,
            over_pet,
            Instant::now(),
            self.settings.squirrel_days.contains(&today),
            packed,
        );
        if was_queued && packed && !self.squirrel.feed_queued() {
            // Reevaluate eligibility and the day at the actual start, even
            // if the request arrived just before midnight.
            self.feed_squirrel();
            return;
        }
        if self.squirrel.active() || changed {
            self.refresh_tree(false);
        }
        if was_active != self.squirrel.active() {
            self.sync_glow_timer();
        } else if was_feedable != self.can_feed_squirrel() {
            self.sync_squirrel_pack_controls();
        }
    }

    pub(crate) fn pack_compatible(&self) -> bool {
        squirrel::supports_pack(self.settings.design().silhouette, self.settings.theme)
    }

    fn uses_packed_squirrel(&self) -> bool {
        self.pack_compatible()
            && self
                .squirrel_pack
                .as_ref()
                .is_some_and(long_visits::Pack::is_full)
    }

    fn squirrel_visible(&self) -> bool {
        self.settings.squirrel != SquirrelMode::Off
            && !self.settings.hidden
            && self.hidden_until.is_none()
            && !self.locked
            && !self.editing_position
            && !self.effect.as_ref().is_some_and(|effect| effect.full)
    }

    pub(crate) fn can_feed_squirrel(&self) -> bool {
        self.squirrel_visible()
            && self.tree.is_some()
            && (!self.uses_packed_squirrel() || self.squirrel.can_feed_packed())
    }

    fn record_feed(&mut self, today: String) {
        // Retry an earlier failed write, but never award a second day.
        let first = self.settings.squirrel_days.insert(today);
        if (first || self.settings_error.is_some()) && !self.save() {
            self.update_notice(
                "Угощение не сохранено на диске. Проверьте настройки и попробуйте ещё раз.",
                true,
                false,
            );
        }
        if let Some(editor) = &self.editor {
            editor.sync_squirrel(self);
        }
    }

    pub(crate) fn feed_squirrel(&mut self) {
        if !self.can_feed_squirrel() {
            return;
        }
        let today = Local::now().format("%Y-%m-%d").to_string();
        let reward = if self.settings.squirrel_days.contains(&today) {
            None
        } else {
            squirrel::Reward::earned_on(self.settings.squirrel_days.len() + 1)
        };
        let now = Instant::now();
        if self.uses_packed_squirrel() {
            if !self.squirrel.feed_packed(now, reward) {
                return;
            }
        } else {
            self.squirrel.feed_with(now, reward);
        }
        // During an autonomous visit the command is queued. A cancelled
        // queue must not count as a feeding; squirrel_tick records its start.
        if !self.squirrel.feed_queued() {
            self.record_feed(today);
        }
        self.refresh_tree(true);
        self.sync_glow_timer();
    }

    pub(crate) fn set_squirrel_mode(&mut self, mode: SquirrelMode) {
        if self.settings.squirrel != mode {
            self.settings.squirrel = mode;
            self.squirrel.reset();
        }
    }

    fn can_preview_squirrel(&self) -> bool {
        self.squirrel_visible() && self.pack_compatible() && !self.squirrel.active()
    }

    pub(crate) fn squirrel_pack_status(&self) -> SquirrelPackStatus {
        if let Some(work) = &self.squirrel_pack_work {
            SquirrelPackStatus::Transferring(work.last_percent)
        } else if self.squirrel_pack.is_some() {
            SquirrelPackStatus::Installed {
                compatible: self.pack_compatible(),
                playable: self.can_preview_squirrel(),
            }
        } else {
            SquirrelPackStatus::Available
        }
    }

    fn sync_squirrel_pack_controls(&self) {
        if let Some(editor) = &self.editor {
            editor.sync_squirrel_pack(self);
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
            set_window_long_ptr(self.window, GWL_EXSTYLE, style as isize);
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
        self.sync_editor_preview(true);
    }

    fn sync_editor_preview(&mut self, force: bool) {
        if let Some(mut editor) = self.editor.take() {
            editor.desktop_changed(self, force);
            self.editor = Some(editor);
        }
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
        self.restore_tree_order();
        self.sync_glow_timer();
        self.sync_editor_preview(true);
    }

    fn restore_clock(&mut self) {
        let now = Local::now();
        self.next = model::next_reminder(&self.settings, now);
        if !self.settings.reminders_enabled
            || self.snooze.as_ref().is_some_and(|(at, reminder)| {
                *at <= now || !self.settings.reminders.contains(reminder)
            })
        {
            self.snooze = None;
        }
        if self
            .last
            .as_ref()
            .is_some_and(|(reminder, _)| !self.settings.reminders.contains(reminder))
        {
            self.last = None;
        }
        self.arm_clock(now);
    }

    fn resume_clock(&mut self) {
        // Resume and unlock may be delivered together, or a few seconds
        // after a scheduled notification. clock() de-duplicates by local time.
        if !self.locked {
            self.next = model::next_after_resume(&self.settings, Local::now());
            self.clock();
        }
    }

    fn arm_clock(&self, now: DateTime<Local>) {
        let mut wait = model::until_next_minute(now);
        if let Some(deadline) = self.hidden_until {
            let remaining = deadline.saturating_duration_since(Instant::now());
            wait = wait.min((remaining.as_millis() + 1).min(60_000) as u32);
        }
        for at in self.next.map(|event| event.at).into_iter().chain(
            self.snooze
                .as_ref()
                .filter(|_| !self.locked)
                .map(|(at, _)| *at),
        ) {
            let ms = (at - now).num_milliseconds().clamp(10, 60_000) as u32;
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
            self.fired.retain(|at| at.date() == now.date_naive());
            if !self.locked
                && now - event.at <= model::reminder_grace()
                && self.fired.insert(event.at.naive_local())
                && let Some(reminder) = self.settings.reminders.get(event.index).cloned()
            {
                self.remind(reminder);
            }
            self.next = model::next_reminder(&self.settings, now);
        }
        if !self.locked
            && self.snooze.as_ref().is_some_and(|(at, _)| *at <= now)
            && let Some((at, reminder)) = self.snooze.take()
            && now - at <= model::reminder_grace()
        {
            self.remind(reminder);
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
        self.sync_editor_preview(false);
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
        if let Some(work) = &self.squirrel_pack_work {
            tooltip.push_str(&format!("\n{} · {}%", long_visits::NAME, work.last_percent));
        }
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
        if let Some((reminder, _)) = self
            .last
            .as_ref()
            .filter(|(_, time)| time.elapsed() < Duration::from_secs(300))
        {
            tooltip.push_str(&format!("\nСегодня: {}", reminder.label));
        }
        if let Some((at, reminder)) = self
            .next
            .and_then(|event| {
                self.settings
                    .reminders
                    .get(event.index)
                    .map(|reminder| (event.at, reminder))
            })
            .into_iter()
            .chain(self.snooze.as_ref().map(|(at, reminder)| (*at, reminder)))
            .min_by_key(|(at, _)| *at)
        {
            if at.date_naive() == now.date_naive() {
                let minutes = ((at - now).num_seconds() + 59).max(0) / 60;
                tooltip.push_str(&format!("\n{} через {minutes} мин", reminder.label));
            } else {
                tooltip.push_str(&format!("\n{} в {}", reminder.label, at.format("%H:%M")));
            }
        }
        let mut data = self.tray_data();
        data.uFlags = NIF_TIP | NIF_SHOWTIP;
        data.szTip = tray_text(&tooltip);
        unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) };
    }

    fn update_notice(&self, message: &str, warning: bool, automatic: bool) {
        let mut data = self.tray_data();
        data.uFlags = NIF_INFO;
        data.dwInfoFlags = if warning { NIIF_WARNING } else { NIIF_INFO };
        if automatic {
            data.dwInfoFlags |= NIIF_RESPECT_QUIET_TIME;
        }
        data.szInfoTitle = tray_text("Ёлочка");
        data.szInfo = tray_text(message);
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

    pub(crate) fn download_or_preview_squirrel(&mut self) {
        if self.squirrel_pack.is_some() {
            if self.can_preview_squirrel() {
                self.squirrel.preview_long_visit(Instant::now());
                self.refresh_tree(false);
                self.sync_glow_timer();
            }
        } else if self.pack_compatible() {
            self.install_squirrel(None);
        } else {
            self.update_notice(
                "Для пака нужна «Ёлка → Классика». Обычная белочка доступна без пака.",
                false,
                false,
            );
        }
    }

    pub(crate) fn choose_squirrel_pack(&mut self, owner: HWND) {
        if self.squirrel_pack_work.is_some() {
            return;
        }
        let picked = platform::pick_pack_file(owner);
        if !owner.is_null() {
            unsafe {
                RedrawWindow(
                    owner,
                    null(),
                    null_mut(),
                    RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN,
                );
            }
        }
        match picked {
            Ok(Some(source)) => self.install_squirrel(Some(source)),
            Ok(None) => {}
            Err(error) => self.update_notice(&error.to_string(), true, false),
        }
    }

    fn install_squirrel(&mut self, source: Option<PathBuf>) {
        if self.squirrel_pack_work.is_none() {
            let path = self.squirrel_pack_path.clone();
            let description = if source.is_some() {
                "Устанавливаем пак из файла"
            } else {
                "Скачиваем пак анимаций"
            };
            let transfer = Arc::new(long_visits::Transfer::default());
            let worker_transfer = Arc::clone(&transfer);
            match updates::start(move || {
                long_visits::install(&path, source.as_deref(), &worker_transfer)
            }) {
                Ok(result) => {
                    let dialog =
                        PackProgressDialog::open(self.window, long_visits::NAME, description).ok();
                    if let Some(dialog) = &dialog {
                        dialog.update(transfer.received(), long_visits::FULL_SIZE);
                    }
                    self.squirrel_pack_work = Some(PackWork {
                        result,
                        transfer,
                        dialog,
                        last_percent: 0,
                    });
                    self.update_tray();
                    self.sync_squirrel_pack_controls();
                    unsafe { SetTimer(self.window, SQUIRREL_PACK_TIMER, 150, None) };
                }
                Err(error) => {
                    self.update_notice(
                        &format!("Не удалось начать установку.\n{error}"),
                        true,
                        false,
                    );
                }
            }
        }
    }

    fn poll_squirrel_pack(&mut self) {
        let Some(work) = self.squirrel_pack_work.as_mut() else {
            return;
        };
        if let Some(dialog) = &work.dialog {
            if dialog.cancelled() {
                work.transfer.cancel();
            } else {
                dialog.update(work.transfer.received(), long_visits::FULL_SIZE);
            }
        }
        let result = match work.result.try_recv() {
            Err(TryRecvError::Empty) => {
                let percent = (work.transfer.received() as u64 * 100
                    / long_visits::FULL_SIZE as u64) as usize;
                if percent != work.last_percent {
                    work.last_percent = percent;
                    self.update_tray();
                    self.sync_squirrel_pack_controls();
                }
                return;
            }
            Err(TryRecvError::Disconnected) => {
                long_visits::remove_staging(&self.squirrel_pack_path);
                Err(io::Error::other("Установка прервалась."))
            }
            Ok(result) => result.and_then(|()| long_visits::Pack::open(&self.squirrel_pack_path)),
        };
        self.squirrel_pack_work = None;
        unsafe { KillTimer(self.window, SQUIRREL_PACK_TIMER) };
        self.update_tray();
        match result {
            Ok(pack) => {
                self.squirrel_pack = Some(pack);
                self.squirrel.reset();
                self.refresh_tree(false);
                self.sync_glow_timer();
                self.update_notice("Пак «Лесные визиты» установлен.", false, false);
                self.download_or_preview_squirrel();
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => {
                self.update_notice(
                    &format!("Не удалось установить пак «Лесные визиты».\n{error}"),
                    true,
                    false,
                );
            }
        }
        self.sync_squirrel_pack_controls();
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
                item(
                    MENU_FEED,
                    "Угостить белочку",
                    if self.can_feed_squirrel() {
                        MF_STRING
                    } else {
                        MF_GRAYED
                    },
                );
            }
            let (label, flags) = if let Some(work) = &self.squirrel_pack_work {
                (
                    format!("«{}» · {}%", long_visits::NAME, work.last_percent),
                    MF_GRAYED,
                )
            } else if self.squirrel_pack.is_some() {
                (
                    format!("Показать визит из пака «{}»", long_visits::NAME),
                    if self.can_preview_squirrel() {
                        MF_STRING
                    } else {
                        MF_GRAYED
                    },
                )
            } else if self.pack_compatible() {
                (format!("Скачать пак «{}»…", long_visits::NAME), MF_STRING)
            } else {
                ("Пак доступен для «Ёлка → Классика»".into(), MF_GRAYED)
            };
            item(MENU_SHOW_LONG_VISIT, &label, flags);
            item(
                MENU_INSTALL_SQUIRREL_FROM_FILE,
                "Установить пак из файла…",
                if self.squirrel_pack_work.is_some() {
                    MF_GRAYED
                } else {
                    MF_STRING
                },
            );
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
            let snooze = self.last.as_ref().is_some_and(|(_, time)| {
                self.settings.reminders_enabled && time.elapsed() < Duration::from_secs(300)
            });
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
            item(MENU_ABOUT, "О программе…", MF_STRING);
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
            MENU_SHOW_LONG_VISIT => self.download_or_preview_squirrel(),
            MENU_INSTALL_SQUIRREL_FROM_FILE => self.choose_squirrel_pack(self.window),
            MENU_SNOOZE if self.settings.reminders_enabled => {
                if let Some((reminder, _)) = self
                    .last
                    .take()
                    .filter(|(_, time)| time.elapsed() < Duration::from_secs(300))
                {
                    let now = Local::now();
                    self.snooze = Some((now + CalendarDuration::minutes(5), reminder));
                    self.arm_clock(now);
                    self.update_tray();
                }
            }
            MENU_QUIET => {
                self.quiet_until =
                    (!self.quiet()).then(|| Instant::now() + Duration::from_secs(3600))
            }
            MENU_ABOUT if support::show_about() => {}
            MENU_ABOUT => unsafe {
                MessageBoxW(
                    self.window,
                    wide(ABOUT_TEXT).as_ptr(),
                    wide("О программе «Ёлочка»").as_ptr(),
                    MB_OK | MB_ICONINFORMATION,
                );
            },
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

    fn remind(&mut self, reminder: Reminder) {
        let mut state = QUNS_ACCEPTS_NOTIFICATIONS;
        self.last = Some((reminder.clone(), Instant::now()));
        self.update_tray();
        unsafe { SHQueryUserNotificationState(&mut state) };
        if self.hidden_until.is_some() || state != QUNS_ACCEPTS_NOTIFICATIONS && state != QUNS_APP {
            return;
        }
        let quiet = self.quiet();
        self.start_effect(
            &reminder,
            self.settings.fullscreen && !quiet,
            self.settings.sound && !quiet,
            &self.settings.reminder_screen.clone(),
        );
    }

    pub(crate) fn preview_reminder(
        &mut self,
        reminder: &Reminder,
        full: bool,
        sound: bool,
        screen: &ReminderScreen,
    ) {
        self.start_effect(reminder, full, sound, screen);
    }

    fn start_effect(
        &mut self,
        reminder: &Reminder,
        full: bool,
        sound: bool,
        screen: &ReminderScreen,
    ) {
        if self.hidden_until.is_some() {
            return;
        }
        let lunch = reminder.lunch;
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
            (
                scale(338, target.dpi).min(mw),
                scale(86, target.dpi).min(mh),
            )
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
            let headline = &reminder.label;
            let line = RECT {
                left: width / 14,
                top: height * 50 / 100,
                right: width - width / 14,
                bottom: height * 76 / 100,
            };
            let size = platform::fit_font_size(
                headline,
                line,
                "Segoe UI Black",
                (height / 7).max(1),
                true,
            );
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
                &reminder.time(),
                RECT {
                    top: line.bottom,
                    bottom: height * 86 / 100,
                    ..line
                },
                "Segoe UI",
                (size / 3).max(14),
                [245, 246, 239, 255],
                false,
            );
        } else {
            title = reminder_tag(width, height, reminder);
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
        self.sync_glow_timer();
        self.effect_tick();
        unsafe {
            SetTimer(
                self.window,
                EFFECT_TIMER,
                if full { 38 } else { 4200 },
                None,
            );
        }
    }

    fn effect_tick(&mut self) {
        let Some(effect) = &mut self.effect else {
            return;
        };
        let elapsed = effect.start.elapsed().as_secs_f32();
        let duration = if effect.full {
            EFFECT_LENGTH
        } else {
            TAG_LENGTH
        };
        if elapsed >= duration {
            let highlight = !effect.full;
            self.remove_effect();
            if highlight {
                self.refresh_tree(false);
            }
            self.restore_tree_order();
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
        if !effect.full && duration - elapsed <= 0.35 {
            unsafe {
                SetTimer(self.window, EFFECT_TIMER, 38, None);
            }
        }
        let opacity = ((duration - elapsed) * 4.0 * 255.0).clamp(0.0, 255.0) as u8;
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
            self.sync_glow_timer();
        }
    }
}

fn reminder_tag(width: i32, height: i32, reminder: &Reminder) -> RgbaImage {
    let mut tag = RgbaImage::new(width as u32, height as u32);
    let edge = (height / 12).max(1);
    let seal = (height * 8 / 9).min(width / 3);
    let border = [168, 117, 67, 255];
    let paper = [255, 242, 213, 255];
    let ink = [59, 38, 29, 255];
    let ribbon = if reminder.lunch {
        [129, 42, 48, 255]
    } else {
        [41, 79, 63, 255]
    };

    for y in 0..height {
        let inset = (edge - y.min(height - 1 - y)).max(0);
        art::fill(&mut tag, inset, y, width - inset * 2, 1, border);
        if (2..height - 2).contains(&y) {
            art::fill(&mut tag, inset + 2, y, width - (inset + 2) * 2, 1, paper);
            art::fill(&mut tag, inset + 2, y, seal - inset - 2, 1, ribbon);
        }
    }

    let seal_line = RECT {
        left: 4,
        top: edge,
        right: seal,
        bottom: height / 2 + edge,
    };
    text(
        &mut tag,
        "✦",
        seal_line,
        "Segoe UI Symbol",
        (height / 4).max(1),
        paper,
        false,
    );
    text(
        &mut tag,
        &reminder.time(),
        RECT {
            top: seal_line.bottom,
            bottom: height - edge,
            ..seal_line
        },
        "Segoe UI",
        (height / 5).max(1),
        paper,
        true,
    );
    let caption = RECT {
        left: seal + edge,
        top: 2,
        right: width - edge,
        bottom: height - 2,
    };
    let size = platform::fit_font_size(
        &reminder.label,
        caption,
        "Georgia",
        (height / 3).max(1),
        true,
    );
    text(
        &mut tag,
        &reminder.label,
        caption,
        "Georgia",
        size,
        ink,
        true,
    );
    tag
}

impl Drop for App {
    fn drop(&mut self) {
        if let Some(work) = self.squirrel_pack_work.take() {
            work.transfer.cancel();
            drop(work);
            long_visits::remove_staging(&self.squirrel_pack_path);
        }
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

fn actor_target(mask: &image::GrayImage) -> Option<art::PositionedSprite> {
    let (mut left, mut top) = mask.dimensions();
    let (mut right, mut bottom) = (0, 0);
    for (x, y, pixel) in mask.enumerate_pixels() {
        if pixel[0] >= 128 {
            left = left.min(x);
            top = top.min(y);
            right = right.max(x + 1);
            bottom = bottom.max(y + 1);
        }
    }
    (left < right && top < bottom).then(|| art::PositionedSprite {
        x: left as i32,
        y: top as i32,
        image: RgbaImage::from_fn(right - left, bottom - top, |x, y| {
            image::Rgba([
                0,
                0,
                0,
                if mask[(left + x, top + y)][0] >= 128 {
                    255
                } else {
                    0
                },
            ])
        }),
    })
}

fn sprite_pixel_opaque(image: &RgbaImage, x: i32, y: i32) -> bool {
    u32::try_from(x)
        .ok()
        .zip(u32::try_from(y).ok())
        .and_then(|(px, py)| image.get_pixel_checked(px, py))
        .is_some_and(|pixel| pixel[3] != 0)
}

unsafe extern "system" fn squirrel_proc(
    window: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_NCHITTEST => {
            let hit = with_app(|app| {
                app.squirrel_target
                    .as_ref()
                    .is_some_and(|target| target.hovered(point_from(lparam)))
            })
            .unwrap_or(false);
            if hit {
                HTCLIENT as LRESULT
            } else {
                HTTRANSPARENT as LRESULT
            }
        }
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
                    let point = point_from(lparam);
                    if target.hit(point) {
                        target.pressed = Some(POINT {
                            x: target.position.x + point.x,
                            y: target.position.y + point.y,
                        });
                        unsafe {
                            SetCapture(window);
                        }
                    }
                } else {
                    let press = target.pressed.take();
                    let point = point_from(lparam);
                    let clicked = msg == WM_LBUTTONUP
                        && press.is_some_and(|press| {
                            target.hit(point)
                                || target.opacity == 1
                                    && press.x.abs_diff(target.position.x + point.x) <= 3
                                    && press.y.abs_diff(target.position.y + point.y) <= 3
                        })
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

fn tree_is_topmost(window: HWND) -> bool {
    unsafe { (GetWindowLongW(window, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST) != 0 }
}

unsafe extern "system" fn tree_proc(
    window: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // Defer recovery so SetWindowPos doesn't reenter the current position change.
    if msg == WM_WINDOWPOSCHANGED
        && unsafe { IsWindowVisible(window) != 0 }
        && !tree_is_topmost(window)
    {
        unsafe { PostMessageW(window, RESTORE_TREE_ORDER, 0, 0) };
    }
    let handled = with_app(|app| {
        if msg == app.taskbar_created && app.taskbar_created != 0 {
            app.add_tray();
            app.restore_tree_order();
            return true;
        }
        match msg {
            TRAY => match lparam as u16 as u32 {
                WM_CONTEXTMENU | WM_RBUTTONUP => app.menu(),
                NIN_SELECT | TRAY_KEY_SELECT | WM_LBUTTONDBLCLK => app.open_editor(),
                _ => {}
            },
            WM_COMMAND => app.command(wparam as u16 as u32),
            RESTORE_TREE_ORDER => app.restore_tree_order_if_needed(),
            WM_TIMER => match wparam {
                CLOCK_TIMER => {
                    app.clock();
                    app.restore_tree_order_if_needed();
                }
                GLOW_TIMER if !app.locked && !app.squirrel.has_packed_visit() => {
                    app.refresh_tree(false);
                }
                EFFECT_TIMER => app.effect_tick(),
                SQUIRREL_TIMER => app.squirrel_tick(),
                UPDATE_TIMER => app.poll_update(),
                SQUIRREL_PACK_TIMER => app.poll_squirrel_pack(),
                _ => {}
            },
            WM_POWERBROADCAST
                if matches!(wparam as u32, PBT_APMRESUMEAUTOMATIC | PBT_APMRESUMESUSPEND) =>
            {
                app.resume_clock();
                app.display_changed();
            }
            WM_TIMECHANGE | WM_POWERBROADCAST => {
                app.restore_clock();
                app.refresh_tree(true);
                app.sync_editor_preview(true);
            }
            WM_WTSSESSION_CHANGE => match wparam as u32 {
                WTS_SESSION_LOCK => {
                    app.locked = true;
                    app.remove_effect();
                    app.squirrel.reset();
                    app.refresh_tree(false);
                    app.sync_glow_timer();
                    app.sync_editor_preview(false);
                }
                WTS_SESSION_UNLOCK => {
                    app.locked = false;
                    app.resume_clock();
                    app.sync_editor_preview(true);
                    app.restore_tree_order();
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

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgba, RgbaImage};

    #[test]
    fn squirrel_hit_test_accepts_opaque_and_passes_through_transparent_pixels() {
        let mut mask = RgbaImage::new(4, 4);
        mask.put_pixel(2, 1, Rgba([180, 90, 40, 255]));
        assert!(sprite_pixel_opaque(&mask, 2, 1));
        assert!(!sprite_pixel_opaque(&mask, 0, 0));
        assert!(!sprite_pixel_opaque(&mask, -1, 1));
        assert!(!sprite_pixel_opaque(&mask, 4, 1));
    }

    #[test]
    fn installed_pack_windows_clicks_reach_feeding_and_save_once() {
        let Some(pack_path) = std::env::var_os("ELOCHKA_TEST_PACK") else {
            return;
        };
        let fixture = long_visits::test_pack(1, 4);
        let profile = fixture.path.with_extension("profile");
        std::fs::create_dir(&profile).unwrap();
        let installed_pack = profile.join(long_visits::ASSET);
        let settings_path = profile.join("settings.json");
        struct TestProfile(PathBuf);
        impl Drop for TestProfile {
            fn drop(&mut self) {
                APP.with(|cell| drop(cell.borrow_mut().take()));
                for name in ["settings.json", long_visits::ASSET] {
                    let _ = std::fs::remove_file(self.0.join(name));
                }
                let _ = std::fs::remove_dir(&self.0);
            }
        }
        let _profile = TestProfile(profile);
        let mut app = App::create(settings_path.clone(), &settings_path).unwrap();
        assert!(app.squirrel_pack.is_none());
        app.install_squirrel(Some(PathBuf::from(pack_path)));
        let work = app.squirrel_pack_work.as_ref().unwrap();
        let transfer = Arc::clone(&work.transfer);
        assert!(work.dialog.is_some(), "could not open the progress dialog");
        let deadline = Instant::now() + Duration::from_secs(15);
        while app.squirrel_pack_work.is_some() && Instant::now() < deadline {
            app.poll_squirrel_pack();
            std::thread::sleep(Duration::from_millis(25));
        }
        assert_eq!(transfer.received(), long_visits::FULL_SIZE);
        assert!(installed_pack.exists());
        assert!(!installed_pack.with_extension("pack.tmp").exists());
        assert!(app.squirrel_pack.as_ref().unwrap().is_full());
        eprintln!("Windows monitor DPI: {}", app.monitor.dpi);
        app.settings.squirrel = SquirrelMode::Hover;
        app.settings.hidden = true;
        app.feed_squirrel();
        app.settings.hidden = false;
        app.hidden_until = Some(Instant::now() + Duration::from_secs(60));
        app.feed_squirrel();
        app.hidden_until = None;
        app.locked = true;
        app.feed_squirrel();
        app.locked = false;
        app.editing_position = true;
        app.feed_squirrel();
        app.editing_position = false;
        assert!(app.settings.squirrel_days.is_empty());
        assert!(!app.squirrel.active());
        app.settings.placement = Placement::from_origin(
            app.monitor.work,
            app.inset(),
            app.tree_size(),
            POINT {
                x: app.monitor.work.left,
                y: app.monitor.work.top,
            },
        );
        APP.with(|cell| *cell.borrow_mut() = Some(app));

        for (route, (request_block, feed_block, sample_tick)) in
            [(8, 12, 150), (17, 19, 289), (23, 25, 255)]
                .into_iter()
                .enumerate()
        {
            let start = Instant::now();
            let (window, origin, opaque, transparent) = with_app(|app| {
                app.squirrel.reset();
                app.settings.height = if route == 2 { 468 } else { 200 };
                let poll = |app: &mut App, now| {
                    app.squirrel
                        .poll_with_pack(SquirrelMode::Hover, true, false, now, false, true)
                };
                poll(app, start - Duration::from_secs(1));
                assert!(poll(app, start));
                for tick in 1..=sample_tick {
                    poll(
                        app,
                        start + Duration::from_millis((tick * 1000_u64).div_ceil(24)),
                    );
                }
                assert_eq!(
                    app.squirrel.packed_pose().unwrap().frame.clip,
                    request_block
                );
                app.refresh_tree(true);
                let target = app.squirrel_target.as_ref().unwrap();
                assert_eq!(target.opacity, 1);
                let mut points = target.mask.enumerate_pixels();
                let (x, y, _) = points.find(|(_, _, rgba)| rgba[3] == 255).unwrap();
                let opaque = POINT {
                    x: x as i32,
                    y: y as i32,
                };
                let (x, y, _) = target
                    .mask
                    .enumerate_pixels()
                    .find(|(_, _, rgba)| rgba[3] == 0)
                    .unwrap();
                let transparent = POINT {
                    x: x as i32,
                    y: y as i32,
                };
                (target.window, target.position, opaque, transparent)
            })
            .unwrap();
            let coordinates =
                |x: i32, y: i32| (x as u16 as u32 | ((y as u16 as u32) << 16)) as LPARAM;
            unsafe {
                assert_eq!(
                    SendMessageW(
                        window,
                        WM_NCHITTEST,
                        0,
                        coordinates(origin.x + opaque.x, origin.y + opaque.y)
                    ),
                    HTCLIENT as LRESULT
                );
                assert_eq!(
                    SendMessageW(
                        window,
                        WM_NCHITTEST,
                        0,
                        coordinates(origin.x + transparent.x, origin.y + transparent.y)
                    ),
                    HTTRANSPARENT as LRESULT
                );
                assert_eq!(
                    WindowFromPoint(POINT {
                        x: origin.x + opaque.x,
                        y: origin.y + opaque.y
                    }),
                    window
                );
                assert_ne!(
                    WindowFromPoint(POINT {
                        x: origin.x + transparent.x,
                        y: origin.y + transparent.y
                    }),
                    window
                );
                SendMessageW(
                    window,
                    WM_LBUTTONDOWN,
                    0,
                    coordinates(transparent.x, transparent.y),
                );
                SendMessageW(
                    window,
                    WM_LBUTTONUP,
                    0,
                    coordinates(transparent.x, transparent.y),
                );
            }
            assert_eq!(
                with_app(|app| app.settings.squirrel_days.len()),
                Some(usize::from(route > 0))
            );
            unsafe {
                SendMessageW(window, WM_LBUTTONDOWN, 0, coordinates(opaque.x, opaque.y));
                SendMessageW(window, WM_LBUTTONUP, 0, coordinates(opaque.x, opaque.y));
            }
            with_app(|app| {
                assert_eq!(app.settings.squirrel_days.len(), 1);
                assert!(!app.squirrel.packed_pose().unwrap().clickable);
                for tick in sample_tick + 1..sample_tick + 300 {
                    app.squirrel.poll_with_pack(
                        SquirrelMode::Hover,
                        true,
                        false,
                        start + Duration::from_millis((tick * 1000_u64).div_ceil(24)),
                        true,
                        true,
                    );
                    if let Some(pose) = app.squirrel.packed_pose()
                        && pose.phrase.is_some()
                    {
                        assert_eq!(pose.frame.clip, feed_block);
                        app.refresh_tree(false);
                        assert!(app.squirrel_bubble.is_some());
                        return;
                    }
                }
                panic!("feeding did not show its thanks caption");
            })
            .unwrap();
        }
        let tree = with_app(|app| {
            app.squirrel.reset();
            app.window
        })
        .unwrap();
        let tray_feed = Instant::now();
        unsafe { SendMessageW(tree, WM_COMMAND, MENU_FEED as WPARAM, 0) };
        with_app(|app| {
            for tick in 1..300 {
                app.squirrel.poll_with_pack(
                    SquirrelMode::Hover,
                    false,
                    false,
                    tray_feed + Duration::from_millis((tick * 1000_u64).div_ceil(24)),
                    true,
                    true,
                );
                if let Some(pose) = app.squirrel.packed_pose()
                    && pose.phrase.is_some()
                {
                    assert_eq!(pose.frame.clip, 14);
                    assert_eq!(app.settings.squirrel_days.len(), 1);
                    return;
                }
            }
            panic!("tray feed did not show a caption after the jump");
        })
        .unwrap();
        assert_eq!(Settings::load(&settings_path).0.squirrel_days.len(), 1);
    }

    #[test]
    fn about_text_reports_version_without_3d_model_attribution() {
        assert!(ABOUT_TEXT.contains(env!("CARGO_PKG_VERSION")));
        assert!(!ABOUT_TEXT.contains("MajorNightmare"));
        assert!(!ABOUT_TEXT.contains("blendswap.com"));
        assert!(!ABOUT_TEXT.contains("3D-модель"));
        assert!(!ABOUT_TEXT.contains("CC BY 4.0"));
    }
}
