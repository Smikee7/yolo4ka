use crate::model::{wide, wide_path};
use image::{Pixel, Rgba, RgbaImage};
use std::{
    env, fs, io,
    mem::{size_of, transmute},
    path::{Path, PathBuf},
    ptr::{null, null_mut},
    slice,
    sync::OnceLock,
};
use windows::Win32::{
    Foundation::HANDLE,
    System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
        CoTaskMemFree, CoUninitialize, IPersistFile,
    },
    UI::Shell::{
        CLSID_ProgressDialog, FOLDERID_Startup, IProgressDialog, IShellLinkW, KF_FLAG_DEFAULT,
        PROGDLG_NOTIME, SHGetKnownFolderPath, ShellLink,
    },
};
use windows::core::{ComInterface, PCWSTR};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, POINT, RECT, SIZE},
    Graphics::Gdi::*,
    System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW},
    UI::{HiDpi::MDT_EFFECTIVE_DPI, WindowsAndMessaging::*},
};

type GetMonitorDpi = unsafe extern "system" fn(HMONITOR, i32, *mut u32, *mut u32) -> i32;

fn monitor_dpi(handle: HMONITOR) -> u32 {
    static GET_MONITOR_DPI: OnceLock<Option<GetMonitorDpi>> = OnceLock::new();
    let get_dpi = GET_MONITOR_DPI.get_or_init(|| unsafe {
        // Keep the system library loaded for the lifetime of the cached function pointer.
        let module = LoadLibraryExW(
            windows_sys::w!("shcore.dll"),
            null_mut(),
            LOAD_LIBRARY_SEARCH_SYSTEM32,
        );
        if module.is_null() {
            return None;
        }
        let address = GetProcAddress(module, c"GetDpiForMonitor".as_ptr().cast())?;
        Some(transmute::<
            unsafe extern "system" fn() -> isize,
            GetMonitorDpi,
        >(address))
    });
    if let Some(get_dpi) = get_dpi {
        let mut x = 0;
        let mut y = 0;
        if unsafe { get_dpi(handle, MDT_EFFECTIVE_DPI, &mut x, &mut y) } >= 0 && x > 0 {
            return x.max(96);
        }
    }
    let dc = unsafe { GetDC(null_mut()) };
    if dc.is_null() {
        return 96;
    }
    let dpi = unsafe { GetDeviceCaps(dc, LOGPIXELSX as i32) };
    unsafe { ReleaseDC(null_mut(), dc) };
    dpi.max(96) as u32
}

#[derive(Clone)]
pub struct Monitor {
    pub name: String,
    pub work: RECT,
    pub screen: RECT,
    pub dpi: u32,
    pub primary: bool,
}

struct ComApartment;

impl Drop for ComApartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() };
    }
}

pub struct PackProgressDialog {
    dialog: IProgressDialog,
    _apartment: ComApartment,
}

impl PackProgressDialog {
    pub fn open(owner: HWND, title: &str, description: &str) -> io::Result<Self> {
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).map_err(io::Error::other)?;
            let apartment = ComApartment;
            let dialog: IProgressDialog =
                CoCreateInstance(&CLSID_ProgressDialog, None, CLSCTX_INPROC_SERVER)
                    .map_err(io::Error::other)?;
            dialog
                .SetTitle(PCWSTR(wide(title).as_ptr()))
                .map_err(io::Error::other)?;
            dialog
                .SetLine(1, PCWSTR(wide(description).as_ptr()), false, None)
                .map_err(io::Error::other)?;
            dialog
                .SetCancelMsg(PCWSTR(wide("Останавливаем установку…").as_ptr()), None)
                .map_err(io::Error::other)?;
            dialog
                .StartProgressDialog(
                    windows::Win32::Foundation::HWND(owner as isize),
                    None,
                    PROGDLG_NOTIME,
                    None,
                )
                .map_err(io::Error::other)?;
            Ok(Self {
                dialog,
                _apartment: apartment,
            })
        }
    }

    pub fn update(&self, received: usize, total: usize) {
        let line = if received == total {
            "Проверяем и устанавливаем пак…".to_owned()
        } else {
            let mib = (1024 * 1024) as f64;
            format!(
                "{:.1} из {:.1} МиБ",
                received as f64 / mib,
                total as f64 / mib
            )
        };
        unsafe {
            let _ = self.dialog.SetProgress64(received as u64, total as u64);
            let _ = self
                .dialog
                .SetLine(2, PCWSTR(wide(&line).as_ptr()), false, None);
        }
    }

    pub fn cancelled(&self) -> bool {
        unsafe { self.dialog.HasUserCancelled().as_bool() }
    }
}

impl Drop for PackProgressDialog {
    fn drop(&mut self) {
        let _ = unsafe { self.dialog.StopProgressDialog() };
    }
}

pub fn pick_pack_file(owner: HWND) -> io::Result<Option<PathBuf>> {
    use std::{ffi::OsString, os::windows::ffi::OsStringExt};
    use windows_sys::Win32::UI::Controls::Dialogs::*;

    let mut filename = vec![0u16; 32_768];
    let filter: Vec<u16> = "Паки белочки (*.pack)\0*.pack\0\0".encode_utf16().collect();
    let title = wide("Выберите скачанный пак «Лесные визиты»");
    let mut request = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner,
        lpstrFilter: filter.as_ptr(),
        lpstrFile: filename.as_mut_ptr(),
        nMaxFile: filename.len() as u32,
        lpstrTitle: title.as_ptr(),
        Flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_EXPLORER,
        ..Default::default()
    };
    if unsafe { GetOpenFileNameW(&mut request) } != 0 {
        let length = filename
            .iter()
            .position(|&unit| unit == 0)
            .unwrap_or(filename.len());
        return Ok(Some(PathBuf::from(OsString::from_wide(
            &filename[..length],
        ))));
    }
    let error = unsafe { CommDlgExtendedError() };
    if error != 0 {
        return Err(io::Error::other(format!(
            "Ошибка выбора файла (0x{error:04x})."
        )));
    }
    Ok(None)
}

impl Monitor {
    fn from_handle(handle: HMONITOR) -> Option<Self> {
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        if unsafe { GetMonitorInfoW(handle, &mut info.monitorInfo) } == 0 {
            return None;
        }
        let length = info
            .szDevice
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(info.szDevice.len());
        Some(Self {
            name: String::from_utf16_lossy(&info.szDevice[..length]),
            work: info.monitorInfo.rcWork,
            screen: info.monitorInfo.rcMonitor,
            dpi: monitor_dpi(handle),
            primary: info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
        })
    }

    pub fn at(point: POINT) -> Option<Self> {
        Self::from_handle(unsafe { MonitorFromPoint(point, MONITOR_DEFAULTTONEAREST) })
    }

    pub fn for_window(window: HWND) -> Option<Self> {
        if window.is_null() {
            return None;
        }
        Self::from_handle(unsafe { MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST) })
    }

    pub fn contains(&self, point: POINT) -> bool {
        (self.screen.left..self.screen.right).contains(&point.x)
            && (self.screen.top..self.screen.bottom).contains(&point.y)
    }
}

pub fn monitors() -> Vec<Monitor> {
    unsafe extern "system" fn collect(handle: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> i32 {
        let items = unsafe { &mut *(data as *mut Vec<Monitor>) };
        if let Some(monitor) = Monitor::from_handle(handle) {
            items.push(monitor);
        }
        1
    }
    let mut items: Vec<Monitor> = Vec::new();
    unsafe {
        EnumDisplayMonitors(
            null_mut(),
            null(),
            Some(collect),
            &mut items as *mut _ as LPARAM,
        )
    };
    items.sort_by_key(|monitor| !monitor.primary);
    items
}

pub fn monitor_for(name: &str) -> Monitor {
    let monitors = monitors();
    if let Some(monitor) = monitors
        .iter()
        .find(|monitor| monitor.name == name)
        .or(monitors.first())
    {
        return monitor.clone();
    }
    let mut work = RECT {
        left: 0,
        top: 0,
        right: 1024,
        bottom: 768,
    };
    unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut work as *mut RECT).cast(), 0) };
    Monitor {
        name: String::new(),
        work,
        screen: work,
        dpi: 96,
        primary: true,
    }
}

pub fn point_from(lparam: LPARAM) -> POINT {
    POINT {
        x: lparam as i16 as i32,
        y: (lparam >> 16) as i16 as i32,
    }
}

pub fn scale(value: i32, dpi: u32) -> i32 {
    (value * dpi as i32 + 48) / 96
}

pub struct Surface {
    pub dc: HDC,
    bitmap: HBITMAP,
    previous: HGDIOBJ,
    bits: *mut u8,
    pub width: i32,
    pub height: i32,
}

impl Surface {
    pub fn new(width: i32, height: i32) -> io::Result<Self> {
        let mut info = BITMAPINFO::default();
        info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = width;
        info.bmiHeader.biHeight = -height;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        let mut bits = null_mut();
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            if dc.is_null() {
                return Err(io::Error::last_os_error());
            }
            let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if bitmap.is_null() {
                let error = io::Error::last_os_error();
                DeleteDC(dc);
                return Err(error);
            }
            let previous = SelectObject(dc, bitmap);
            let surface = Self {
                dc,
                bitmap,
                previous,
                bits: bits.cast(),
                width,
                height,
            };
            std::ptr::write_bytes(surface.bits, 0, (width * height * 4) as usize);
            Ok(surface)
        }
    }

    pub fn pixels(&mut self) -> &mut [u8] {
        unsafe { slice::from_raw_parts_mut(self.bits, (self.width * self.height * 4) as usize) }
    }

    pub fn load(&mut self, image: &RgbaImage) {
        for (target, source) in self
            .pixels()
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(image.pixels())
        {
            let [r, g, b, a] = source.0;
            let alpha = u16::from(a);
            let premul = |c| ((u16::from(c) * alpha + 127) / 255) as u8;
            target.copy_from_slice(&[premul(b), premul(g), premul(r), a]);
        }
    }

    pub fn overlay(&self, window: HWND, x: i32, y: i32, opacity: u8) {
        let point = POINT { x, y };
        let source = POINT { x: 0, y: 0 };
        let size = SIZE {
            cx: self.width,
            cy: self.height,
        };
        let blend = blend(opacity);
        unsafe {
            UpdateLayeredWindow(
                window,
                null_mut(),
                &point,
                &size,
                self.dc,
                &source,
                0,
                &blend,
                ULW_ALPHA,
            );
        }
    }

    pub fn paint(&self, dc: HDC, x: i32, y: i32) {
        unsafe {
            AlphaBlend(
                dc,
                x,
                y,
                self.width,
                self.height,
                self.dc,
                0,
                0,
                self.width,
                self.height,
                blend(255),
            );
        }
    }

    pub fn copy_to(&self, dc: HDC, x: i32, y: i32) {
        unsafe { BitBlt(dc, x, y, self.width, self.height, self.dc, 0, 0, SRCCOPY) };
    }

    pub fn icon(&self) -> HICON {
        unsafe {
            let mask = CreateBitmap(self.width, self.height, 1, 1, null());
            let icon = CreateIconIndirect(&ICONINFO {
                fIcon: 1,
                xHotspot: 0,
                yHotspot: 0,
                hbmMask: mask,
                hbmColor: self.bitmap,
            });
            DeleteObject(mask);
            icon
        }
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.previous);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

fn blend(opacity: u8) -> BLENDFUNCTION {
    BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        BlendFlags: 0,
        SourceConstantAlpha: opacity,
        AlphaFormat: AC_SRC_ALPHA as u8,
    }
}

pub fn font(family: &str, height: i32, bold: bool) -> HFONT {
    unsafe {
        CreateFontW(
            -height.max(1),
            0,
            0,
            0,
            if bold { FW_BOLD } else { FW_NORMAL } as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            OUT_DEFAULT_PRECIS as u32,
            CLIP_DEFAULT_PRECIS as u32,
            ANTIALIASED_QUALITY as u32,
            0,
            wide(family).as_ptr(),
        )
    }
}

pub fn fit_font_size(value: &str, bounds: RECT, family: &str, maximum: i32, bold: bool) -> i32 {
    let available_width = bounds.right - bounds.left;
    let available_height = bounds.bottom - bounds.top;
    let utf16 = wide(value);
    unsafe {
        let dc = CreateCompatibleDC(null_mut());
        if dc.is_null() {
            return maximum;
        }
        let size = (1..=maximum).rev().find(|&size| {
            let style = font(family, size, bold);
            if style.is_null() {
                return false;
            }
            let previous = SelectObject(dc, style);
            let mut measured = RECT::default();
            DrawTextW(
                dc,
                utf16.as_ptr(),
                -1,
                &mut measured,
                DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX,
            );
            SelectObject(dc, previous);
            DeleteObject(style);
            measured.right <= available_width && measured.bottom <= available_height
        });
        DeleteDC(dc);
        size.unwrap_or(1)
    }
}

pub fn text(
    image: &mut RgbaImage,
    value: &str,
    bounds: RECT,
    face: &str,
    size: i32,
    color: [u8; 4],
    bold: bool,
) {
    let width = bounds.right - bounds.left;
    let height = bounds.bottom - bounds.top;
    if width <= 0 || height <= 0 {
        return;
    }
    let Ok(mut mask) = Surface::new(width, height) else {
        return;
    };
    let face = font(face, size, bold);
    let utf16 = wide(value);
    unsafe {
        let previous = SelectObject(mask.dc, face);
        SetTextColor(mask.dc, 0x00ff_ffff);
        SetBkMode(mask.dc, TRANSPARENT as i32);
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: width,
            bottom: height,
        };
        DrawTextW(
            mask.dc,
            utf16.as_ptr(),
            -1,
            &mut rect,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS,
        );
        GdiFlush();
        SelectObject(mask.dc, previous);
        DeleteObject(face);
    }
    for (index, pixel) in mask.pixels().as_chunks::<4>().0.iter().enumerate() {
        if pixel[0] == 0 {
            continue;
        }
        let x = bounds.left + index as i32 % width;
        let y = bounds.top + index as i32 / width;
        if x >= 0 && y >= 0 && x < image.width() as i32 && y < image.height() as i32 {
            let alpha = (u16::from(pixel[0]) * u16::from(color[3]) / 255) as u8;
            image
                .get_pixel_mut(x as u32, y as u32)
                .blend(&Rgba([color[0], color[1], color[2], alpha]));
        }
    }
}

pub fn startup_link() -> io::Result<PathBuf> {
    unsafe {
        let location = SHGetKnownFolderPath(&FOLDERID_Startup, KF_FLAG_DEFAULT, HANDLE(0))
            .map_err(io::Error::other)?;
        let value = location.to_string().map_err(io::Error::other);
        CoTaskMemFree(Some(location.0.cast()));
        Ok(PathBuf::from(value?).join("Ёлочка.lnk"))
    }
}

pub fn set_startup(enabled: bool) -> io::Result<()> {
    let link_path = startup_link()?;
    if !enabled {
        return match fs::remove_file(&link_path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            result => result,
        };
    }
    write_link(&env::current_exe()?, &link_path)
}

fn write_link(exe: &Path, link_path: &Path) -> io::Result<()> {
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).map_err(io::Error::other)?;
        let result = (|| {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            link.SetPath(PCWSTR(wide_path(exe).as_ptr()))?;
            link.SetDescription(PCWSTR(wide("Ёлочка и офисные напоминания").as_ptr()))?;
            let file: IPersistFile = link.cast()?;
            file.Save(PCWSTR(wide_path(link_path).as_ptr()), true)
        })();
        CoUninitialize();
        result.map_err(io::Error::other)
    }
}

pub fn button_checked(window: HWND) -> bool {
    unsafe { SendMessageW(window, BM_GETCHECK, 0, 0) == 1 }
}

pub fn set_checked(window: HWND, checked: bool) {
    unsafe { SendMessageW(window, BM_SETCHECK, usize::from(checked), 0) };
}

pub fn control_text(window: HWND) -> String {
    let length = unsafe { GetWindowTextLengthW(window) }.max(0);
    let mut buffer = vec![0_u16; length as usize + 1];
    let copied = unsafe { GetWindowTextW(window, buffer.as_mut_ptr(), length + 1) }.max(0);
    String::from_utf16_lossy(&buffer[..copied as usize])
}

pub unsafe fn set_window_long_ptr(window: HWND, index: WINDOW_LONG_PTR_INDEX, value: isize) {
    #[cfg(target_pointer_width = "32")]
    let value = value as i32;
    unsafe { SetWindowLongPtrW(window, index, value) };
}

#[cfg(test)]
mod tests {
    #[test]
    fn windows_writes_a_shortcut_for_the_executable() {
        let filename = format!("elochka-{}-test.lnk", std::process::id());
        let path = std::env::temp_dir().join(filename);
        let exe = std::env::current_exe().unwrap();
        super::write_link(&exe, &path).expect("create Shell shortcut");
        let bytes = std::fs::read(&path);
        std::fs::remove_file(&path).expect("remove temporary shortcut");
        let bytes = bytes.expect("read Windows shortcut");
        assert_eq!(&bytes[..4], &[0x4c, 0, 0, 0]);
    }
}
