use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Left,
    Right,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Ev {
    Move(i32, i32),
    Leave,
    Press(Button, i32, i32),
    Release(Button, i32, i32),
    Wheel(i32),
    Key(u16),
    Char(char),
    Tick,
    Resize(i32, i32),
    MoveWindow,
    Dpi(f32),
    Theme,
    Close,
    Activate(bool),
    Wake,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CursorKind {
    Arrow,
    Hand,
    IBeam,
}

pub const WAKE: u32 = WM_APP + 1;
const CLASS: PCWSTR = w!("QuestMirrorRust");

thread_local! {
    static QUEUE: RefCell<VecDeque<Ev>> = const { RefCell::new(VecDeque::new()) };
    static CALLED: Cell<bool> = const { Cell::new(false) };
    static WATCHED: Cell<bool> = const { Cell::new(false) };
    static HIGH: Cell<u16> = const { Cell::new(0) };
    static HIT: Cell<Option<fn(f32, f32) -> isize>> = const { Cell::new(None) };
    static VIDEO: Cell<(isize, i32, i32, i32, i32)> = const { Cell::new((0, 0, 0, 0, 0)) };
    static FULLSCREEN: Cell<bool> = const { Cell::new(false) };
    static MIN_SIZE: Cell<(i32, i32)> = const { Cell::new((0, 0)) };
    static SCALE: Cell<f32> = const { Cell::new(1.0) };
    static CURSOR: Cell<CursorKind> = const { Cell::new(CursorKind::Arrow) };
    static MAIN: Cell<isize> = const { Cell::new(0) };
}

fn push(e: Ev) {
    QUEUE.with_borrow_mut(|q| {
        if let (Ev::Move(ax, ay), Some(Ev::Move(bx, by))) = (&e, q.back()) {
            if ax == bx && ay == by {
                q.pop_back();
            }
        }
        q.push_back(e);
    });
    if !CALLED.replace(true) {
        let h = MAIN.get();
        if h != 0 {
            unsafe {
                let _ = PostMessageW(Some(HWND(h as *mut core::ffi::c_void)), WM_NULL, WPARAM(0), LPARAM(0));
            }
        }
    }
}

pub fn take_events() -> Vec<Ev> {
    let out: Vec<Ev> = QUEUE.with_borrow_mut(|q| q.drain(..).collect());
    if out.is_empty() {
        CALLED.set(false);
    }
    out
}

pub fn wake(hwnd: isize) {
    unsafe {
        let _ = PostMessageW(Some(HWND(hwnd as *mut core::ffi::c_void)), WAKE, WPARAM(0), LPARAM(0));
    }
}

pub fn set_hit(f: fn(f32, f32) -> isize) {
    HIT.set(Some(f));
}

pub fn set_video(hwnd: isize, x: i32, y: i32, w: i32, h: i32) {
    VIDEO.set((hwnd, x, y, w, h));
}

pub fn set_fullscreen(on: bool) {
    FULLSCREEN.set(on);
}

pub fn set_min_size(w: i32, h: i32) {
    MIN_SIZE.set((w, h));
}

pub fn set_scale(s: f32) {
    SCALE.set(s);
}

pub fn set_cursor(kind: CursorKind) {
    CURSOR.set(kind);
}

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        let (x, y) = ((l.0 & 0xffff) as i16 as i32, (l.0 >> 16 & 0xffff) as i16 as i32);
        let client = |x: i32, y: i32| {
            let mut p = POINT { x, y };
            let _ = ScreenToClient(h, &mut p);
            (p.x, p.y)
        };
        match m {
            WM_MOUSEMOVE => {
                if !WATCHED.replace(true) {
                    let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
                    let _ = TrackMouseEvent(&mut t);
                }
                push(Ev::Move(x, y));
            }
            0x02A3 => {
                WATCHED.set(false);
                push(Ev::Leave);
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                let _ = SetCapture(h);
                push(Ev::Press(Button::Left, x, y));
            }
            WM_RBUTTONDOWN => {
                push(Ev::Press(Button::Right, x, y));
            }
            WM_LBUTTONUP => {
                push(Ev::Release(Button::Left, x, y));
                let _ = ReleaseCapture();
            }
            WM_RBUTTONUP => {
                push(Ev::Release(Button::Right, x, y));
            }
            WM_CAPTURECHANGED => {
                push(Ev::Release(Button::Left, -1, -1));
            }
            WM_MOUSEWHEEL => {
                push(Ev::Wheel((w.0 >> 16) as i16 as i32));
            }
            WM_SETCURSOR => {
                let id = match CURSOR.get() {
                    CursorKind::Arrow => IDC_ARROW,
                    CursorKind::Hand => IDC_HAND,
                    CursorKind::IBeam => IDC_IBEAM,
                };
                if let Ok(c) = LoadCursorW(None, id) {
                    SetCursor(Some(c));
                }
                return LRESULT(1);
            }
            WM_KEYDOWN | WM_SYSKEYDOWN => {
                if w.0 as u16 != VK_PROCESSKEY.0 {
                    push(Ev::Key(w.0 as u16));
                }
                if m == WM_KEYDOWN {
                    return LRESULT(0);
                }
            }
            WM_CHAR => {
                let u = w.0 as u16;
                if (0xD800..0xDC00).contains(&u) {
                    HIGH.set(u);
                } else {
                    let pair = [HIGH.take(), u];
                    let s = if (0xDC00..0xE000).contains(&u) { &pair[..] } else { &pair[1..] };
                    if let Some(Ok(c)) = char::decode_utf16(s.iter().copied()).next() {
                        push(Ev::Char(c));
                    }
                }
            }
            WM_ACTIVATE => {
                push(Ev::Activate(w.0 & 0xffff != WA_INACTIVE as usize));
                return DefWindowProcW(h, m, w, l);
            }
            WM_SETTINGCHANGE => {
                if l.0 != 0 {
                    let p = l.0 as *const u16;
                    let mut len = 0usize;
                    while *p.add(len) != 0 && len < 64 {
                        len += 1;
                    }
                    let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, len));
                    if s.eq_ignore_ascii_case("ImmersiveColorSet") {
                        push(Ev::Theme);
                    }
                }
            }
            WM_DPICHANGED => {
                let dpi = (w.0 & 0xffff) as u32;
                let scale = dpi as f32 / 96.0;
                SCALE.set(scale);
                let r = &*(l.0 as *const RECT);
                let _ = SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
                push(Ev::Dpi(scale));
            }
            WM_SIZE => {
                push(Ev::Resize((l.0 & 0xffff) as i16 as i32, (l.0 >> 16 & 0xffff) as i16 as i32));
            }
            WM_MOVE => {
                push(Ev::MoveWindow);
            }
            WM_WINDOWPOSCHANGING => {
                let wp = &mut *(l.0 as *mut WINDOWPOS);
                let (vh, vx, vy, vw, vhgt) = VIDEO.get();
                if vh != 0 && (wp.flags.0 & SWP_NOMOVE.0) == 0 {
                    let mut cur = RECT::default();
                    let _ = GetWindowRect(h, &mut cur);
                    let dx = wp.x - cur.left;
                    let dy = wp.y - cur.top;
                    if dx != 0 || dy != 0 {
                        let _ = SetWindowPos(HWND(vh as *mut core::ffi::c_void), None, vx + dx, vy + dy, vw, vhgt, SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOREDRAW);
                    }
                }
            }
            WM_TIMER => {
                push(Ev::Tick);
            }
            WM_DESTROY => {
                let _ = KillTimer(Some(h), 1);
                PostQuitMessage(0);
                return LRESULT(0);
            }
            WM_CLOSE => {
                push(Ev::Close);
                return LRESULT(0);
            }
            WM_ERASEBKGND => return LRESULT(1),
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let _ = BeginPaint(h, &mut ps);
                let _ = EndPaint(h, &ps);
                return LRESULT(0);
            }
            WM_NCCALCSIZE => {
                if w.0 != 0 {
                    return LRESULT(0);
                }
                return DefWindowProcW(h, m, w, l);
            }
            WM_GETMINMAXINFO => {
                let mmi = &mut *(l.0 as *mut MINMAXINFO);
                let (mw, mh) = MIN_SIZE.get();
                if mw > 0 && mh > 0 {
                    mmi.ptMinTrackSize.x = mw;
                    mmi.ptMinTrackSize.y = mh;
                }
                let mon = MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST);
                let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
                if GetMonitorInfoW(mon, &mut info).as_bool() {
                    mmi.ptMaxPosition.x = info.rcWork.left - info.rcMonitor.left;
                    mmi.ptMaxPosition.y = info.rcWork.top - info.rcMonitor.top;
                    mmi.ptMaxSize.x = info.rcWork.right - info.rcWork.left;
                    mmi.ptMaxSize.y = info.rcWork.bottom - info.rcWork.top;
                }
                return LRESULT(0);
            }
            WM_NCHITTEST => {
                if FULLSCREEN.get() {
                    return LRESULT(HTCLIENT as isize);
                }
                let (cx, cy) = client(x, y);
                let mut rc = RECT::default();
                let _ = GetClientRect(h, &mut rc);
                let maximized = IsZoomed(h).as_bool();
                let s = SCALE.get();
                let border = (7.0 * s).round() as i32;
                if !maximized {
                    let left = cx < border;
                    let right = cx >= rc.right - border;
                    let top = cy < border;
                    let bottom = cy >= rc.bottom - border;
                    if top && left {
                        return LRESULT(HTTOPLEFT as isize);
                    }
                    if top && right {
                        return LRESULT(HTTOPRIGHT as isize);
                    }
                    if bottom && left {
                        return LRESULT(HTBOTTOMLEFT as isize);
                    }
                    if bottom && right {
                        return LRESULT(HTBOTTOMRIGHT as isize);
                    }
                    if left {
                        return LRESULT(HTLEFT as isize);
                    }
                    if right {
                        return LRESULT(HTRIGHT as isize);
                    }
                    if top {
                        return LRESULT(HTTOP as isize);
                    }
                    if bottom {
                        return LRESULT(HTBOTTOM as isize);
                    }
                }
                if let Some(f) = HIT.get() {
                    return LRESULT(f(cx as f32 / s, cy as f32 / s));
                }
                return LRESULT(HTCLIENT as isize);
            }
            WAKE => {
                push(Ev::Wake);
            }
            _ => return DefWindowProcW(h, m, w, l),
        }
        LRESULT(0)
    }
}

pub fn create(title: &str, w: i32, h: i32, dark: bool) -> Result<HWND> {
    unsafe {
        let hi = GetModuleHandleW(None)?;
        let wc = WNDCLASSW { style: CS_DBLCLKS, lpfnWndProc: Some(proc), hInstance: hi.into(), lpszClassName: CLASS, hCursor: LoadCursorW(None, IDC_ARROW)?, ..Default::default() };
        let _ = RegisterClassW(&wc);
        let dpi_scale = GetDpiForSystem() as f32 / 96.0;
        let w = (w as f32 * dpi_scale).round() as i32;
        let h = (h as f32 * dpi_scale).round() as i32;
        let mon = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(mon, &mut info);
        let (wa_w, wa_h) = (info.rcWork.right - info.rcWork.left, info.rcWork.bottom - info.rcWork.top);
        let x = info.rcWork.left + ((wa_w - w) / 2).max(0);
        let y = info.rcWork.top + ((wa_h - h) / 2).max(0);
        let style = WS_POPUP | WS_THICKFRAME | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_SYSMENU | WS_CLIPCHILDREN;
        let hwnd = CreateWindowExW(
            WS_EX_NOREDIRECTIONBITMAP | WS_EX_APPWINDOW,
            CLASS,
            &HSTRING::from(title),
            style,
            x,
            y,
            w,
            h,
            None,
            None,
            Some(hi.into()),
            None,
        )?;
        MAIN.set(hwnd.0 as isize);
        let on = BOOL(1);
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_USE_HOSTBACKDROPBRUSH, &on as *const _ as _, 4);
        let corner = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &corner as *const _ as _, 4);
        let border = 0xFFFFFFFEu32;
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_BORDER_COLOR, &border as *const _ as _, 4);
        set_dark(hwnd, dark);
        let _ = SetTimer(Some(hwnd), 1, 16, None);
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = UpdateWindow(hwnd);
        Ok(hwnd)
    }
}

pub fn set_dark(hwnd: HWND, dark: bool) {
    let v = BOOL(dark as i32);
    unsafe {
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &v as *const _ as _, 4);
    }
}

pub fn dpi_scale(hwnd: HWND) -> f32 {
    unsafe { GetDpiForWindow(hwnd) as f32 / 96.0 }
}

pub fn run_loop(mut pump: impl FnMut()) {
    let mut msg = MSG::default();
    loop {
        let r = unsafe { GetMessageW(&mut msg, None, 0, 0) };
        if r.0 <= 0 {
            break;
        }
        unsafe {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        pump();
    }
}

pub fn minimize(hwnd: HWND) {
    unsafe {
        let _ = ShowWindow(hwnd, SW_MINIMIZE);
    }
}

pub fn toggle_maximize(hwnd: HWND) {
    unsafe {
        if IsZoomed(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        } else {
            let _ = ShowWindow(hwnd, SW_MAXIMIZE);
        }
    }
}

pub fn is_maximized(hwnd: HWND) -> bool {
    unsafe { IsZoomed(hwnd).as_bool() }
}

pub fn client_size(hwnd: HWND) -> (i32, i32) {
    let mut rc = RECT::default();
    unsafe {
        let _ = GetClientRect(hwnd, &mut rc);
    }
    (rc.right - rc.left, rc.bottom - rc.top)
}

pub fn window_rect(hwnd: HWND) -> RECT {
    let mut rc = RECT::default();
    unsafe {
        let _ = GetWindowRect(hwnd, &mut rc);
    }
    rc
}

pub fn set_window_rect(hwnd: HWND, x: i32, y: i32, w: i32, h: i32) {
    unsafe {
        let _ = SetWindowPos(hwnd, Some(HWND_NOTOPMOST), x, y, w, h, SWP_NOACTIVATE | SWP_FRAMECHANGED);
    }
}

pub fn monitor_rect(hwnd: HWND) -> RECT {
    unsafe {
        let mon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(mon, &mut info);
        info.rcMonitor
    }
}

