//! An optional, local-only information window. No payment or tracking calls.
mod cards;

use crate::{ABOUT_TEXT, model::wide};
use std::{cell::Cell, ptr::null_mut, sync::OnceLock};
use windows_sys::Win32::{
    Foundation::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{Controls::EM_SETSEL, Input::KeyboardAndMouse::SetFocus, WindowsAndMessaging::*},
};

pub const CAPTION: &str = "Ёлочка бесплатна. Поддержка по желанию и ничего не разблокирует.";
pub const ACTION: &str = "Сказать спасибо автору";

// Dialog and control IDs in assets/support.rc.
const ABOUT: u16 = 201;
const SUPPORT: u16 = 202;
const DESCRIPTION: i32 = 10;
const THANKS: i32 = 11;
const NUMBER: i32 = 20;
const COPY: i32 = 30;

fn numbers() -> Option<&'static [String; 3]> {
    static NUMBERS: OnceLock<Option<[String; 3]>> = OnceLock::new();
    NUMBERS
        .get_or_init(|| {
            #[cfg(not(test))]
            let fields = [
                option_env!("ELOCHKA_SUPPORT_VTB"),
                option_env!("ELOCHKA_SUPPORT_SBER"),
                option_env!("ELOCHKA_SUPPORT_FREEDOM"),
            ];
            // Even a test built in the private environment must only see fixtures.
            #[cfg(test)]
            let fake = ["0", "1", "2"].map(|digit| digit.repeat(16));
            #[cfg(test)]
            let fields = fake.each_ref().map(|value| Some(value.as_str()));
            cards::prepare(fields)
        })
        .as_ref()
}

pub fn enabled() -> bool {
    numbers().is_some()
}

// One modeless dialog for both routes. A modal loop inside App::command would
// hold the App borrow and swallow timer, repaint and reminder messages.
thread_local! {
    static ACTIVE: Cell<(HWND, u16)> = const { Cell::new((null_mut(), 0)) };
}

pub fn handle_message(message: &MSG) -> bool {
    let (window, _) = ACTIVE.get();
    !window.is_null() && unsafe { IsDialogMessageW(window, message) != 0 }
}

pub fn show_about() -> bool {
    show(ABOUT)
}

pub fn show_cards() -> bool {
    show(SUPPORT)
}

fn show(page: u16) -> bool {
    let Some(rows) = numbers() else {
        return false;
    };
    let (current, active) = ACTIVE.get();
    unsafe {
        if active == page {
            SetForegroundWindow(current);
            return true;
        }
        let dialog = CreateDialogParamW(
            GetModuleHandleW(std::ptr::null()),
            page as usize as *const u16,
            null_mut(),
            Some(procedure),
            0,
        );
        if dialog.is_null() {
            return false;
        }
        let description = if page == ABOUT { ABOUT_TEXT } else { CAPTION };
        SetDlgItemTextW(dialog, DESCRIPTION, wide(description).as_ptr());
        if page == SUPPORT {
            for (index, row) in rows.iter().enumerate() {
                if SetDlgItemTextW(dialog, NUMBER + index as i32, wide(row).as_ptr()) == 0 {
                    DestroyWindow(dialog);
                    return false;
                }
            }
        }
        ACTIVE.set((dialog, page));
        if !current.is_null() {
            DestroyWindow(current);
        }
        ShowWindow(dialog, SW_SHOWNORMAL);
        SetForegroundWindow(dialog);
    }
    true
}

unsafe extern "system" fn procedure(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> isize {
    let command = wparam as u16 as i32;
    match message {
        WM_INITDIALOG => 1,
        WM_CLOSE | WM_COMMAND if message == WM_CLOSE || matches!(command, IDOK | IDCANCEL) => {
            unsafe { DestroyWindow(window) };
            1
        }
        WM_COMMAND if command == THANKS && wparam >> 16 == 0 => {
            show_cards();
            1
        }
        WM_COMMAND if (COPY..COPY + 3).contains(&command) && wparam >> 16 == 0 && lparam != 0 => {
            // Keep selection visible for a keyboard copy if the clipboard is busy.
            unsafe {
                let edit = GetDlgItem(window, NUMBER + command - COPY);
                SetFocus(edit);
                SendMessageW(edit, EM_SETSEL, 0, -1);
                SendMessageW(edit, WM_COPY, 0, 0);
            }
            1
        }
        WM_NCDESTROY if ACTIVE.get().0 == window => {
            ACTIVE.set((null_mut(), 0));
            0
        }
        _ => 0,
    }
}

#[cfg(test)]
#[test]
#[ignore = "Opens native windows and registers application classes; run in isolation"]
fn support_window_routes() {
    use crate::{APP, App, MENU_ABOUT, MENU_SETTINGS, platform::control_text, with_app};
    use std::fs;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;

    let folder = std::env::temp_dir().join(format!("elochka-support-{}", std::process::id()));
    fs::create_dir(&folder).unwrap();
    let path = folder.join("settings.json");
    let app = App::create(path.clone(), &path).unwrap();
    let tree = app.window;
    APP.with(|cell| *cell.borrow_mut() = Some(app));
    let click = |window, id, caption: &str| unsafe {
        let button = GetDlgItem(window, id);
        assert!(IsWindowVisible(button) != 0 && IsWindowEnabled(button) != 0);
        assert_eq!(control_text(button), caption);
        SendMessageW(button, BM_CLICK, 0, 0);
    };
    let check_cards = || unsafe {
        let (window, page) = ACTIVE.get();
        assert_eq!(page, SUPPORT);
        assert!(IsWindowVisible(window) != 0);
        for (index, expected) in numbers().unwrap().iter().enumerate() {
            let edit = GetDlgItem(window, NUMBER + index as i32);
            assert!(GetWindowLongW(edit, GWL_STYLE) & ES_READONLY != 0);
            assert!(control_text(edit) == *expected);
            assert_eq!(
                control_text(GetDlgItem(window, COPY + index as i32)),
                "Копировать"
            );
        }
        SendMessageW(window, WM_CLOSE, 0, 0);
        assert!(ACTIVE.get().0.is_null());
    };
    unsafe { SendMessageW(tree, WM_COMMAND, MENU_SETTINGS as WPARAM, 0) };
    let settings = with_app(|app| app.editor.as_ref().unwrap().window).unwrap();
    assert_eq!(unsafe { IsWindowVisible(GetDlgItem(settings, 196)) }, 0);
    click(settings, 101, "Напоминания");
    click(settings, 196, ACTION);
    check_cards();

    // Guard against accidentally opening a modal fallback in a headless test.
    assert!(show_about());
    unsafe { SendMessageW(ACTIVE.get().0, WM_CLOSE, 0, 0) };
    unsafe { SendMessageW(tree, WM_COMMAND, MENU_ABOUT as WPARAM, 0) };
    let (first, page) = ACTIVE.get();
    assert_eq!(page, ABOUT);
    click(first, THANKS, ACTION);
    assert_eq!(unsafe { IsWindow(first) }, 0);
    check_cards();
    assert!(!path.exists());
    APP.with(|cell| drop(cell.borrow_mut().take()));
    fs::remove_dir(&folder).unwrap();
}
