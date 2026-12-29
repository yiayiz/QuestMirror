use crate::adb;
use crate::config::AppConfig;
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use windows::Win32::NetworkManagement::IpHelper::*;
use windows::Win32::Networking::WinSock::AF_INET;

#[derive(Clone, Debug, PartialEq)]
pub struct DiscoveryResult {
    pub serial: String,
    pub model: String,
    pub ip: String,
    pub via_usb: bool,
}

fn cancelled(cancel: &AtomicBool) -> bool {
    cancel.load(Ordering::Relaxed)
}

pub fn find(cfg: &AppConfig, progress: &dyn Fn(&str), cancel: &AtomicBool) -> Option<DiscoveryResult> {
    progress("正在启动 ADB…");
    let _ = adb::run(&["start-server"], 10000);

    let devices = adb::devices();
    let mut saw_unauthorized = false;

    for device in &devices {
        if cancelled(cancel) {
            return None;
        }
        if device.state == "unauthorized" {
            saw_unauthorized = true;
            continue;
        }
        if device.state != "device" {
            continue;
        }
        let model = if device.model.is_empty() { adb::model(&device.serial) } else { device.model.clone() };
        if !adb::is_quest_model(&model) {
            continue;
        }
        if device.serial.contains(':') {
            let ip = device.serial.split(':').next().unwrap_or("").to_string();
            return Some(DiscoveryResult { serial: device.serial.clone(), model, ip, via_usb: false });
        }
        progress("检测到 USB 连接的 Quest，正在开启无线调试…");
        adb::tcpip(&device.serial, 5555);
        let ip = adb::wifi_ip(&device.serial);
        if !ip.is_empty() {
            let wireless = format!("{}:5555", ip);
            for _ in 0..6 {
                if cancelled(cancel) {
                    return None;
                }
                progress(&format!("正在通过 WiFi 连接 {}…（头显里如弹出“允许无线调试”，请点允许）", ip));
                if adb::connect(&wireless) {
                    if let Some(wireless_model) = adb::verify_quest(&wireless) {
                        return Some(DiscoveryResult { serial: wireless, model: wireless_model, ip, via_usb: false });
                    }
                }
                std::thread::sleep(Duration::from_millis(1000));
            }
        }
        return Some(DiscoveryResult { serial: device.serial.clone(), model, ip, via_usb: true });
    }

    if saw_unauthorized {
        progress("请在头显里点“允许 USB 调试”");
    }

    progress("正在通过 mDNS 查找…");
    let services = adb::mdns();
    for service in services.iter().filter(|s| s.kind.contains("_adb-tls-connect")) {
        if cancelled(cancel) {
            return None;
        }
        let host_port = format!("{}:{}", service.host, service.port);
        if adb::connect(&host_port) {
            if let Some(model) = adb::verify_quest(&host_port) {
                return Some(DiscoveryResult { serial: host_port, model, ip: service.host.clone(), via_usb: false });
            }
            adb::disconnect(&host_port);
        }
    }

    if !cfg.last_ip.trim().is_empty() {
        progress(&format!("正在尝试上次连接的 {}…", cfg.last_ip));
        let host_port = format!("{}:5555", cfg.last_ip);
        if adb::connect(&host_port) {
            if let Some(model) = adb::verify_quest(&host_port) {
                return Some(DiscoveryResult { serial: host_port, model, ip: cfg.last_ip.clone(), via_usb: false });
            }
            adb::disconnect(&host_port);
        }
    }

    progress("正在局域网内查找 Quest…");
    let hosts = local_subnet_hosts();
    let started = std::time::Instant::now();
    let open = scan_port(&hosts, 5555, 350, 64, cancel);
    progress(&format!("局域网扫描完成：{} 个地址，{} 个开放端口，用时 {}ms", hosts.len(), open.len(), started.elapsed().as_millis()));
    for ip in open {
        if cancelled(cancel) {
            return None;
        }
        let host_port = format!("{}:5555", ip);
        if adb::connect(&host_port) {
            if let Some(model) = adb::verify_quest(&host_port) {
                return Some(DiscoveryResult { serial: host_port, model, ip, via_usb: false });
            }
            adb::disconnect(&host_port);
        }
    }
    None
}

pub fn pair_and_connect(pairing_host_port: &str, code: &str, connect_host_port: Option<&str>, progress: &dyn Fn(&str), cancel: &AtomicBool) -> Result<DiscoveryResult, String> {
    progress(&format!("正在配对 {}…", pairing_host_port));
    if !adb::pair(pairing_host_port, code) {
        return Err("配对失败：请确认配对码正确，且头显仍停留在“使用配对码配对设备”页面。".into());
    }
    let ip = pairing_host_port.split(':').next().unwrap_or("").to_string();
    progress("配对成功，正在连接…");
    for _ in 0..8 {
        if cancelled(cancel) {
            return Err("已取消".into());
        }
        let services = adb::mdns();
        for connect in services.iter().filter(|s| s.kind.contains("_adb-tls-connect")) {
            let host_port = format!("{}:{}", connect.host, connect.port);
            if adb::connect(&host_port) {
                if let Some(model) = adb::verify_quest(&host_port) {
                    return Ok(DiscoveryResult { serial: host_port, model, ip: connect.host.clone(), via_usb: false });
                }
            }
        }
        std::thread::sleep(Duration::from_millis(700));
    }
    let mut candidates: Vec<String> = Vec::new();
    if let Some(c) = connect_host_port {
        if !c.trim().is_empty() {
            candidates.push(c.to_string());
        }
    }
    candidates.push(format!("{}:5555", ip));
    candidates.dedup();
    for host_port in candidates {
        if adb::connect(&host_port) {
            if let Some(model) = adb::verify_quest(&host_port) {
                return Ok(DiscoveryResult { serial: host_port, model, ip: ip.clone(), via_usb: false });
            }
        }
    }
    Err("配对成功，但连接失败。请在头显“无线调试”页面查看“IP 地址和端口”，填入后重试。".into())
}

fn pcwstr_to_string(p: windows::core::PWSTR) -> String {
    if p.is_null() {
        return String::new();
    }
    unsafe {
        let mut len = 0usize;
        while *p.0.add(len) != 0 && len < 512 {
            len += 1;
        }
        String::from_utf16_lossy(std::slice::from_raw_parts(p.0, len))
    }
}

pub fn local_subnet_hosts() -> Vec<String> {
    let mut result: Vec<String> = Vec::new();
    unsafe {
        let mut size: u32 = 16 * 1024;
        let mut buf: Vec<u8> = vec![0; size as usize];
        let flags = GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER;
        let mut res = GetAdaptersAddresses(AF_INET.0 as u32, flags, None, Some(buf.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH), &mut size);
        if res == windows::Win32::Foundation::ERROR_BUFFER_OVERFLOW.0 {
            buf.resize(size as usize, 0);
            res = GetAdaptersAddresses(AF_INET.0 as u32, flags, None, Some(buf.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH), &mut size);
        }
        if res != 0 {
            return result;
        }
        let mut p = buf.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH;
        while !p.is_null() {
            let a = &*p;
            let name = pcwstr_to_string(a.FriendlyName);
            let desc = pcwstr_to_string(a.Description);
            let text = format!("{} {}", name, desc).to_ascii_lowercase();
            let virtual_adapter = ["vmware", "virtualbox", "vethernet", "hyper-v", "wsl", "loopback", "tailscale", "zerotier", "tap-windows", "openvpn", "bluetooth"].iter().any(|k| text.contains(k));
            let up = a.OperStatus.0 == 1;
            if up && !virtual_adapter {
                let mut u = a.FirstUnicastAddress;
                while !u.is_null() {
                    let ua = &*u;
                    let sa = ua.Address.lpSockaddr;
                    if !sa.is_null() && (*sa).sa_family == AF_INET {
                        let bytes = (*sa).sa_data;
                        let ip = Ipv4Addr::new(bytes[2] as u8, bytes[3] as u8, bytes[4] as u8, bytes[5] as u8);
                        let o = ip.octets();
                        if o[0] != 127 && !(o[0] == 169 && o[1] == 254) {
                            for i in 1..=254u8 {
                                let host = format!("{}.{}.{}.{}", o[0], o[1], o[2], i);
                                if host != ip.to_string() && !result.contains(&host) {
                                    result.push(host);
                                }
                            }
                        }
                    }
                    u = ua.Next;
                }
            }
            p = a.Next;
        }
    }
    result
}

fn scan_port(hosts: &[String], port: u16, timeout_ms: u64, concurrency: usize, cancel: &AtomicBool) -> Vec<String> {
    let open: Mutex<Vec<String>> = Mutex::new(Vec::new());
    let next = AtomicUsize::new(0);
    let timeout = Duration::from_millis(timeout_ms);
    let workers = concurrency.min(hosts.len().max(1));
    std::thread::scope(|s| {
        for _ in 0..workers {
            s.spawn(|| loop {
                if cancelled(cancel) {
                    break;
                }
                let i = next.fetch_add(1, Ordering::Relaxed);
                if i >= hosts.len() {
                    break;
                }
                let host = &hosts[i];
                let Ok(ip) = host.parse::<Ipv4Addr>() else { continue };
                let addr = SocketAddr::from((ip, port));
                if TcpStream::connect_timeout(&addr, timeout).is_ok() {
                    open.lock().unwrap().push(host.clone());
                }
            });
        }
    });
    open.into_inner().unwrap()
}
