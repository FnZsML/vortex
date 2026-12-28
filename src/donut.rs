use std::f64::consts::PI;
use std::ffi::c_void;
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};

use windows_sys::core::{GUID, HRESULT};
use windows_sys::Win32::Foundation::{
    COLORREF, E_NOINTERFACE, HWND, LPARAM, LRESULT, POINT, POINTL, RECT, S_OK, WPARAM,
};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW, CreatePen,
    CreateSolidBrush, DeleteDC, DeleteObject, DrawTextW, Ellipse, EndPaint, FillRect,
    InvalidateRect, LineTo, MoveToEx, Pie, SelectObject, SetBkMode, SetTextColor, DT_CENTER,
    DT_SINGLELINE, DT_VCENTER, FW_BOLD, FW_EXTRABOLD, FW_SEMIBOLD, PAINTSTRUCT, PS_SOLID, SRCCOPY,
    TRANSPARENT,
};
use windows_sys::Win32::System::Com::{
    DVASPECT_CONTENT, FORMATETC, STGMEDIUM, TYMED_HGLOBAL,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Ole::{
    OleInitialize, OleUninitialize, RegisterDragDrop, ReleaseStgMedium, RevokeDragDrop,
    DROPEFFECT_COPY, DROPEFFECT_NONE,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CONTROL, VK_LBUTTON};
use windows_sys::Win32::UI::Shell::{
    DragQueryFileW, Shell_NotifyIconW, HDROP, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIM_ADD,
    NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconFromResourceEx, CreatePopupMenu, CreateWindowExW, DefWindowProcW,
    DestroyMenu, DestroyWindow, DispatchMessageW, FindWindowW, GetAncestor, GetClassNameW,
    GetCursorPos, GetMessageW, GetWindowTextW, KillTimer, LoadIconW, PostQuitMessage,
    RegisterClassW, SetForegroundWindow, SetLayeredWindowAttributes, SetTimer, SetWindowPos,
    ShowWindow, TrackPopupMenu, TranslateMessage, WindowFromPoint, CW_USEDEFAULT, GA_ROOT, HICON,
    HWND_TOPMOST, IDI_APPLICATION, LWA_COLORKEY, MF_SEPARATOR, MF_STRING, MSG, SWP_NOACTIVATE,
    SWP_SHOWWINDOW, SW_HIDE, TPM_BOTTOMALIGN, TPM_LEFTALIGN, WM_APP, WM_COMMAND, WM_DESTROY,
    WM_PAINT, WM_RBUTTONUP, WM_TIMER, WNDCLASSW, WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_POPUP,
};

static APP_ICON_ICO: &[u8] = include_bytes!("../assets/vortex.ico");

unsafe fn load_app_icon(size: i32) -> HICON {
    if APP_ICON_ICO.len() > 22 {
        let len = u32::from_le_bytes([
            APP_ICON_ICO[14],
            APP_ICON_ICO[15],
            APP_ICON_ICO[16],
            APP_ICON_ICO[17],
        ]) as usize;
        let off = u32::from_le_bytes([
            APP_ICON_ICO[18],
            APP_ICON_ICO[19],
            APP_ICON_ICO[20],
            APP_ICON_ICO[21],
        ]) as usize;
        if off + len <= APP_ICON_ICO.len() {
            let h = CreateIconFromResourceEx(
                APP_ICON_ICO[off..].as_ptr(),
                len as u32,
                1,
                0x0003_0000,
                size,
                size,
                0,
            );
            if !h.is_null() {
                return h;
            }
        }
    }
    LoadIconW(null_mut(), IDI_APPLICATION)
}

use crate::converter::{convert_file, shutdown_word_worker, TargetFormat};
use crate::updater::{
    check_for_update, download_and_apply_update, UpdateInfo, APP_VERSION,
};

const WM_TRAYICON: u32 = WM_APP + 1;
const ID_TRAY_EXIT: usize = 1001;
const ID_TRAY_CHECK_UPDATE: usize = 1002;
const ID_TRAY_UPDATE: usize = 1003;
const TIMER_POLL_DRAG: usize = 1;

const DONUT_SIZE: i32 = 340;
const OUTER_RADIUS: f64 = 136.0;
const ZOOM_OUTER_RADIUS: f64 = 154.0;
const INNER_RADIUS: f64 = 48.0;
const TRANSPARENT_KEY: COLORREF = 0x00FF00FF; // Magenta chroma key

static DONUT_VISIBLE: AtomicBool = AtomicBool::new(false);
static HOVER_SECTOR: AtomicIsize = AtomicIsize::new(-1);
static ACTIVE_FORMATS: OnceLock<Mutex<Vec<TargetFormat>>> = OnceLock::new();
static AVAILABLE_UPDATE: OnceLock<Mutex<Option<UpdateInfo>>> = OnceLock::new();

fn get_available_update() -> Option<UpdateInfo> {
    AVAILABLE_UPDATE
        .get_or_init(|| Mutex::new(None))
        .lock()
        .ok()
        .and_then(|g| g.clone())
}

fn set_available_update(info: Option<UpdateInfo>) {
    if let Ok(mut g) = AVAILABLE_UPDATE.get_or_init(|| Mutex::new(None)).lock() {
        *g = info;
    }
}

fn spawn_update_check(notify_if_latest: bool) {
    std::thread::spawn(move || {
        if !notify_if_latest {
            std::thread::sleep(std::time::Duration::from_secs(4));
        }
        match check_for_update() {
            Ok(Some(info)) => {
                let ver = info.version.clone();
                set_available_update(Some(info));
                unsafe {
                    show_tray_balloon(
                        MAIN_HWND,
                        &format!("Vortex v{ver} tersedia!"),
                        "Klik kanan icon Vortex di System Tray lalu pilih Update.",
                    );
                }
            }
            Ok(None) => {
                if notify_if_latest {
                    unsafe {
                        show_tray_balloon(
                            MAIN_HWND,
                            "Vortex sudah versi terbaru",
                            &format!("Kamu sudah memakai Vortex v{APP_VERSION}."),
                        );
                    }
                }
            }
            Err(e) => {
                if notify_if_latest {
                    unsafe {
                        show_tray_balloon(MAIN_HWND, "Vortex — Cek Update", &e);
                    }
                }
            }
        }
    });
}
static mut DRAG_START_X: i32 = 0;
static mut DRAG_START_Y: i32 = 0;
static mut DONUT_WIN_X: i32 = 0;
static mut DONUT_WIN_Y: i32 = 0;
static mut TRACKING_DRAG: bool = false;
static mut MAIN_HWND: HWND = null_mut();

fn active_formats() -> Vec<TargetFormat> {
    let lock = ACTIVE_FORMATS.get_or_init(|| Mutex::new(TargetFormat::all_donut().to_vec()));
    lock.lock()
        .map(|g| g.clone())
        .unwrap_or_else(|_| TargetFormat::all_donut().to_vec())
}

fn set_active_formats(fmts: Vec<TargetFormat>) {
    let lock = ACTIVE_FORMATS.get_or_init(|| Mutex::new(TargetFormat::all_donut().to_vec()));
    if let Ok(mut g) = lock.lock() {
        *g = if fmts.is_empty() {
            TargetFormat::all_donut().to_vec()
        } else {
            fmts
        };
    }
}

fn reset_active_formats() {
    set_active_formats(TargetFormat::all_donut().to_vec());
}

fn formats_for_files(files: &[PathBuf]) -> Vec<TargetFormat> {
    let mut exts: Vec<String> = files
        .iter()
        .filter_map(|f| f.extension().and_then(|e| e.to_str()))
        .map(|e| e.to_ascii_lowercase())
        .collect();
    exts.sort();
    exts.dedup();
    if exts.len() == 1 {
        TargetFormat::for_source_ext(&exts[0])
    } else {
        TargetFormat::all_donut().to_vec()
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

unsafe fn window_class_name(hwnd: HWND) -> String {
    if hwnd.is_null() {
        return String::new();
    }
    let mut buf = [0u16; 128];
    let len = GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) as usize;
    String::from_utf16_lossy(&buf[..len])
}

unsafe fn window_title(hwnd: HWND) -> String {
    if hwnd.is_null() {
        return String::new();
    }
    let mut buf = [0u16; 256];
    let len = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32) as usize;
    String::from_utf16_lossy(&buf[..len])
}

unsafe fn is_explorer_or_desktop_at(pt: POINT) -> bool {
    let under = WindowFromPoint(pt);
    if under.is_null() {
        return false;
    }
    let c1 = window_class_name(under);
    let root = GetAncestor(under, GA_ROOT);
    let c2 = window_class_name(root);
    let is_file_surface = |c: &str| {
        matches!(
            c,
            "CabinetWClass"
                | "ExploreWClass"
                | "Progman"
                | "WorkerW"
                | "#32770"
                | "DirectUIHWND"
                | "SysListView32"
                | "SHELLDLL_DefView"
                | "ShellTabWindowClass"
        )
    };
    if is_file_surface(&c1) || is_file_surface(&c2) {
        return true;
    }
    // Support RustyFiles (GPUI::Window with "rustyfiles" in root title)
    if c1 == "GPUI::Window" || c2 == "GPUI::Window" {
        let title = window_title(root).to_ascii_lowercase();
        if title.contains("rustyfiles") {
            return true;
        }
    }
    false
}

pub fn run_tray_and_donut() {
    unsafe {
        let class_name = wide("VortexDonutWindowClass");
        // Single-instance guard: exit quietly if Vortex is already running
        if !FindWindowW(class_name.as_ptr(), null()).is_null() {
            return;
        }

        OleInitialize(null());

        let hinstance = GetModuleHandleW(null());

        let wc = WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: load_app_icon(32),
            hCursor: null_mut(),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: class_name.as_ptr(),
        };
        RegisterClassW(&wc);

        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            class_name.as_ptr(),
            wide("Vortex").as_ptr(),
            WS_POPUP,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            DONUT_SIZE,
            DONUT_SIZE,
            null_mut(),
            null_mut(),
            hinstance,
            null(),
        );
        MAIN_HWND = hwnd;

        SetLayeredWindowAttributes(hwnd, TRANSPARENT_KEY, 255, LWA_COLORKEY);

        let drop_target = create_drop_target(hwnd);
        RegisterDragDrop(hwnd, drop_target as _);

        add_tray_icon(hwnd);
        show_tray_balloon(
            hwnd,
            "Vortex aktif di System Tray",
            "Langsung drag file di Explorer/Desktop (atau tahan Ctrl + drag) untuk memunculkan Donut Menu.",
        );
        spawn_update_check(false);

        // Poll mouse state every 20ms for smooth hover-zoom & instant drag trigger
        SetTimer(hwnd, TIMER_POLL_DRAG, 20, None);

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        KillTimer(hwnd, TIMER_POLL_DRAG);
        RevokeDragDrop(hwnd);
        drop_target_release(drop_target as *mut c_void);
        OleUninitialize();
        remove_tray_icon(hwnd);
        shutdown_word_worker();
    }
}

unsafe fn add_tray_icon(hwnd: HWND) {
    let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
    nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = 1;
    nid.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    nid.uCallbackMessage = WM_TRAYICON;
    nid.hIcon = load_app_icon(32);
    let tip = wide("Vortex — Drag file untuk convert");
    let len = tip.len().min(nid.szTip.len());
    nid.szTip[..len].copy_from_slice(&tip[..len]);
    Shell_NotifyIconW(NIM_ADD, &nid);
}

unsafe fn remove_tray_icon(hwnd: HWND) {
    let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
    nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = 1;
    Shell_NotifyIconW(NIM_DELETE, &nid);
}

unsafe fn show_tray_balloon(hwnd: HWND, title: &str, body: &str) {
    let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
    nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = 1;
    nid.uFlags = NIF_INFO;
    let t = wide(title);
    let b = wide(body);
    let tlen = t.len().min(nid.szInfoTitle.len());
    let blen = b.len().min(nid.szInfo.len());
    nid.szInfoTitle[..tlen].copy_from_slice(&t[..tlen]);
    nid.szInfo[..blen].copy_from_slice(&b[..blen]);
    Shell_NotifyIconW(NIM_MODIFY, &nid);
}

fn sector_from_point(px: i32, py: i32) -> Option<usize> {
    let cx = DONUT_SIZE as f64 / 2.0;
    let cy = DONUT_SIZE as f64 / 2.0;
    let dx = px as f64 - cx;
    let dy = py as f64 - cy;
    let dist = (dx * dx + dy * dy).sqrt();
    if dist < INNER_RADIUS || dist > ZOOM_OUTER_RADIUS + 8.0 {
        return None;
    }
    let count = active_formats().len();
    if count == 0 {
        return None;
    }
    let mut angle = dy.atan2(dx) + PI / 2.0; // 0 at top
    if angle < 0.0 {
        angle += 2.0 * PI;
    }
    let idx = ((angle / (2.0 * PI)) * count as f64).floor() as usize % count;
    Some(idx)
}

unsafe fn poll_drag(hwnd: HWND) {
    let ctrl_down = (GetAsyncKeyState(VK_CONTROL as i32) as u16 & 0x8000) != 0;
    let lbtn_down = (GetAsyncKeyState(VK_LBUTTON as i32) as u16 & 0x8000) != 0;

    let mut pt = POINT { x: 0, y: 0 };
    GetCursorPos(&mut pt);

    if lbtn_down {
        if !TRACKING_DRAG {
            if ctrl_down || is_explorer_or_desktop_at(pt) {
                TRACKING_DRAG = true;
                DRAG_START_X = pt.x;
                DRAG_START_Y = pt.y;
            }
        } else if !DONUT_VISIBLE.load(Ordering::Relaxed) {
            let dx = (pt.x - DRAG_START_X).abs();
            let dy = (pt.y - DRAG_START_Y).abs();
            if dx > 16 || dy > 16 {
                DONUT_VISIBLE.store(true, Ordering::Relaxed);
                HOVER_SECTOR.store(-1, Ordering::Relaxed);
                let left = pt.x - DONUT_SIZE / 2;
                let top = pt.y - DONUT_SIZE / 2;
                DONUT_WIN_X = left;
                DONUT_WIN_Y = top;
                SetWindowPos(
                    hwnd,
                    HWND_TOPMOST,
                    left,
                    top,
                    DONUT_SIZE,
                    DONUT_SIZE,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
                InvalidateRect(hwnd, null(), 0);
            }
        } else {
            // Update hover sector in real-time while dragging over the donut
            let rel_x = pt.x - DONUT_WIN_X;
            let rel_y = pt.y - DONUT_WIN_Y;
            let new_hover = sector_from_point(rel_x, rel_y)
                .map(|i| i as isize)
                .unwrap_or(-1);
            if new_hover != HOVER_SECTOR.load(Ordering::Relaxed) {
                HOVER_SECTOR.store(new_hover, Ordering::Relaxed);
                InvalidateRect(hwnd, null(), 0);
            }
        }
    } else {
        TRACKING_DRAG = false;
        if DONUT_VISIBLE.load(Ordering::Relaxed) {
            // Hide if mouse was released outside or without triggering drop
            DONUT_VISIBLE.store(false, Ordering::Relaxed);
            HOVER_SECTOR.store(-1, Ordering::Relaxed);
            reset_active_formats();
            ShowWindow(hwnd, SW_HIDE);
        }
    }
}

unsafe fn paint_donut(hwnd: HWND) {
    let mut ps: PAINTSTRUCT = std::mem::zeroed();
    let screen_hdc = BeginPaint(hwnd, &mut ps);

    // Double-buffered offscreen DC to eliminate flicker on hover-zoom
    let hdc = CreateCompatibleDC(screen_hdc);
    let bmp = CreateCompatibleBitmap(screen_hdc, DONUT_SIZE, DONUT_SIZE);
    let old_bmp = SelectObject(hdc, bmp as _);

    // Fill background with transparent chroma key
    let key_brush = CreateSolidBrush(TRANSPARENT_KEY);
    let full_rect = RECT {
        left: 0,
        top: 0,
        right: DONUT_SIZE,
        bottom: DONUT_SIZE,
    };
    FillRect(hdc, &full_rect, key_brush);
    DeleteObject(key_brush as _);

    let cx = DONUT_SIZE / 2;
    let cy = DONUT_SIZE / 2;
    let r_out = OUTER_RADIUS as i32;
    let r_in = INNER_RADIUS as i32;
    let hover = HOVER_SECTOR.load(Ordering::Relaxed);

    // Soft outer depth rim (subtle elevation ring)
    let rim_brush = CreateSolidBrush(rgb(15, 16, 24));
    let rim_pen = CreatePen(PS_SOLID, 2, rgb(42, 45, 68));
    let old_brush = SelectObject(hdc, rim_brush as _);
    let old_pen = SelectObject(hdc, rim_pen as _);
    Ellipse(
        hdc,
        cx - r_out - 4,
        cy - r_out - 4,
        cx + r_out + 4,
        cy + r_out + 4,
    );

    // Main donut surface
    let bg_brush = CreateSolidBrush(rgb(26, 28, 40));
    let border_pen = CreatePen(PS_SOLID, 2, rgb(99, 102, 241));
    SelectObject(hdc, bg_brush as _);
    SelectObject(hdc, border_pen as _);
    Ellipse(hdc, cx - r_out, cy - r_out, cx + r_out, cy + r_out);

    // Radial divider lines
    let formats = active_formats();
    let count = formats.len();
    let div_pen = CreatePen(PS_SOLID, 1, rgb(52, 56, 78));
    SelectObject(hdc, div_pen as _);
    for i in 0..count {
        let angle = (i as f64 / count as f64) * 2.0 * PI - PI / 2.0;
        let x1 = cx + (INNER_RADIUS * angle.cos()) as i32;
        let y1 = cy + (INNER_RADIUS * angle.sin()) as i32;
        let x2 = cx + (OUTER_RADIUS * angle.cos()) as i32;
        let y2 = cy + (OUTER_RADIUS * angle.sin()) as i32;
        MoveToEx(hdc, x1, y1, null_mut());
        LineTo(hdc, x2, y2);
    }

    // Popped / zoomed active sector wedge on hover!
    if hover >= 0 && (hover as usize) < count {
        let i = hover as usize;
        // GDI Pie draws counter-clockwise from (xStart, yStart) to (xEnd, yEnd)
        let a_start = (i as f64 / count as f64) * 2.0 * PI - PI / 2.0;
        let a_end = ((i + 1) as f64 / count as f64) * 2.0 * PI - PI / 2.0;
        let r_zoom = ZOOM_OUTER_RADIUS as i32;

        // Swap start/end because screen Y is downward and Pie sweeps CCW
        let x_start = cx + (ZOOM_OUTER_RADIUS * a_end.cos()) as i32;
        let y_start = cy + (ZOOM_OUTER_RADIUS * a_end.sin()) as i32;
        let x_end = cx + (ZOOM_OUTER_RADIUS * a_start.cos()) as i32;
        let y_end = cy + (ZOOM_OUTER_RADIUS * a_start.sin()) as i32;

        let active_brush = CreateSolidBrush(rgb(79, 70, 229)); // Vibrant indigo
        let active_pen = CreatePen(PS_SOLID, 3, rgb(165, 180, 252)); // Bright highlight edge
        SelectObject(hdc, active_brush as _);
        SelectObject(hdc, active_pen as _);
        Pie(
            hdc,
            cx - r_zoom,
            cy - r_zoom,
            cx + r_zoom,
            cy + r_zoom,
            x_start,
            y_start,
            x_end,
            y_end,
        );
        DeleteObject(active_brush as _);
        DeleteObject(active_pen as _);
    }

    // Center hub (layered inner bezel + dark core)
    let hub_brush = CreateSolidBrush(rgb(16, 17, 26));
    let hub_pen = CreatePen(
        PS_SOLID,
        2,
        if hover >= 0 {
            rgb(165, 180, 252)
        } else {
            rgb(99, 102, 241)
        },
    );
    SelectObject(hdc, hub_brush as _);
    SelectObject(hdc, hub_pen as _);
    Ellipse(hdc, cx - r_in, cy - r_in, cx + r_in, cy + r_in);

    // Fonts
    SetBkMode(hdc, TRANSPARENT as i32);
    let normal_font = CreateFontW(
        15,
        0,
        0,
        0,
        FW_BOLD as i32,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        wide("Segoe UI").as_ptr(),
    );
    let zoom_font = CreateFontW(
        21,
        0,
        0,
        0,
        FW_EXTRABOLD as i32,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        wide("Segoe UI").as_ptr(),
    );
    let old_font = SelectObject(hdc, normal_font as _);

    for (i, fmt) in formats.iter().enumerate() {
        let is_hovered = hover == i as isize;
        let mid_angle = ((i as f64 + 0.5) / count as f64) * 2.0 * PI - PI / 2.0;
        let mid_r = if is_hovered {
            (INNER_RADIUS + ZOOM_OUTER_RADIUS) / 2.0 + 4.0
        } else {
            (INNER_RADIUS + OUTER_RADIUS) / 2.0
        };
        let tx = cx + (mid_r * mid_angle.cos()) as i32;
        let ty = cy + (mid_r * mid_angle.sin()) as i32;
        let mut r = RECT {
            left: tx - 34,
            top: ty - 16,
            right: tx + 34,
            bottom: ty + 16,
        };

        if is_hovered {
            SelectObject(hdc, zoom_font as _);
            SetTextColor(hdc, rgb(255, 255, 255));
        } else {
            SelectObject(hdc, normal_font as _);
            SetTextColor(hdc, rgb(203, 213, 225));
        }

        let label = wide(fmt.label());
        DrawTextW(
            hdc,
            label.as_ptr(),
            -1,
            &mut r,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
    }

    // Center hub text (shows target format when hovered!)
    let hub_font = CreateFontW(
        14,
        0,
        0,
        0,
        FW_SEMIBOLD as i32,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        wide("Segoe UI").as_ptr(),
    );
    SelectObject(hdc, hub_font as _);
    SetTextColor(
        hdc,
        if hover >= 0 {
            rgb(255, 255, 255)
        } else {
            rgb(129, 140, 248)
        },
    );
    let mut cr = RECT {
        left: cx - r_in,
        top: cy - 12,
        right: cx + r_in,
        bottom: cy + 12,
    };
    let hub_text = if hover >= 0 && (hover as usize) < count {
        format!("-> {}", formats[hover as usize].label())
    } else {
        "VORTEX".to_string()
    };
    let hub_w = wide(&hub_text);
    DrawTextW(
        hdc,
        hub_w.as_ptr(),
        -1,
        &mut cr,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );

    // Blit offscreen buffer to screen
    BitBlt(screen_hdc, 0, 0, DONUT_SIZE, DONUT_SIZE, hdc, 0, 0, SRCCOPY);

    // Cleanup GDI objects
    SelectObject(hdc, old_font);
    SelectObject(hdc, old_brush);
    SelectObject(hdc, old_pen);
    SelectObject(hdc, old_bmp);
    DeleteObject(normal_font as _);
    DeleteObject(zoom_font as _);
    DeleteObject(hub_font as _);
    DeleteObject(rim_brush as _);
    DeleteObject(rim_pen as _);
    DeleteObject(bg_brush as _);
    DeleteObject(border_pen as _);
    DeleteObject(div_pen as _);
    DeleteObject(hub_brush as _);
    DeleteObject(hub_pen as _);
    DeleteObject(bmp as _);
    DeleteDC(hdc);

    EndPaint(hwnd, &ps);
}

fn spawn_conversion(files: Vec<PathBuf>, target: TargetFormat) {
    std::thread::spawn(move || {
        let mut ok_count = 0usize;
        let mut last_out = PathBuf::new();
        let mut last_err = String::new();
        for f in &files {
            match convert_file(f, target) {
                Ok(out) => {
                    ok_count += 1;
                    last_out = out;
                }
                Err(e) => last_err = e,
            }
        }
        unsafe {
            if ok_count == 1 {
                let msg = format!("Tersimpan di: {}", last_out.display());
                show_tray_balloon(MAIN_HWND, "Vortex — Selesai", &msg);
            } else if ok_count > 1 {
                let msg = format!("{ok_count} file berhasil dikonversi ke .{}", target.ext());
                show_tray_balloon(MAIN_HWND, "Vortex — Selesai", &msg);
            } else if !last_err.is_empty() {
                show_tray_balloon(MAIN_HWND, "Vortex — Gagal", &last_err);
            }
        }
    });
}

// === Minimal OLE IDropTarget COM implementation ===
// Allows inspecting dragged file extensions during DragEnter so the Donut Menu
// immediately hides the file's own format (e.g., no PDF->PDF or JSON->JSON).

const IID_IUNKNOWN: GUID = GUID {
    data1: 0x00000000,
    data2: 0x0000,
    data3: 0x0000,
    data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};

const IID_IDROPTARGET: GUID = GUID {
    data1: 0x00000122,
    data2: 0x0000,
    data3: 0x0000,
    data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};

#[repr(C)]
struct IDataObjectVtbl {
    query_interface: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    get_data: unsafe extern "system" fn(*mut c_void, *const FORMATETC, *mut STGMEDIUM) -> HRESULT,
}

unsafe fn extract_files_from_data_object(data_obj: *mut c_void) -> Vec<PathBuf> {
    let mut files = Vec::new();
    if data_obj.is_null() {
        return files;
    }
    let vtbl = *(data_obj as *const *const IDataObjectVtbl);
    if vtbl.is_null() {
        return files;
    }
    let fmt = FORMATETC {
        cfFormat: 15, // CF_HDROP
        ptd: null_mut(),
        dwAspect: DVASPECT_CONTENT,
        lindex: -1,
        tymed: TYMED_HGLOBAL as u32,
    };
    let mut medium: STGMEDIUM = std::mem::zeroed();
    let hr = ((*vtbl).get_data)(data_obj, &fmt, &mut medium);
    if hr == S_OK {
        let hdrop = medium.u.hGlobal as HDROP;
        if !hdrop.is_null() {
            let count = DragQueryFileW(hdrop, 0xFFFF_FFFF, null_mut(), 0);
            for i in 0..count {
                let len = DragQueryFileW(hdrop, i, null_mut(), 0) as usize;
                let mut buf = vec![0u16; len + 1];
                DragQueryFileW(hdrop, i, buf.as_mut_ptr(), (len + 1) as u32);
                let path_str = String::from_utf16_lossy(&buf[..len]);
                files.push(PathBuf::from(path_str));
            }
        }
        ReleaseStgMedium(&mut medium);
    }
    files
}

#[repr(C)]
struct IDropTargetVtbl {
    query_interface: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    drag_enter: unsafe extern "system" fn(*mut c_void, *mut c_void, u32, POINTL, *mut u32) -> HRESULT,
    drag_over: unsafe extern "system" fn(*mut c_void, u32, POINTL, *mut u32) -> HRESULT,
    drag_leave: unsafe extern "system" fn(*mut c_void) -> HRESULT,
    drop: unsafe extern "system" fn(*mut c_void, *mut c_void, u32, POINTL, *mut u32) -> HRESULT,
}

#[repr(C)]
struct VortexDropTarget {
    vtbl: *const IDropTargetVtbl,
    ref_count: AtomicU32,
    hwnd: HWND,
}

static DROP_TARGET_VTBL: IDropTargetVtbl = IDropTargetVtbl {
    query_interface: drop_target_qi,
    add_ref: drop_target_add_ref,
    release: drop_target_release,
    drag_enter: drop_target_drag_enter,
    drag_over: drop_target_drag_over,
    drag_leave: drop_target_drag_leave,
    drop: drop_target_drop,
};

unsafe fn create_drop_target(hwnd: HWND) -> *mut VortexDropTarget {
    Box::into_raw(Box::new(VortexDropTarget {
        vtbl: &DROP_TARGET_VTBL,
        ref_count: AtomicU32::new(1),
        hwnd,
    }))
}

fn guid_eq(a: &GUID, b: &GUID) -> bool {
    a.data1 == b.data1 && a.data2 == b.data2 && a.data3 == b.data3 && a.data4 == b.data4
}

unsafe extern "system" fn drop_target_qi(
    this: *mut c_void,
    riid: *const GUID,
    ppv: *mut *mut c_void,
) -> HRESULT {
    if ppv.is_null() || riid.is_null() {
        return E_NOINTERFACE;
    }
    let iid = &*riid;
    if guid_eq(iid, &IID_IUNKNOWN) || guid_eq(iid, &IID_IDROPTARGET) {
        *ppv = this;
        drop_target_add_ref(this);
        S_OK
    } else {
        *ppv = null_mut();
        E_NOINTERFACE
    }
}

unsafe extern "system" fn drop_target_add_ref(this: *mut c_void) -> u32 {
    let obj = &*(this as *const VortexDropTarget);
    obj.ref_count.fetch_add(1, Ordering::Relaxed) + 1
}

unsafe extern "system" fn drop_target_release(this: *mut c_void) -> u32 {
    let obj = &*(this as *const VortexDropTarget);
    let prev = obj.ref_count.fetch_sub(1, Ordering::AcqRel);
    if prev == 1 {
        let _ = Box::from_raw(this as *mut VortexDropTarget);
        0
    } else {
        prev - 1
    }
}

unsafe extern "system" fn drop_target_drag_enter(
    this: *mut c_void,
    data_obj: *mut c_void,
    _key_state: u32,
    pt: POINTL,
    effect: *mut u32,
) -> HRESULT {
    let obj = &*(this as *const VortexDropTarget);
    let files = extract_files_from_data_object(data_obj);
    if !files.is_empty() {
        set_active_formats(formats_for_files(&files));
        let rel_x = pt.x - DONUT_WIN_X;
        let rel_y = pt.y - DONUT_WIN_Y;
        let new_hover = sector_from_point(rel_x, rel_y)
            .map(|i| i as isize)
            .unwrap_or(-1);
        HOVER_SECTOR.store(new_hover, Ordering::Relaxed);
        InvalidateRect(obj.hwnd, null(), 0);
        if !effect.is_null() {
            *effect = DROPEFFECT_COPY;
        }
    } else if !effect.is_null() {
        *effect = DROPEFFECT_NONE;
    }
    S_OK
}

unsafe extern "system" fn drop_target_drag_over(
    this: *mut c_void,
    _key_state: u32,
    pt: POINTL,
    effect: *mut u32,
) -> HRESULT {
    let obj = &*(this as *const VortexDropTarget);
    let rel_x = pt.x - DONUT_WIN_X;
    let rel_y = pt.y - DONUT_WIN_Y;
    let new_hover = sector_from_point(rel_x, rel_y)
        .map(|i| i as isize)
        .unwrap_or(-1);
    if new_hover != HOVER_SECTOR.load(Ordering::Relaxed) {
        HOVER_SECTOR.store(new_hover, Ordering::Relaxed);
        InvalidateRect(obj.hwnd, null(), 0);
    }
    if !effect.is_null() {
        *effect = if new_hover >= 0 {
            DROPEFFECT_COPY
        } else {
            DROPEFFECT_NONE
        };
    }
    S_OK
}

unsafe extern "system" fn drop_target_drag_leave(this: *mut c_void) -> HRESULT {
    let obj = &*(this as *const VortexDropTarget);
    if HOVER_SECTOR.swap(-1, Ordering::Relaxed) != -1 {
        InvalidateRect(obj.hwnd, null(), 0);
    }
    S_OK
}

unsafe extern "system" fn drop_target_drop(
    this: *mut c_void,
    data_obj: *mut c_void,
    _key_state: u32,
    pt: POINTL,
    effect: *mut u32,
) -> HRESULT {
    let obj = &*(this as *const VortexDropTarget);
    let files = extract_files_from_data_object(data_obj);
    let rel_x = pt.x - DONUT_WIN_X;
    let rel_y = pt.y - DONUT_WIN_Y;
    let formats = active_formats();
    let idx_opt = sector_from_point(rel_x, rel_y);

    DONUT_VISIBLE.store(false, Ordering::Relaxed);
    HOVER_SECTOR.store(-1, Ordering::Relaxed);
    reset_active_formats();
    ShowWindow(obj.hwnd, SW_HIDE);

    if let Some(idx) = idx_opt {
        if let Some(&target) = formats.get(idx) {
            if !files.is_empty() {
                if !effect.is_null() {
                    *effect = DROPEFFECT_COPY;
                }
                spawn_conversion(files, target);
                return S_OK;
            }
        }
    }
    if !effect.is_null() {
        *effect = DROPEFFECT_NONE;
    }
    S_OK
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_TIMER => {
            if wparam == TIMER_POLL_DRAG {
                poll_drag(hwnd);
            }
            0
        }
        WM_PAINT => {
            paint_donut(hwnd);
            0
        }
        WM_TRAYICON => {
            if (lparam as u32) == WM_RBUTTONUP {
                let menu = CreatePopupMenu();
                let header = format!("Vortex v{APP_VERSION} — Drag file untuk convert");
                AppendMenuW(menu, MF_STRING, 0, wide(&header).as_ptr());
                AppendMenuW(menu, MF_SEPARATOR, 0, null());
                if let Some(upd) = get_available_update() {
                    let label = format!("Update ke v{}...", upd.version);
                    AppendMenuW(menu, MF_STRING, ID_TRAY_UPDATE, wide(&label).as_ptr());
                } else {
                    AppendMenuW(
                        menu,
                        MF_STRING,
                        ID_TRAY_CHECK_UPDATE,
                        wide("Cek Update...").as_ptr(),
                    );
                }
                AppendMenuW(menu, MF_SEPARATOR, 0, null());
                AppendMenuW(menu, MF_STRING, ID_TRAY_EXIT, wide("Keluar").as_ptr());
                let mut pt = POINT { x: 0, y: 0 };
                GetCursorPos(&mut pt);
                SetForegroundWindow(hwnd);
                TrackPopupMenu(
                    menu,
                    TPM_BOTTOMALIGN | TPM_LEFTALIGN,
                    pt.x,
                    pt.y,
                    0,
                    hwnd,
                    null(),
                );
                DestroyMenu(menu);
            }
            0
        }
        WM_COMMAND => {
            match wparam & 0xFFFF {
                ID_TRAY_EXIT => {
                    DestroyWindow(hwnd);
                }
                ID_TRAY_CHECK_UPDATE => {
                    spawn_update_check(true);
                }
                ID_TRAY_UPDATE => {
                    if let Some(info) = get_available_update() {
                        show_tray_balloon(
                            hwnd,
                            "Vortex — Mengunduh Update",
                            &format!("Mengunduh Vortex v{} dari GitHub...", info.version),
                        );
                        std::thread::spawn(move || match download_and_apply_update(&info) {
                            Ok(()) => {}
                            Err(e) => unsafe {
                                show_tray_balloon(MAIN_HWND, "Vortex — Update Gagal", &e);
                            },
                        });
                    }
                }
                _ => {}
            }
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
