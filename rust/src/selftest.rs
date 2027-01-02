use crate::adb;
use crate::msg;
use crate::config::{exe_dir, AppConfig};
use crate::scrcpy;

pub fn run() -> i32 {
    let mut sb = String::new();
    let mut failed = 0;
    let mut check = |name: &str, ok: bool, detail: &str| {
        if !ok {
            failed += 1;
        }
        sb.push_str(&format!("{} {}{}\n", if ok { "PASS" } else { "FAIL" }, name, if detail.is_empty() { String::new() } else { format!(" :: {}", detail) }));
    };

    let devices = adb::parse_devices(
        "List of devices attached\n\
         192.168.1.50:5555 device product:hollywood model:Quest_3 device:hollywood transport_id:3\n\
         ABC123 unauthorized usb:1-1 transport_id:1\n",
    );
    check("parse devices count", devices.len() == 2, &devices.len().to_string());
    check("parse devices model", devices.first().map(|d| d.model == "Quest 3").unwrap_or(false), devices.first().map(|d| d.model.as_str()).unwrap_or(""));
    check("parse devices state", devices.get(1).map(|d| d.state == "unauthorized").unwrap_or(false), "");

    let mdns = adb::parse_mdns(
        "List of discovered mdns services\n\
         adb-abc\t_adb-tls-connect._tcp\t192.168.1.50:37099\n\
         adb-abc\t_adb-tls-pairing._tcp\t192.168.1.50:37123\n",
    );
    check("parse mdns count", mdns.len() == 2, &mdns.len().to_string());
    check("parse mdns connect", mdns.iter().any(|m| m.kind.contains("connect") && m.port == 37099), "");
    check("parse mdns pairing", mdns.iter().any(|m| m.kind.contains("pairing") && m.port == 37123), "");

    let ip = adb::parse_ip_route("192.168.1.0/24 dev wlan0 proto kernel scope link src 192.168.1.50");
    check("parse ip route", ip == "192.168.1.50", &ip);

    let size = adb::parse_wm_size("Physical size: 4128x2208");
    check("parse wm size", size == (4128, 2208), &format!("{:?}", size));

    check("quest model", adb::is_quest_model("Quest 3") && adb::is_quest_model("Quest 3S") && !adb::is_quest_model("Pixel 8"), "");
    check("profile kind q3", scrcpy::profile_kind("Quest 3") == "quest3", "");
    check("profile kind q3s", scrcpy::profile_kind("Quest 3S") == "quest3s", "");

    let fixed_addr = adb::parse_ip_addr("3: wlan0: <BROADCAST,MULTICAST,UP> mtu 1500 state UP\n    inet 192.168.1.50/24 brd 192.168.1.255 scope global wlan0");
    check("parse interface CIDR address", fixed_addr == "192.168.1.50", &fixed_addr);

    let cfg = AppConfig { quality: "balanced".into(), view_mode: "eye169".into(), fps: 60, ..Default::default() };
    let args = scrcpy::build_args("192.168.1.50:5555", "Quest 3", &cfg, &scrcpy::video_window_title(21));
    let joined = args.join(" ");
    check("args crop q3", joined.contains("--crop=1792:1008:2200:600"), &joined);
    check("args angle q3", joined.contains("--angle=-22"), "");
    check("args bitrate", joined.contains("--video-bit-rate=16M"), "");
    check("args no-control", joined.contains("--no-control"), "");
    check("args serial", joined.contains("-s 192.168.1.50:5555"), "");

    let both = AppConfig { view_mode: "both".into(), ..Default::default() };
    let title = scrcpy::video_window_title(22);
    let args_both = scrcpy::build_args("192.168.1.50:5555", "Quest 3", &both, &title).join(" ");
    check("args both", args_both.contains("--max-size=1920") && !args_both.contains("--crop"), "");

    let q3s = AppConfig { view_mode: "eye169".into(), ..Default::default() };
    let args_q3s = scrcpy::build_args("192.168.1.50:5555", "Quest 3S", &q3s, &title).join(" ");
    check("args crop q3s", args_q3s.contains("--crop=1680:946:62:456"), "");

    check("async generation is current", msg::is_current(8, 8), "");
    check("stale async generation is rejected", !msg::is_current(7, 8) && !msg::is_current(9, 8), "");
    check("video session titles are unique", scrcpy::video_window_title(1) != scrcpy::video_window_title(2), "");
    check("video title passed to scrcpy", joined.contains("--window-title=QuestMirrorVideo-") && joined.contains("-21 --window-x="), &joined);
    check("window must belong to scrcpy process", scrcpy::owns_process_window(101, 101), "");
    check("foreign window is not embedded", !scrcpy::owns_process_window(999, 101) && !scrcpy::owns_process_window(0, 101) && !scrcpy::owns_process_window(101, 0), "");

    let tail = if failed == 0 { "ALL PASSED\n".to_string() } else { format!("FAILED: {}\n", failed) };
    sb.push_str(&tail);
    let _ = std::fs::write(exe_dir().join("selftest.txt"), &sb);
    if failed == 0 {
        0
    } else {
        1
    }
}
