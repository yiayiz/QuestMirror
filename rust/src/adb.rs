use crate::config::exe_dir;
use std::io::Read;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};
use windows::Win32::System::Threading::CREATE_NO_WINDOW;

#[derive(Clone, Debug, PartialEq)]
pub struct AdbDevice {
    pub serial: String,
    pub state: String,
    pub model: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MdnsService {
    pub name: String,
    pub kind: String,
    pub host: String,
    pub port: u16,
}

pub fn scrcpy_dir() -> PathBuf {
    exe_dir().join("runtime").join("scrcpy")
}

pub fn adb_exe() -> PathBuf {
    scrcpy_dir().join("adb.exe")
}

pub fn scrcpy_exe() -> PathBuf {
    scrcpy_dir().join("scrcpy.exe")
}

pub fn run(args: &[&str], timeout_ms: u64) -> (i32, String) {
    let mut cmd = Command::new(adb_exe());
    cmd.args(args).current_dir(scrcpy_dir()).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).creation_flags(CREATE_NO_WINDOW.0);
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => return (-1, e.to_string()),
    };
    let (tx, rx) = mpsc::channel::<String>();
    let out = child.stdout.take();
    let err = child.stderr.take();
    let tx2 = tx.clone();
    let t_out = std::thread::spawn(move || {
        let mut s = String::new();
        if let Some(mut o) = out {
            let mut buf = Vec::new();
            let _ = o.read_to_end(&mut buf);
            s = String::from_utf8_lossy(&buf).into_owned();
        }
        let _ = tx.send(s);
    });
    let t_err = std::thread::spawn(move || {
        let mut s = String::new();
        if let Some(mut e) = err {
            let mut buf = Vec::new();
            let _ = e.read_to_end(&mut buf);
            s = String::from_utf8_lossy(&buf).into_owned();
        }
        let _ = tx2.send(s);
    });
    let deadline = Instant::now() + Duration::from_millis(timeout_ms);
    let mut code = -1;
    let mut timed_out = false;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                code = status.code().unwrap_or(-1);
                break;
            }
            Ok(None) => {
                if Instant::now() >= deadline {
                    timed_out = true;
                    let _ = child.kill();
                    let _ = child.wait();
                    break;
                }
                std::thread::sleep(Duration::from_millis(15));
            }
            Err(_) => break,
        }
    }
    let _ = t_out.join();
    let _ = t_err.join();
    let mut output = String::new();
    for _ in 0..2 {
        if let Ok(s) = rx.try_recv() {
            output.push_str(&s);
        }
    }
    if timed_out {
        output.push_str("\n[timeout]");
        code = -1;
    }
    (code, output)
}

pub fn parse_devices(output: &str) -> Vec<AdbDevice> {
    let mut list = Vec::new();
    for raw in output.split('\n') {
        let line = raw.trim();
        if line.is_empty() || line.starts_with("List of devices") || line.starts_with('*') {
            continue;
        }
        let parts: Vec<&str> = line.split([' ', '\t']).filter(|s| !s.is_empty()).collect();
        if parts.len() < 2 {
            continue;
        }
        let mut model = String::new();
        for part in parts.iter().skip(2) {
            if let Some(m) = part.strip_prefix("model:") {
                model = m.replace('_', " ");
            }
        }
        list.push(AdbDevice { serial: parts[0].to_string(), state: parts[1].to_string(), model });
    }
    list
}

pub fn parse_mdns(output: &str) -> Vec<MdnsService> {
    let mut list = Vec::new();
    for raw in output.split('\n') {
        let line = raw.trim();
        if line.is_empty() || line.starts_with("List of discovered") {
            continue;
        }
        let parts: Vec<&str> = line.split([' ', '\t']).filter(|s| !s.is_empty()).collect();
        if parts.len() < 3 {
            continue;
        }
        let kind = parts[1];
        if !kind.starts_with("_adb") {
            continue;
        }
        let host_port = parts[2];
        let Some(idx) = host_port.rfind(':') else { continue };
        if idx == 0 {
            continue;
        }
        let Ok(port) = host_port[idx + 1..].parse::<u16>() else { continue };
        list.push(MdnsService { name: parts[0].to_string(), kind: kind.to_string(), host: host_port[..idx].to_string(), port });
    }
    list
}

fn is_ipv4(s: &str) -> bool {
    let parts: Vec<&str> = s.split('.').collect();
    parts.len() == 4 && parts.iter().all(|p| !p.is_empty() && p.len() <= 3 && p.chars().all(|c| c.is_ascii_digit()) && p.parse::<u16>().map(|n| n <= 255).unwrap_or(false))
}

pub fn parse_ip_route(output: &str) -> String {
    let mut fallback: Option<String> = None;
    for raw in output.split('\n') {
        let line = raw.trim();
        let toks: Vec<&str> = line.split_whitespace().collect();
        let mut found: Option<String> = None;
        for i in 0..toks.len() {
            if toks[i] == "src" && i + 1 < toks.len() && is_ipv4(toks[i + 1]) {
                found = Some(toks[i + 1].to_string());
                break;
            }
        }
        let Some(ip) = found else { continue };
        if ip.starts_with("127.") {
            continue;
        }
        let lower = line.to_ascii_lowercase();
        if lower.contains("wlan") || lower.contains("wifi") {
            return ip;
        }
        if fallback.is_none() {
            fallback = Some(ip);
        }
    }
    fallback.unwrap_or_default()
}

pub fn parse_wm_size(output: &str) -> (i32, i32) {
    let bytes = output.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let start = i;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
            let w: i32 = output[start..i].parse().unwrap_or(0);
            let mut j = i;
            while j < bytes.len() && (bytes[j] == b' ' || bytes[j] == b'\t') {
                j += 1;
            }
            if j < bytes.len() && (bytes[j] == b'x' || bytes[j] == b'X') {
                j += 1;
                while j < bytes.len() && (bytes[j] == b' ' || bytes[j] == b'\t') {
                    j += 1;
                }
                let hs = j;
                while j < bytes.len() && bytes[j].is_ascii_digit() {
                    j += 1;
                }
                if j > hs {
                    let h: i32 = output[hs..j].parse().unwrap_or(0);
                    return (w, h);
                }
            }
        } else {
            i += 1;
        }
    }
    (0, 0)
}

pub fn devices() -> Vec<AdbDevice> {
    let (_, out) = run(&["devices", "-l"], 8000);
    parse_devices(&out)
}

pub fn mdns() -> Vec<MdnsService> {
    let (_, out) = run(&["mdns", "services"], 6000);
    parse_mdns(&out)
}

pub fn shell(serial: &str, command: &str) -> String {
    let (_, out) = run(&["-s", serial, "shell", command], 8000);
    out.trim().to_string()
}

pub fn model(serial: &str) -> String {
    shell(serial, "getprop ro.product.model").replace('\r', "").trim().to_string()
}

pub fn parse_ip_addr(output: &str) -> String {
    for token in output.split_whitespace() {
        let ip = token.split('/').next().unwrap_or(token);
        if is_ipv4(ip) {
            return ip.to_string();
        }
    }
    String::new()
}

pub fn wifi_ip(serial: &str) -> String {
    let route = shell(serial, "ip route");
    let ip = parse_ip_route(&route);
    if !ip.is_empty() {
        return ip;
    }
    let addr = shell(serial, "ip -f inet addr show wlan0");
    parse_ip_addr(&addr)
}

pub fn connect(host_port: &str) -> bool {
    let (_, out) = run(&["connect", host_port], 8000);
    out.to_ascii_lowercase().contains("connected to")
}

pub fn disconnect(host_port: &str) {
    let _ = run(&["disconnect", host_port], 5000);
}

pub fn pair(host_port: &str, code: &str) -> bool {
    let (_, out) = run(&["pair", host_port, code], 15000);
    out.to_ascii_lowercase().contains("successfully paired")
}

pub fn tcpip(serial: &str, port: u16) {
    let p = port.to_string();
    let _ = run(&["-s", serial, "tcpip", &p], 10000);
}

pub fn is_quest_model(model: &str) -> bool {
    let m = model.to_ascii_lowercase();
    m.contains("quest") || m.contains("oculus")
}

pub fn verify_quest(serial: &str) -> Option<String> {
    let devices = devices();
    let device = devices.into_iter().find(|d| d.serial == serial)?;
    if device.state != "device" {
        return None;
    }
    let model = model(serial);
    if is_quest_model(&model) {
        Some(model)
    } else {
        None
    }
}
