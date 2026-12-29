use crate::config::AppConfig;
use crate::discovery::DiscoveryResult;

pub enum Msg {
    LaunchScrcpy(String, String, AppConfig),
    SearchAgain,
    SearchProgress(u64, String),
    SearchDone(u64, Option<DiscoveryResult>),
    PairProgress(u64, String),
    PairDone(u64, Result<DiscoveryResult, String>),
    WatchPairing(String),
    WatchConnect(DiscoveryResult),
    WatchUsbHint(String),
    WatchUsbResult(Option<DiscoveryResult>),
    WatchDone,
    ScrcpyLog(String),
    ScrcpyExited,
    EmbedFound(isize),
    EmbedTimeout,
}
