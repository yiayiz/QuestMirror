#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod adb;
mod app;
mod color;
mod config;
mod discovery;
mod effect;
mod gfx;
mod glass;
mod motion;
mod msg;
mod painter;
mod rect;
mod scrcpy;
mod selftest;
mod widgets;
mod window;

use windows::core::*;
use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a.eq_ignore_ascii_case("--version")) {
        println!("QuestMirror {VERSION}");
        return;
    }
    if args.iter().any(|a| a.eq_ignore_ascii_case("--selftest")) {
        std::process::exit(selftest::run());
    }
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    let _mutex = unsafe { CreateMutexW(None, true, w!("QuestMirrorRust_SingleInstance")) };
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        return;
    }
    let demo_video = args.iter().any(|a| a == "--demo-video");
    if let Err(e) = app::run(demo_video) {
        eprintln!("start failed: {e}");
        config::log_line(&format!("启动失败：{}", e));
        std::process::exit(1);
    }
}
