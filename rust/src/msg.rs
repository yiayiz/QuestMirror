use crate::config::AppConfig;
use crate::discovery::DiscoveryResult;

pub enum Msg {
    LaunchScrcpy(u64, String, String, AppConfig),
    SearchAgain(u64),
    SearchProgress(u64, String),
    SearchDone(u64, Option<DiscoveryResult>),
    PairProgress(u64, String),
    PairDone(u64, Result<DiscoveryResult, String>),
    WatchPairing(u64, String),
    WatchConnect(u64, DiscoveryResult),
    WatchUsbHint(u64, String),
    WatchUsbResult(u64, Option<DiscoveryResult>),
    WatchDone(u64),
    ScrcpyLog(u64, String),
    ScrcpyExited(u64),
    EmbedFound(u64, isize),
    EmbedTimeout(u64),
}

pub fn is_current(received: u64, current: u64) -> bool {
    received == current
}
