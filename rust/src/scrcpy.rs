use crate::adb;
use crate::config::AppConfig;
use crate::msg::Msg;
use crate::window;
use std::io::{BufRead, BufReader};
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::System::Threading::CREATE_NO_WINDOW;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const WINDOW_TITLE: &str = "QuestMirrorVideo";
const STOP_TIMEOUT: Duration = Duration::from_secs(3);

pub fn video_window_title(session: u64) -> String {
    format!("{WINDOW_TITLE}-{}-{session}", std::process::id())
}

pub fn owns_process_window(window_pid: u32, process_pid: u32) -> bool {
    process_pid != 0 && window_pid == process_pid
}

fn find_owned_window(title: &str, pid: u32) -> Option<HWND> {
    if pid == 0 {
        return None;
    }
    let hwnd = unsafe { FindWindowW(None, &HSTRING::from(title)) }.ok()?;
    if hwnd.0.is_null() {
        return None;
    }
    let mut owner_pid = 0;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut owner_pid)) };
    owns_process_window(owner_pid, pid).then_some(hwnd)
}

pub fn profile_kind(model: &str) -> &'static str {
    let m = model.to_ascii_lowercase();
    if m.contains("3s") {
        "quest3s"
    } else if m.contains("quest 3") {
        "quest3"
    } else {
        "generic"
    }
}

pub fn profile(kind: &str, view_mode: &str) -> Option<(&'static str, i32)> {
    match (kind, view_mode) {
        ("quest3", "eye169") => Some(("1792:1008:2200:600", -22)),
        ("quest3", "eye11") => Some(("1488:1488:2352:360", -22)),
        ("quest3s", "eye169") => Some(("1680:946:62:456", 0)),
        ("quest3s", "eye11") => Some(("1446:1446:180:206", 0)),
        _ => None,
    }
}

pub fn build_args(serial: &str, model: &str, cfg: &AppConfig, window_title: &str) -> Vec<String> {
    let bitrate = match cfg.quality.as_str() {
        "smooth" => 8,
        "high" => 30,
        _ => 16,
    };
    let mut args: Vec<String> = vec![
        "-s".into(),
        serial.into(),
        format!("--window-title={}", window_title),
        "--window-x=0".into(),
        "--window-y=0".into(),
        "--no-audio".into(),
        "--no-control".into(),
        "--video-codec=h264".into(),
        format!("--max-fps={}", cfg.fps),
        format!("--video-bit-rate={}M", bitrate),
    ];
    if cfg.view_mode == "both" {
        args.push("--max-size=1920".into());
    } else if let Some((crop, angle)) = profile(profile_kind(model), &cfg.view_mode) {
        args.push(format!("--crop={}", crop));
        if angle != 0 {
            args.push(format!("--angle={}", angle));
        }
    } else {
        args.push("--max-size=1920".into());
    }
    args
}

pub struct ScrcpyLauncher {
    pid: u32,
    demo_mode: bool,
    pub video_hwnd: isize,
    tx: Sender<Msg>,
    wake: isize,
    stop: Arc<AtomicBool>,
    gen: u64,
    exited: Option<Receiver<()>>,
}

impl ScrcpyLauncher {
    pub fn new(tx: Sender<Msg>, wake: isize) -> Self {
        Self { pid: 0, demo_mode: false, video_hwnd: 0, tx, wake, stop: Arc::new(AtomicBool::new(true)), gen: 0, exited: None }
    }
    pub fn generation(&self) -> u64 {
        self.gen
    }
    pub fn embedded(&self) -> bool {
        self.video_hwnd != 0
    }
    pub fn start(&mut self, serial: &str, model: &str, cfg: &AppConfig) -> std::result::Result<(), String> {
        if !self.stop() {
            let _ = self.tx.send(Msg::ScrcpyLog(self.gen, "上一次的 scrcpy 进程未在 3 秒内退出，请稍后重试。".into()));
            return Err("等待旧投屏进程退出超时".into());
        }
        let title = video_window_title(self.gen);
        let args = build_args(serial, model, cfg, &title);
        let mut cmd = Command::new(adb::scrcpy_exe());
        cmd.args(&args).current_dir(adb::scrcpy_dir()).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).creation_flags(CREATE_NO_WINDOW.0);
        let mut child = cmd.spawn().map_err(|e| e.to_string())?;
        self.demo_mode = false;
        self.pid = child.id();
        let gen = self.gen;
        let pid = self.pid;
        let stop = Arc::new(AtomicBool::new(false));
        self.stop = stop.clone();
        let tx = self.tx.clone();
        let wake = self.wake;
        if let Some(out) = child.stdout.take() {
            let tx = tx.clone();
            std::thread::spawn(move || {
                for line in BufReader::new(out).lines().map_while(|r| r.ok()) {
                    let _ = tx.send(Msg::ScrcpyLog(gen, line));
                    window::wake(wake);
                }
            });
        }
        if let Some(err) = child.stderr.take() {
            let tx = tx.clone();
            std::thread::spawn(move || {
                for line in BufReader::new(err).lines().map_while(|r| r.ok()) {
                    let _ = tx.send(Msg::ScrcpyLog(gen, line));
                    window::wake(wake);
                }
            });
        }
        let stop_exit = stop.clone();
        let tx_exit = tx.clone();
        let (exited_tx, exited_rx) = std::sync::mpsc::channel();
        self.exited = Some(exited_rx);
        std::thread::spawn(move || {
            let status = child.wait();
            if !stop_exit.load(Ordering::Relaxed) {
                let code = status.ok().and_then(|s| s.code()).unwrap_or(-1);
                let _ = tx_exit.send(Msg::ScrcpyLog(gen, format!("scrcpy 已退出，退出码={}", code)));
                let _ = tx_exit.send(Msg::ScrcpyExited(gen));
                window::wake(wake);
            }
            let _ = exited_tx.send(());
        });
        let stop_embed = stop.clone();
        let tx_embed = tx.clone();
        std::thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(12);
            while Instant::now() < deadline && !stop_embed.load(Ordering::Relaxed) {
                if let Some(h) = find_owned_window(&title, pid) {
                    let _ = tx_embed.send(Msg::EmbedFound(gen, h.0 as isize));
                    window::wake(wake);
                    return;
                }
                std::thread::sleep(Duration::from_millis(120));
            }
            if !stop_embed.load(Ordering::Relaxed) {
                let _ = tx_embed.send(Msg::EmbedTimeout(gen));
                window::wake(wake);
            }
        });
        Ok(())
    }

    pub fn watch_window(&mut self) {
        self.demo_mode = true;
        self.stop.store(false, Ordering::Relaxed);
        let gen = self.gen;
        let tx = self.tx.clone();
        let wake = self.wake;
        let stop = self.stop.clone();
        std::thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(12);
            while Instant::now() < deadline && !stop.load(Ordering::Relaxed) {
                if let Some(h) = find_owned_window(WINDOW_TITLE, std::process::id()) {
                    let _ = tx.send(Msg::EmbedFound(gen, h.0 as isize));
                    window::wake(wake);
                    return;
                }
                std::thread::sleep(Duration::from_millis(120));
            }
            if !stop.load(Ordering::Relaxed) {
                let _ = tx.send(Msg::EmbedTimeout(gen));
                window::wake(wake);
            }
        });
    }

    pub fn attach(&mut self, hwnd: isize, main_hwnd: isize, rect: (i32, i32, i32, i32)) -> bool {
        let expected_pid = if self.demo_mode { std::process::id() } else { self.pid };
        if expected_pid == 0 {
            return false;
        }
        unsafe {
            let h = HWND(hwnd as *mut core::ffi::c_void);
            let mut window_pid = 0;
            GetWindowThreadProcessId(h, Some(&mut window_pid));
            if !owns_process_window(window_pid, expected_pid) || !IsWindow(Some(h)).as_bool() || IsHungAppWindow(h).as_bool() {
                return false;
            }
            let style = GetWindowLongPtrW(h, GWL_STYLE) as u32;
            let style = (style & !(WS_POPUP.0 | WS_CAPTION.0 | WS_THICKFRAME.0 | WS_MINIMIZEBOX.0 | WS_MAXIMIZEBOX.0 | WS_SYSMENU.0)) | WS_POPUP.0 | WS_VISIBLE.0;
            SetWindowLongPtrW(h, GWL_STYLE, style as isize);
            let ex = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
            let ex = (ex & !WS_EX_APPWINDOW.0) | WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0 | WS_EX_TRANSPARENT.0;
            SetWindowLongPtrW(h, GWL_EXSTYLE, ex as isize);
            SetWindowLongPtrW(h, GWLP_HWNDPARENT, main_hwnd);
            let corner = DWMWCP_ROUND;
            let _ = DwmSetWindowAttribute(h, DWMWA_WINDOW_CORNER_PREFERENCE, &corner as *const _ as _, 4);
            let border = 0xFFFFFFFEu32;
            let _ = DwmSetWindowAttribute(h, DWMWA_BORDER_COLOR, &border as *const _ as _, 4);
            let dark = BOOL(1);
            let _ = DwmSetWindowAttribute(h, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const _ as _, 4);
            let (x, y, w, hgt) = rect;
            let _ = SetWindowPos(h, Some(HWND_TOP), x, y, w.max(1), hgt.max(1), SWP_NOACTIVATE | SWP_FRAMECHANGED | SWP_SHOWWINDOW);
            let _ = ShowWindow(h, SW_SHOW);
            self.video_hwnd = hwnd;
            window::set_video(hwnd, x, y, w, hgt);
            true
        }
    }

    pub fn position(&mut self, rect: (i32, i32, i32, i32)) {
        let (x, y, w, h) = rect;
        window::set_video(self.video_hwnd, x, y, w, h);
        if self.video_hwnd != 0 {
            unsafe {
                let hw = HWND(self.video_hwnd as *mut core::ffi::c_void);
                if IsWindow(Some(hw)).as_bool() && !IsHungAppWindow(hw).as_bool() {
                    let _ = SetWindowPos(hw, Some(HWND_TOP), x, y, w.max(1), h.max(1), SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
                }
            }
        }
    }

    pub fn set_visible(&mut self, visible: bool) {
        if self.video_hwnd == 0 {
            return;
        }
        unsafe {
            let hw = HWND(self.video_hwnd as *mut core::ffi::c_void);
            if IsWindow(Some(hw)).as_bool() {
                let _ = ShowWindow(hw, if visible { SW_SHOWNOACTIVATE } else { SW_HIDE });
            }
        }
    }

    pub fn stop(&mut self) -> bool {
        self.gen = self.gen.wrapping_add(1);
        self.stop.store(true, Ordering::Relaxed);
        self.video_hwnd = 0;
        window::set_video(0, 0, 0, 0, 0);
        let demo_mode = self.demo_mode;
        self.demo_mode = false;
        if demo_mode {
            self.exited.take();
            return true;
        }
        let pid = self.pid;
        self.pid = 0;
        let exited = self.exited.take();
        if pid == 0 {
            return exited.is_none_or(|rx| rx.recv_timeout(STOP_TIMEOUT).is_ok());
        }
        if let Some(rx) = &exited {
            if rx.recv_timeout(Duration::ZERO).is_ok() {
                return true;
            }
        }
        let _ = Command::new("taskkill").args(["/F", "/T", "/PID", &pid.to_string()]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).creation_flags(CREATE_NO_WINDOW.0).status();
        exited.is_none_or(|rx| rx.recv_timeout(STOP_TIMEOUT).is_ok())
    }
}

impl Drop for ScrcpyLauncher {
    fn drop(&mut self) {
        self.stop();
    }
}
