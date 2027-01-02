use crate::adb;
use crate::color::{Color, Palette};
use crate::config::{log_line, AppConfig};
use crate::discovery::{self, DiscoveryResult};
use crate::gfx::{Gfx, Layer};
use crate::glass::{fade, ui_color, Backdrop, Glass, GlassStyle, Shape};
use crate::motion::Motion;
use crate::msg::{self, Msg};
use crate::painter::{Align, TextStyle};
use crate::rect::{rect, Rect};
use crate::scrcpy::ScrcpyLauncher;
use crate::widgets::*;
use crate::window::{self, Button, CursorKind, Ev};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::Memory::{GlobalLock, GlobalUnlock};
use windows::Win32::System::Ole::CF_UNICODETEXT;
use windows::Win32::System::Registry::*;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::System::WinRT::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows_numerics::{Vector2, Vector3};

const ICON_MIN: char = '\u{E921}';
const ICON_MAX: char = '\u{E922}';
const ICON_CLOSE: char = '\u{E8BB}';
const ICON_SETTINGS: char = '\u{E713}';
const ICON_FULLSCREEN: char = '\u{E740}';
const ICON_REFRESH: char = '\u{E72C}';

const MARGIN: f32 = 14.0;
const BAR_H: f32 = 58.0;
const BAR_Y: f32 = 14.0;
const CARD_RADIUS: f32 = 24.0;
const PANEL_W: f32 = 560.0;
const PANEL_H: f32 = 500.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Rescan,
    Fullscreen,
    Settings,
    Min,
    Max,
    Close,
    PairCode,
    PairAddr,
    Pair,
    Scrim,
    CloseSettings,
    Quality(usize),
    ViewMode(usize),
    Fps(usize),
    AutoStart,
    Cancel,
    Save,
}

thread_local! {
    static HITS: RefCell<Vec<(Hit, Rect)>> = const { RefCell::new(Vec::new()) };
}

pub fn hit_test(x: f32, y: f32) -> isize {
    let hit = HITS.with(|h| h.borrow().iter().rev().any(|(_, r)| r.contains(x, y)));
    if hit {
        return HTCLIENT as isize;
    }
    HTCAPTION as isize
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum View {
    Onboarding,
    Video,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum StatusKind {
    Searching,
    Connected,
    Waiting,
    Error,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Field {
    Code,
    Addr,
}

#[derive(Clone)]
struct Draft {
    quality: String,
    view_mode: String,
    fps: i32,
    auto_start: bool,
}

impl Draft {
    fn from_cfg(c: &AppConfig) -> Self {
        Self { quality: c.quality.clone(), view_mode: c.view_mode.clone(), fps: c.fps, auto_start: c.auto_start }
    }
}

const QUALITY_OPTS: [&str; 3] = ["流畅 8M", "均衡 16M", "高清 30M"];
const VIEW_OPTS: [&str; 3] = ["单眼 16:9", "单眼 1:1", "双眼"];
const FPS_OPTS: [&str; 2] = ["30 FPS", "60 FPS"];

fn quality_index(q: &str) -> usize {
    match q {
        "smooth" => 0,
        "high" => 2,
        _ => 1,
    }
}
fn quality_value(i: usize) -> &'static str {
    match i {
        0 => "smooth",
        2 => "high",
        _ => "balanced",
    }
}
fn view_index(v: &str) -> usize {
    match v {
        "eye11" => 1,
        "both" => 2,
        _ => 0,
    }
}
fn view_value(i: usize) -> &'static str {
    match i {
        1 => "eye11",
        2 => "both",
        _ => "eye169",
    }
}

#[derive(Clone, Copy, Default)]
struct Layout {
    bar_left: Rect,
    bar_right: Rect,
    logo: Rect,
    title: Rect,
    status: Rect,
    btn_rescan: Rect,
    btn_fullscreen: Rect,
    btn_settings: Rect,
    btn_min: Rect,
    btn_max: Rect,
    btn_close: Rect,
    sep_x: f32,
    headline: Rect,
    sub: Rect,
    progress: Rect,
    search: Rect,
    card1: Rect,
    card2: Rect,
    c1_badge: Rect,
    c1_title: Rect,
    c1_steps: [Rect; 3],
    c1_note: Rect,
    c1_code_label: Rect,
    c1_code: Rect,
    c1_addr_label: Rect,
    c1_addr: Rect,
    c1_pair: Rect,
    c1_hint: Rect,
    c2_badge: Rect,
    c2_title: Rect,
    c2_text: Rect,
    c2_usb: Rect,
    log: Rect,
    video: Rect,
    panel: Rect,
    p_title: Rect,
    p_close: Rect,
    p_quality: Rect,
    p_view: Rect,
    p_fps: Rect,
    p_auto: Rect,
    p_auto_label: Rect,
    p_note: Rect,
    p_cancel: Rect,
    p_save: Rect,
    p_l_quality: Rect,
    p_l_view: Rect,
    p_l_fps: Rect,
}

fn rel(r: Rect, origin: Rect) -> Rect {
    rect(r.x - origin.x, r.y - origin.y, r.w, r.h)
}

pub struct App {
    hwnd: HWND,
    gfx: Rc<Gfx>,
    scale: f32,
    size: (f32, f32),
    pal: Palette,
    motion: Motion,
    dark: bool,
    accent: Color,
    cfg: AppConfig,
    view: View,
    status_text: String,
    status_kind: StatusKind,
    search_text: String,
    pair_hint: String,
    usb_hint: String,
    log_text: String,
    focus: Option<Field>,
    settings_open: bool,
    draft: Draft,
    fullscreen: bool,
    saved_rect: Option<(i32, i32, i32, i32)>,
    saved_maximized: bool,
    mirroring: bool,
    current: Option<DiscoveryResult>,
    embed_timeout: bool,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    gen: u64,
    cancel: Arc<AtomicBool>,
    pairing_busy: bool,
    usb_busy: bool,
    watch_busy: bool,
    watch_last: Instant,
    resize_last: Instant,
    last_pairing_endpoint: String,
    launcher: ScrcpyLauncher,
    root: ContainerVisual,
    _target: DesktopWindowTarget,
    style: GlassStyle,
    panel_style: GlassStyle,
    bg: SpriteVisual,
    tint: SpriteVisual,
    rim: ShapeVisual,
    rim_geo: CompositionRoundedRectangleGeometry,
    onboard_layer: Layer,
    video_layer: Layer,
    marquee: Marquee,
    bar_left: Glass,
    bar_right: Glass,
    card1: Glass,
    card2: Glass,
    panel: Glass,
    scrim: SpriteVisual,
    bar_left_layer: Layer,
    bar_right_layer: Layer,
    card1_layer: Layer,
    card2_layer: Layer,
    panel_layer: Layer,
    status_pill: StatusPill,
    btn_rescan: PillButton,
    btn_fullscreen: PillButton,
    btn_settings: PillButton,
    btn_min: PillButton,
    btn_max: PillButton,
    btn_close: PillButton,
    btn_pair: PillButton,
    btn_save: PillButton,
    btn_cancel: PillButton,
    btn_close_settings: PillButton,
    field_code: TextField,
    field_addr: TextField,
    seg_quality: Segmented,
    seg_view: Segmented,
    seg_fps: Segmented,
    toggle_auto: Toggle,
    layout: Layout,
    hover: Option<Hit>,
    pressed: Option<Hit>,
    closing: bool,
}

fn system_dark() -> bool {
    unsafe {
        let mut val: u32 = 0;
        let mut size: u32 = 4;
        let r = RegGetValueW(HKEY_CURRENT_USER, w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"), w!("AppsUseLightTheme"), RRF_RT_REG_DWORD, None, Some(&mut val as *mut _ as *mut _), Some(&mut size));
        if r.is_ok() {
            val == 0
        } else {
            false
        }
    }
}

fn system_accent() -> Color {
    let fallback = Color::rgb(91, 124, 255);
    unsafe {
        let mut color: u32 = 0;
        let mut opaque = BOOL(0);
        if DwmGetColorizationColor(&mut color, &mut opaque).is_ok() {
            let r = ((color >> 16) & 0xff) as f32 / 255.0;
            let g = ((color >> 8) & 0xff) as f32 / 255.0;
            let b = (color & 0xff) as f32 / 255.0;
            let max = r.max(g).max(b);
            let min = r.min(g).min(b);
            if max - min > 0.12 && max > 0.25 {
                return Color { r, g, b, a: 1.0 };
            }
        }
    }
    fallback
}

impl App {
    pub fn new(hwnd: HWND, gfx: Rc<Gfx>, tx: Sender<Msg>, rx: Receiver<Msg>, demo_video: bool) -> Result<Self> {
        let scale = window::dpi_scale(hwnd);
        window::set_scale(scale);
        let (cw, ch) = window::client_size(hwnd);
        let size = (cw as f32 / scale, ch as f32 / scale);
        let dark = system_dark();
        let accent = system_accent();
        let pal = Palette::new(dark, accent);
        let motion = Motion::default();
        let cfg = AppConfig::load();

        let c = &gfx.compositor;
        let target = unsafe { c.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(hwnd, false)? };
        let root = c.CreateContainerVisual()?;
        target.SetRoot(&root)?;

        let bg = c.CreateSpriteVisual()?;
        let tint = c.CreateSpriteVisual()?;
        let rim = c.CreateShapeVisual()?;
        let rim_geo = c.CreateRoundedRectangleGeometry()?;
        let rim_shape = c.CreateSpriteShapeWithGeometry(&rim_geo)?;
        rim_shape.SetStrokeThickness(1.0)?;
        rim.Shapes()?.Append(&rim_shape)?;
        let kids = root.Children()?;
        kids.InsertAtTop(&bg)?;
        kids.InsertAtTop(&tint)?;
        kids.InsertAtTop(&rim)?;

        let onboard_layer = gfx.layer()?;
        let video_layer = gfx.layer()?;
        kids.InsertAtTop(&onboard_layer.visual)?;
        kids.InsertAtTop(&video_layer.visual)?;

        let marquee = Marquee::new(&gfx)?;
        marquee.attach(&root)?;

        let style = GlassStyle::new(&gfx, Backdrop::Live, scale, if dark { 1.0 } else { 0.55 })?;
        let panel_style = GlassStyle::new(&gfx, Backdrop::Frost, scale, if dark { 1.0 } else { 0.55 })?;

        let bar_left = Glass::new(&gfx, (cw as f32, ch as f32))?;
        let bar_right = Glass::new(&gfx, (cw as f32, ch as f32))?;
        let card1 = Glass::new(&gfx, (cw as f32, ch as f32))?;
        let card2 = Glass::new(&gfx, (cw as f32, ch as f32))?;
        let panel = Glass::new(&gfx, (cw as f32, ch as f32))?;
        for g in [&bar_left, &bar_right, &card1, &card2] {
            kids.InsertAtTop(&g.root)?;
        }
        let scrim = c.CreateSpriteVisual()?;
        scrim.SetBrush(&c.CreateColorBrushWithColor(ui_color(pal.scrim))?)?;
        scrim.SetOpacity(0.0)?;
        scrim.SetIsVisible(false)?;
        kids.InsertAtTop(&scrim)?;
        kids.InsertAtTop(&panel.root)?;

        let bar_left_layer = gfx.layer()?;
        let bar_right_layer = gfx.layer()?;
        let card1_layer = gfx.layer()?;
        let card2_layer = gfx.layer()?;
        let panel_layer = gfx.layer()?;
        bar_left_layer.visual.SetOffset(Vector3::default())?;
        bar_left.content.Children()?.InsertAtTop(&bar_left_layer.visual)?;
        bar_right.content.Children()?.InsertAtTop(&bar_right_layer.visual)?;
        card1.content.Children()?.InsertAtTop(&card1_layer.visual)?;
        card2.content.Children()?.InsertAtTop(&card2_layer.visual)?;
        panel.content.Children()?.InsertAtTop(&panel_layer.visual)?;

        let status_pill = StatusPill::new(&gfx)?;
        status_pill.attach(&bar_left.content)?;
        let btn_rescan = PillButton::new(&gfx, ButtonKind::Primary, "重新扫描", Some(ICON_REFRESH))?;
        let btn_fullscreen = PillButton::new(&gfx, ButtonKind::Ghost, "全屏", Some(ICON_FULLSCREEN))?;
        let btn_settings = PillButton::new(&gfx, ButtonKind::Ghost, "设置", Some(ICON_SETTINGS))?;
        let btn_min = PillButton::new(&gfx, ButtonKind::Icon, "", Some(ICON_MIN))?;
        let btn_max = PillButton::new(&gfx, ButtonKind::Icon, "", Some(ICON_MAX))?;
        let btn_close = PillButton::new(&gfx, ButtonKind::Icon, "", Some(ICON_CLOSE))?;
        for b in [&btn_rescan, &btn_fullscreen, &btn_settings, &btn_min, &btn_max, &btn_close] {
            b.attach(&bar_right.content)?;
        }
        let btn_pair = PillButton::new(&gfx, ButtonKind::Primary, "配对并连接", None)?;
        btn_pair.attach(&card1.content)?;
        let field_code = TextField::new(&gfx, "6 位数字", true, 6, true, 18.0, true)?;
        let field_addr = TextField::new(&gfx, "自动发现，可留空", false, 64, false, 13.0, false)?;
        field_code.attach(&card1.content)?;
        field_addr.attach(&card1.content)?;

        let btn_save = PillButton::new(&gfx, ButtonKind::Primary, "保存", None)?;
        let btn_cancel = PillButton::new(&gfx, ButtonKind::Ghost, "取消", None)?;
        let btn_close_settings = PillButton::new(&gfx, ButtonKind::Icon, "", Some(ICON_CLOSE))?;
        let seg_quality = Segmented::new(&gfx, &QUALITY_OPTS)?;
        let seg_view = Segmented::new(&gfx, &VIEW_OPTS)?;
        let seg_fps = Segmented::new(&gfx, &FPS_OPTS)?;
        let toggle_auto = Toggle::new(&gfx)?;
        for b in [&btn_save, &btn_cancel, &btn_close_settings] {
            b.attach(&panel.content)?;
        }
        seg_quality.attach(&panel.content)?;
        seg_view.attach(&panel.content)?;
        seg_fps.attach(&panel.content)?;
        toggle_auto.attach(&panel.content)?;

        let launcher = ScrcpyLauncher::new(tx.clone(), hwnd.0 as isize);
        let mut app = Self {
            hwnd,
            gfx,
            scale,
            size,
            pal,
            motion,
            dark,
            accent,
            cfg,
            view: View::Onboarding,
            status_text: "正在查找设备…".into(),
            status_kind: StatusKind::Searching,
            search_text: "正在查找 Quest 3…".into(),
            pair_hint: "等待头显显示配对码…".into(),
            usb_hint: "等待 USB 连接…".into(),
            log_text: String::new(),
            focus: None,
            settings_open: false,
            draft: Draft::from_cfg(&AppConfig::default()),
            fullscreen: false,
            saved_rect: None,
            saved_maximized: false,
            mirroring: false,
            current: None,
            embed_timeout: false,
            tx,
            rx,
            gen: 0,
            cancel: Arc::new(AtomicBool::new(true)),
            pairing_busy: false,
            usb_busy: false,
            watch_busy: false,
            watch_last: Instant::now(),
            resize_last: Instant::now(),
            last_pairing_endpoint: String::new(),
            launcher,
            root,
            _target: target,
            style,
            panel_style,
            bg,
            tint,
            rim,
            rim_geo,
            onboard_layer,
            video_layer,
            marquee,
            bar_left,
            bar_right,
            card1,
            card2,
            panel,
            scrim,
            bar_left_layer,
            bar_right_layer,
            card1_layer,
            card2_layer,
            panel_layer,
            status_pill,
            btn_rescan,
            btn_fullscreen,
            btn_settings,
            btn_min,
            btn_max,
            btn_close,
            btn_pair,
            btn_save,
            btn_cancel,
            btn_close_settings,
            field_code,
            field_addr,
            seg_quality,
            seg_view,
            seg_fps,
            toggle_auto,
            layout: Layout::default(),
            hover: None,
            pressed: None,
            closing: false,
        };
        app.draft = Draft::from_cfg(&app.cfg);
        app.apply_theme()?;
        if demo_video {
            app.view = View::Video;
            app.mirroring = true;
            app.status_text = "已连接：Quest 3 (192.168.1.50)".into();
            app.status_kind = StatusKind::Connected;
            app.status_pill.width = 26.0 + app.measure(&app.status_text.clone(), 12.5, 500) + 14.0;
            let _ = app.status_pill.set(&app.status_text.clone(), app.pal.green, &app.pal, app.scale);
            app.relayout(false)?;
            app.launcher.watch_window();
        } else {
            app.relayout(false)?;
            app.start_search();
        }
        Ok(app)
    }

    fn measure(&self, s: &str, size: f32, weight: u16) -> f32 {
        self.gfx.shared.measure(s, size, weight, None).0
    }

    fn status_color(&self, kind: StatusKind) -> Color {
        match kind {
            StatusKind::Connected => self.pal.green,
            StatusKind::Waiting => self.pal.orange,
            StatusKind::Error => self.pal.red,
            StatusKind::Searching => self.pal.accent,
        }
    }

    fn apply_theme(&mut self) -> Result<()> {
        self.pal = Palette::new(self.dark, self.accent);
        let pal = self.pal.clone();
        let s = self.scale;
        let (w, h) = self.size;
        let (wpx, hpx) = (w * s, h * s);
        let c = &self.gfx.compositor;
        self.bg.SetSize(Vector2 { X: wpx, Y: hpx })?;
        self.tint.SetSize(Vector2 { X: wpx, Y: hpx })?;
        self.rim.SetSize(Vector2 { X: wpx, Y: hpx })?;
        if let Ok(behind) = c.CreateHostBackdropBrush() {
            let src = CompositionEffectSourceParameter::Create(h!("behind"))?;
            let fx = crate::effect::Effect::saturation(src.cast::<windows::Graphics::Effects::IGraphicsEffectSource>()?, if pal.dark { 1.5 } else { 1.3 });
            let brush = c.CreateEffectFactory(&fx)?.CreateBrush()?;
            brush.SetSourceParameter(h!("behind"), &behind)?;
            self.bg.SetBrush(&brush)?;
        } else {
            self.bg.SetBrush(&c.CreateColorBrushWithColor(ui_color(pal.solid))?)?;
        }
        let grad = c.CreateLinearGradientBrush()?;
        grad.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
        grad.SetEndPoint(Vector2 { X: 0.0, Y: 1.0 })?;
        grad.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(0.0, ui_color(pal.tint.0))?)?;
        grad.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(1.0, ui_color(pal.tint.1))?)?;
        self.tint.SetBrush(&grad)?;
        let rim_brush = c.CreateLinearGradientBrush()?;
        rim_brush.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
        rim_brush.SetEndPoint(Vector2 { X: 0.0, Y: 1.0 })?;
        rim_brush.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(0.0, ui_color(pal.rim))?)?;
        rim_brush.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(1.0, ui_color(pal.rim.alpha(pal.rim.a * 0.3)))?)?;
        self.rim.Shapes()?.GetAt(0)?.cast::<CompositionSpriteShape>()?.SetStrokeBrush(&rim_brush)?;
        self.rim_geo.SetOffset(Vector2 { X: 0.5, Y: 0.5 })?;
        self.rim_geo.SetSize(Vector2 { X: (wpx - 1.0).max(0.0), Y: (hpx - 1.0).max(0.0) })?;
        let r = if self.fullscreen { 0.0 } else { 8.0 * s };
        self.rim_geo.SetCornerRadius(Vector2 { X: r, Y: r })?;
        self.root.SetClip(&c.CreateGeometricClipWithGeometry(&self.rim_geo)?)?;
        self.scrim.SetBrush(&c.CreateColorBrushWithColor(ui_color(pal.scrim))?)?;
        self.scrim.SetSize(Vector2 { X: wpx, Y: hpx })?;
        self.style = GlassStyle::new(&self.gfx, Backdrop::Live, s, if pal.dark { 1.0 } else { 0.55 })?;
        self.panel_style = GlassStyle::new(&self.gfx, Backdrop::Frost, s, if pal.dark { 1.0 } else { 0.55 })?;
        let card_tint = pal.card_tint;
        let card_rim = pal.card_rim;
        let panel_tint = if pal.dark { (Color::rgba(30, 33, 44, 0.86), Color::rgba(20, 22, 30, 0.92)) } else { (Color::rgba(250, 251, 255, 0.86), Color::rgba(240, 244, 252, 0.92)) };
        self.bar_left.style(&self.style, &pal, pal.tint, pal.rim)?;
        self.bar_right.style(&self.style, &pal, pal.tint, pal.rim)?;
        self.card1.style(&self.style, &pal, card_tint, card_rim)?;
        self.card2.style(&self.style, &pal, card_tint, card_rim)?;
        self.panel.style(&self.panel_style, &pal, panel_tint, card_rim)?;
        window::set_dark(self.hwnd, self.dark);
        Ok(())
    }

    fn compute_layout(&self) -> Layout {
        let (w, h) = self.size;
        let mut l = Layout::default();
        let title_w = self.measure("Quest 3 投屏", 15.0, 600);
        let pill_w = self.status_pill.width;
        let left_w = 14.0 + 34.0 + 10.0 + title_w + 14.0 + pill_w + 16.0;
        l.bar_left = rect(MARGIN, BAR_Y, left_w, BAR_H);
        let right_w = 403.0;
        l.bar_right = rect(w - MARGIN - right_w, BAR_Y, right_w, BAR_H);
        l.logo = rect(l.bar_left.x + 14.0, l.bar_left.y + 12.0, 34.0, 34.0);
        l.title = rect(l.logo.right() + 10.0, l.bar_left.y, title_w + 6.0, BAR_H);
        l.status = rect(l.title.right() + 8.0, l.bar_left.y + 15.0, pill_w, 28.0);
        let mut x = l.bar_right.x + 10.0;
        let by = l.bar_right.y;
        l.btn_rescan = rect(x, by + 10.0, 96.0, 38.0);
        x += 96.0 + 8.0;
        l.btn_fullscreen = rect(x, by + 10.0, 76.0, 38.0);
        x += 76.0 + 8.0;
        l.btn_settings = rect(x, by + 10.0, 76.0, 38.0);
        x += 76.0 + 10.0;
        l.sep_x = x;
        x += 1.0 + 8.0;
        l.btn_min = rect(x, by + 12.0, 34.0, 34.0);
        x += 34.0;
        l.btn_max = rect(x, by + 12.0, 34.0, 34.0);
        x += 34.0;
        l.btn_close = rect(x, by + 12.0, 34.0, 34.0);

        let cw = (w - 80.0).min(900.0);
        let cx = (w - cw) / 2.0;
        let top = BAR_Y + BAR_H + 14.0;
        l.headline = rect(cx, top, cw, 36.0);
        l.sub = rect(cx, top + 42.0, cw, 22.0);
        l.progress = rect(cx, top + 72.0, cw, 6.0);
        l.search = rect(cx, top + 86.0, cw, 22.0);
        l.card1 = rect(cx, top + 118.0, cw, 318.0);
        l.card2 = rect(cx, l.card1.bottom() + 20.0, cw, 124.0);
        l.log = rect(cx, l.card2.bottom() + 10.0, cw, 18.0);
        let c1 = l.card1;
        l.c1_badge = rect(c1.x + 24.0, c1.y + 20.0, 36.0, 36.0);
        l.c1_title = rect(c1.x + 72.0, c1.y + 22.0, cw - 96.0, 32.0);
        for i in 0..3 {
            l.c1_steps[i] = rect(c1.x + 24.0, c1.y + 68.0 + i as f32 * 24.0, cw - 48.0, 20.0);
        }
        l.c1_note = rect(c1.x + 24.0, c1.y + 148.0, cw - 48.0, 56.0);
        l.c1_code_label = rect(c1.x + 24.0, c1.y + 220.0, 56.0, 42.0);
        l.c1_code = rect(c1.x + 84.0, c1.y + 220.0, 150.0, 42.0);
        l.c1_addr_label = rect(c1.x + 250.0, c1.y + 220.0, 40.0, 42.0);
        l.c1_addr = rect(c1.x + 296.0, c1.y + 220.0, 250.0, 42.0);
        l.c1_pair = rect(c1.right() - 24.0 - 210.0, c1.y + 220.0, 210.0, 42.0);
        l.c1_hint = rect(c1.x + 24.0, c1.y + 278.0, cw - 48.0, 20.0);
        let c2 = l.card2;
        l.c2_badge = rect(c2.x + 24.0, c2.y + 18.0, 36.0, 36.0);
        l.c2_title = rect(c2.x + 72.0, c2.y + 20.0, cw - 96.0, 32.0);
        l.c2_text = rect(c2.x + 24.0, c2.y + 64.0, cw - 48.0, 22.0);
        l.c2_usb = rect(c2.x + 24.0, c2.y + 92.0, cw - 48.0, 20.0);

        l.video = if self.fullscreen { rect(0.0, 0.0, w, h) } else { rect(MARGIN, BAR_Y + BAR_H + 10.0, w - MARGIN * 2.0, h - (BAR_Y + BAR_H + 10.0) - MARGIN) };

        let px = ((w - PANEL_W) / 2.0).round();
        let py = ((h - PANEL_H) / 2.0).round();
        l.panel = rect(px, py, PANEL_W, PANEL_H);
        l.p_title = rect(px + 28.0, py + 22.0, 240.0, 32.0);
        l.p_close = rect(px + PANEL_W - 28.0 - 34.0, py + 20.0, 34.0, 34.0);
        l.p_l_quality = rect(px + 28.0, py + 80.0, 110.0, 40.0);
        l.p_quality = rect(px + 150.0, py + 80.0, PANEL_W - 150.0 - 28.0, 40.0);
        l.p_l_view = rect(px + 28.0, py + 140.0, 110.0, 40.0);
        l.p_view = rect(px + 150.0, py + 140.0, PANEL_W - 150.0 - 28.0, 40.0);
        l.p_l_fps = rect(px + 28.0, py + 200.0, 110.0, 40.0);
        l.p_fps = rect(px + 150.0, py + 200.0, PANEL_W - 150.0 - 28.0, 40.0);
        l.p_auto_label = rect(px + 28.0, py + 258.0, 240.0, 30.0);
        l.p_auto = rect(px + PANEL_W - 28.0 - 52.0, py + 258.0, 52.0, 30.0);
        l.p_note = rect(px + 28.0, py + 318.0, PANEL_W - 56.0, 44.0);
        l.p_cancel = rect(px + PANEL_W - 28.0 - 100.0 - 10.0 - 100.0, py + PANEL_H - 28.0 - 40.0, 100.0, 40.0);
        l.p_save = rect(px + PANEL_W - 28.0 - 100.0, py + PANEL_H - 28.0 - 40.0, 100.0, 40.0);
        l
    }

    fn place_island(&self, g: &Glass, r: Rect, radius: f32, spring: Option<crate::motion::Spring>) -> Result<()> {
        let s = self.scale;
        g.move_to(Shape { rect: rect(r.x * s, r.y * s, r.w * s, r.h * s), radius: radius * s }, spring)?;
        g.place_content(r.x * s, r.y * s, r.w * s, r.h * s)
    }

    fn relayout(&mut self, spring: bool) -> Result<()> {
        let l = self.compute_layout();
        self.layout = l;
        let s = self.scale;
        let pal = self.pal.clone();
        let on = spring.then(|| self.motion.panel()).flatten();
        let show_onboard = self.view == View::Onboarding && !self.fullscreen;
        let show_video = self.view == View::Video;

        self.place_island(&self.bar_left, l.bar_left, BAR_H / 2.0, on)?;
        self.place_island(&self.bar_right, l.bar_right, BAR_H / 2.0, on)?;
        self.place_island(&self.card1, l.card1, CARD_RADIUS, on)?;
        self.place_island(&self.card2, l.card2, CARD_RADIUS, on)?;
        self.place_island(&self.panel, l.panel, 28.0, on)?;

        if self.fullscreen {
            self.bar_left.hide()?;
            self.bar_right.hide()?;
        } else {
            self.bar_left.show()?;
            self.bar_right.show()?;
        }
        if show_onboard {
            self.card1.show()?;
            self.card2.show()?;
        } else {
            self.card1.hide()?;
            self.card2.hide()?;
        }
        if self.settings_open {
            self.panel.show()?;
            self.scrim.SetIsVisible(true)?;
            let _ = fade(&self.scrim, None, 1.0, self.motion.popover(), Duration::ZERO);
        } else if !self.panel.leaving() {
            self.panel.hide()?;
            self.scrim.SetIsVisible(false)?;
        }

        // base layers
        self.paint_bar_left(&l, &pal)?;
        self.paint_bar_right(&l, &pal)?;
        self.paint_onboard(&l, &pal)?;
        self.paint_card1(&l, &pal)?;
        self.paint_card2(&l, &pal)?;
        self.paint_panel(&l, &pal)?;
        self.paint_video(&l, &pal)?;

        // widgets
        self.marquee.place(l.progress, s, &pal)?;
        let bl = l.bar_left;
        self.status_pill.place(l.status.x - bl.x, l.status.y - bl.y, l.status.h, s, &pal)?;
        let br = l.bar_right;
        self.btn_rescan.place(rel(l.btn_rescan, br), s, &pal)?;
        self.btn_fullscreen.place(rel(l.btn_fullscreen, br), s, &pal)?;
        self.btn_settings.place(rel(l.btn_settings, br), s, &pal)?;
        self.btn_min.place(rel(l.btn_min, br), s, &pal)?;
        self.btn_max.place(rel(l.btn_max, br), s, &pal)?;
        self.btn_close.place(rel(l.btn_close, br), s, &pal)?;
        let c1 = l.card1;
        self.field_code.place(rel(l.c1_code, c1), s, &pal)?;
        self.field_addr.place(rel(l.c1_addr, c1), s, &pal)?;
        self.btn_pair.place(rel(l.c1_pair, c1), s, &pal)?;
        let pn = l.panel;
        self.btn_close_settings.place(rel(l.p_close, pn), s, &pal)?;
        self.seg_quality.place(rel(l.p_quality, pn), s, &pal, self.motion)?;
        self.seg_view.place(rel(l.p_view, pn), s, &pal, self.motion)?;
        self.seg_fps.place(rel(l.p_fps, pn), s, &pal, self.motion)?;
        self.toggle_auto.place(rel(l.p_auto, pn), s, &pal, self.motion)?;
        self.btn_cancel.place(rel(l.p_cancel, pn), s, &pal)?;
        self.btn_save.place(rel(l.p_save, pn), s, &pal)?;

        // visibility
        let onboard_vis = show_onboard;
        self.onboard_layer.visual.SetIsVisible(onboard_vis)?;
        self.marquee.show(onboard_vis && self.status_kind == StatusKind::Searching)?;
        self.video_layer.visual.SetIsVisible(show_video)?;
        self.field_code.show(onboard_vis)?;
        self.field_addr.show(onboard_vis)?;
        self.btn_pair.show(onboard_vis)?;
        let panel_vis = self.settings_open;
        self.btn_save.show(panel_vis)?;
        self.btn_cancel.show(panel_vis)?;
        self.btn_close_settings.show(panel_vis)?;
        self.seg_quality.show(panel_vis)?;
        self.seg_view.show(panel_vis)?;
        self.seg_fps.show(panel_vis)?;
        self.toggle_auto.show(panel_vis)?;
        self.btn_rescan.show(!self.fullscreen)?;
        self.btn_fullscreen.show(!self.fullscreen)?;
        self.btn_settings.show(!self.fullscreen)?;
        self.btn_min.show(!self.fullscreen)?;
        self.btn_max.show(!self.fullscreen)?;
        self.btn_close.show(!self.fullscreen)?;
        self.status_pill.show(!self.fullscreen)?;

        self.rebuild_hits(&l);
        self.launcher.set_visible(!(self.settings_open || self.panel.leaving()));
        self.update_video_position();
        Ok(())
    }

    fn rebuild_hits(&mut self, l: &Layout) {
        let mut hits: Vec<(Hit, Rect)> = Vec::new();
        if self.settings_open {
            hits.push((Hit::Scrim, rect(0.0, 0.0, self.size.0, self.size.1)));
            hits.push((Hit::CloseSettings, l.p_close));
            hits.push((Hit::Quality(0), self.seg_quality_abs(l, 0)));
            hits.push((Hit::Quality(1), self.seg_quality_abs(l, 1)));
            hits.push((Hit::Quality(2), self.seg_quality_abs(l, 2)));
            hits.push((Hit::ViewMode(0), self.seg_view_abs(l, 0)));
            hits.push((Hit::ViewMode(1), self.seg_view_abs(l, 1)));
            hits.push((Hit::ViewMode(2), self.seg_view_abs(l, 2)));
            hits.push((Hit::Fps(0), self.seg_fps_abs(l, 0)));
            hits.push((Hit::Fps(1), self.seg_fps_abs(l, 1)));
            hits.push((Hit::AutoStart, l.p_auto));
            hits.push((Hit::Cancel, l.p_cancel));
            hits.push((Hit::Save, l.p_save));
        } else {
            if !self.fullscreen {
                hits.push((Hit::Rescan, l.btn_rescan));
                hits.push((Hit::Fullscreen, l.btn_fullscreen));
                hits.push((Hit::Settings, l.btn_settings));
                hits.push((Hit::Min, l.btn_min));
                hits.push((Hit::Max, l.btn_max));
                hits.push((Hit::Close, l.btn_close));
            }
            if self.view == View::Onboarding && !self.fullscreen {
                hits.push((Hit::PairCode, l.c1_code));
                hits.push((Hit::PairAddr, l.c1_addr));
                hits.push((Hit::Pair, l.c1_pair));
            }
        }
        HITS.with(|h| *h.borrow_mut() = hits);
    }

    fn seg_quality_abs(&self, l: &Layout, i: usize) -> Rect {
        self.seg_option_abs(l.p_quality, 3, i)
    }
    fn seg_view_abs(&self, l: &Layout, i: usize) -> Rect {
        self.seg_option_abs(l.p_view, 3, i)
    }
    fn seg_fps_abs(&self, l: &Layout, i: usize) -> Rect {
        self.seg_option_abs(l.p_fps, 2, i)
    }
    fn seg_option_abs(&self, r: Rect, n: usize, i: usize) -> Rect {
        let pad = 4.0;
        let w = (r.w - pad * 2.0) / n as f32;
        rect(r.x + pad + i as f32 * w, r.y + pad, w, r.h - pad * 2.0)
    }

    fn paint_bar_left(&self, l: &Layout, pal: &Palette) -> Result<()> {
        let r = l.bar_left;
        let logo = rel(l.logo, r);
        let title = rel(l.title, r);
        let title_text = "Quest 3 投屏".to_string();
        self.bar_left_layer.paint(r.w, r.h, self.scale, |p| {
            let lr = logo;
            p.fill_gradient(lr, 11.0, &[(0.0, pal.accent.lighten(0.28)), (1.0, pal.accent)], false);
            let pen = Color::rgba(255, 255, 255, 0.95);
            let screen = rect(lr.x + lr.w * 0.25, lr.y + lr.h * 0.28, lr.w * 0.50, lr.h * 0.34);
            p.stroke(screen, 3.0, 2.2, pen);
            p.line(lr.cx(), lr.y + lr.h * 0.62, lr.cx(), lr.y + lr.h * 0.74, 2.2, pen);
            p.line(lr.x + lr.w * 0.36, lr.y + lr.h * 0.74, lr.x + lr.w * 0.64, lr.y + lr.h * 0.74, 2.2, pen);
            p.text(&title_text, title, TextStyle::new(15.0, 600, pal.text));
        })
    }

    fn paint_bar_right(&self, l: &Layout, pal: &Palette) -> Result<()> {
        let r = l.bar_right;
        let sep = l.sep_x - r.x;
        self.bar_right_layer.paint(r.w, r.h, self.scale, |p| {
            p.line(sep, 16.0, sep, r.h - 16.0, 1.0, pal.card_rim.fade(0.55));
        })
    }

    fn paint_onboard(&self, l: &Layout, pal: &Palette) -> Result<()> {
        let (w, h) = self.size;
        let headline = l.headline;
        let sub = l.sub;
        let search = l.search;
        let log = l.log;
        let card1 = l.card1;
        let card2 = l.card2;
        let search_text = self.search_text.clone();
        let log_text = self.log_text.clone();
        let search_color = if self.status_kind == StatusKind::Searching { pal.accent } else { pal.muted };
        let show_progress = self.status_kind == StatusKind::Searching;
        self.onboard_layer.paint(w, h, self.scale, |p| {
            p.text("把 Quest 3 投到这台电脑", headline, TextStyle::new(26.0, 700, pal.text));
            p.text("头显和电脑连同一个 WiFi。第一次按下面步骤配对，之后打开软件会自动连接。", sub, TextStyle::new(13.0, 400, pal.muted));
            p.text(&search_text, search, TextStyle::new(13.0, 500, search_color));
            let dy = (card1.bottom() + card2.y) / 2.0;
            let mid = w / 2.0;
            p.line(card1.x, dy, mid - 38.0, dy, 1.0, pal.card_rim.fade(0.7));
            p.line(mid + 38.0, dy, card1.right(), dy, 1.0, pal.card_rim.fade(0.7));
            p.text("或者", rect(mid - 38.0, dy - 10.0, 76.0, 20.0), TextStyle::new(12.0, 400, pal.muted).align(Align::Center));
            if !log_text.is_empty() {
                p.text(&log_text, log, TextStyle::new(11.0, 400, pal.faint));
            }
            p.text(&format!("v{}", crate::VERSION), rect(w - 120.0, h - 34.0, 100.0, 18.0), TextStyle::new(11.0, 500, pal.faint).align(Align::Right));
            let _ = show_progress;
        })
    }

    fn paint_card1(&self, l: &Layout, pal: &Palette) -> Result<()> {
        let r = l.card1;
        let badge = rel(l.c1_badge, r);
        let title = rel(l.c1_title, r);
        let steps: Vec<Rect> = (0..3).map(|i| rel(l.c1_steps[i], r)).collect();
        let note = rel(l.c1_note, r);
        let code_label = rel(l.c1_code_label, r);
        let addr_label = rel(l.c1_addr_label, r);
        let hint = rel(l.c1_hint, r);
        let pair_hint = self.pair_hint.clone();
        let step_texts = [
            "1. 戴上头显：设置 → 系统 → 开发者 → 无线调试（有的版本叫“开发者选项”）",
            "2. 打开“使用无线调试”，点“使用配对码配对设备”",
            "3. 头显会显示 6 位配对码，填到下面",
        ];
        let note_text = "看不到“开发者”或“无线调试”？说明开发者模式还没开：手机上的 Meta Horizon App（不是头显里的）→ 设备 → 头显设置 → 开发者模式 → 打开。已经能用 USB 调试的话，说明已经开好了。";
        self.card1_layer.paint(r.w, r.h, self.scale, |p| {
            p.fill(badge, 12.0, pal.accent_soft);
            p.text("1", badge, TextStyle::new(15.0, 700, pal.accent).align(Align::Center));
            p.text("在头显里打开无线调试", title, TextStyle::new(16.0, 600, pal.text));
            for (i, t) in step_texts.iter().enumerate() {
                p.text(t, steps[i], TextStyle::new(13.0, 400, pal.text));
            }
            let box_fill = if pal.dark { Color::rgba(255, 255, 255, 0.05) } else { Color::rgba(255, 255, 255, 0.5) };
            p.fill(note, 14.0, box_fill);
            p.stroke(note, 14.0, 1.0, pal.card_rim.fade(0.5));
            p.text(note_text, rect(note.x + 14.0, note.y + 8.0, note.w - 28.0, note.h - 16.0), TextStyle::new(12.0, 400, pal.muted).wrap());
            p.text("配对码", code_label, TextStyle::new(13.0, 400, pal.text));
            p.text("地址", addr_label, TextStyle::new(13.0, 400, pal.text));
            p.text(&pair_hint, hint, TextStyle::new(12.0, 400, pal.muted));
        })
    }

    fn paint_card2(&self, l: &Layout, pal: &Palette) -> Result<()> {
        let r = l.card2;
        let badge = rel(l.c2_badge, r);
        let title = rel(l.c2_title, r);
        let text = rel(l.c2_text, r);
        let usb = rel(l.c2_usb, r);
        let usb_hint = self.usb_hint.clone();
        self.card2_layer.paint(r.w, r.h, self.scale, |p| {
            p.fill(badge, 12.0, pal.accent_soft);
            p.text("2", badge, TextStyle::new(15.0, 700, pal.accent).align(Align::Center));
            p.text("用数据线一次性开启（更省事）", title, TextStyle::new(16.0, 600, pal.text));
            p.text("插上 USB 线 → 头显里点“允许 USB 调试” → 软件会自动开启无线调试并连接，之后拔掉线即可。", text, TextStyle::new(13.0, 400, pal.text));
            p.text(&usb_hint, usb, TextStyle::new(12.0, 400, pal.muted));
        })
    }

    fn paint_panel(&self, l: &Layout, pal: &Palette) -> Result<()> {
        let r = l.panel;
        let title = rel(l.p_title, r);
        let lq = rel(l.p_l_quality, r);
        let lv = rel(l.p_l_view, r);
        let lf = rel(l.p_l_fps, r);
        let la = rel(l.p_auto_label, r);
        let note = rel(l.p_note, r);
        self.panel_layer.paint(r.w, r.h, self.scale, |p| {
            p.text("设置", title, TextStyle::new(20.0, 700, pal.text));
            p.text("画质", lq, TextStyle::new(13.0, 400, pal.text));
            p.text("画面", lv, TextStyle::new(13.0, 400, pal.text));
            p.text("帧率", lf, TextStyle::new(13.0, 400, pal.text));
            p.text("开机自动启动", la, TextStyle::new(13.0, 400, pal.text));
            p.text("画面裁剪会自动适配 Quest 3 / Quest 3S。\n如果画面卡顿，可以降低画质或帧率。", note, TextStyle::new(12.0, 400, pal.muted).wrap());
            p.text(&format!("QuestMirror v{}", crate::VERSION), rect(28.0, r.h - 28.0 - 40.0 + 12.0, 220.0, 18.0), TextStyle::new(11.0, 400, pal.faint));
        })
    }

    fn paint_video(&self, l: &Layout, pal: &Palette) -> Result<()> {
        let r = l.video;
        let radius = if self.fullscreen { 0.0 } else { 22.0 };
        let hint = if self.embed_timeout { "投屏窗口已单独打开（未能嵌入本窗口）" } else { "正在连接画面…" };
        let show_hint = !self.launcher.embedded();
        self.video_layer.visual.SetOffset(Vector3 { X: r.x * self.scale, Y: r.y * self.scale, Z: 0.0 })?;
        self.video_layer.paint(r.w, r.h, self.scale, |p| {
            let a = p.area();
            p.fill(a, radius, pal.video);
            if radius > 0.0 {
                p.stroke(a, radius, 1.0, pal.video_rim);
            }
            if show_hint {
                p.text(hint, a, TextStyle::new(16.0, 500, Color::rgb(156, 163, 175)).align(Align::Center));
            }
        })
    }

    fn update_video_position(&mut self) {
        if !self.mirroring {
            return;
        }
        let l = self.layout;
        let s = self.scale;
        let wr = window::window_rect(self.hwnd);
        let x = wr.left + (l.video.x * s).round() as i32;
        let y = wr.top + (l.video.y * s).round() as i32;
        let w = (l.video.w * s).round() as i32;
        let h = (l.video.h * s).round() as i32;
        self.launcher.position((x, y, w, h));
    }

    fn set_status(&mut self, text: &str, kind: StatusKind) {
        self.status_text = text.to_string();
        self.status_kind = kind;
        let color = self.status_color(kind);
        let w = 26.0 + self.measure(text, 12.5, 500) + 14.0;
        self.status_pill.width = w;
        let _ = self.status_pill.set(text, color, &self.pal, self.scale);
    }

    fn log(&mut self, message: &str) {
        log_line(message);
        let short: String = if message.chars().count() > 110 { message.chars().take(110).collect::<String>() + "…" } else { message.to_string() };
        self.log_text = short;
        let l = self.layout;
        let pal = self.pal.clone();
        let log_text = self.log_text.clone();
        let _ = self.onboard_layer.paint(self.size.0, self.size.1, self.scale, |p| {
            let _ = &pal;
            p.text(&log_text, l.log, TextStyle::new(11.0, 400, pal.faint));
        });
    }

    fn start_search(&mut self) {
        self.gen = self.gen.wrapping_add(1);
        let gen = self.gen;
        self.cancel.store(true, Ordering::Relaxed);
        let cancel = Arc::new(AtomicBool::new(false));
        self.cancel = cancel.clone();
        self.watch_busy = false;
        self.pairing_busy = false;
        self.usb_busy = false;
        self.mirroring = false;
        self.embed_timeout = false;
        self.launcher.stop();
        self.view = View::Onboarding;
        self.focus = None;
        self.last_pairing_endpoint.clear();
        self.search_text = "正在查找 Quest 3…".into();
        self.pair_hint = "等待头显显示配对码…".into();
        self.usb_hint = "等待 USB 连接…".into();
        self.log_text.clear();
        self.set_status("正在查找设备…", StatusKind::Searching);
        let _ = self.relayout(true);
        let tx = self.tx.clone();
        let wake = self.hwnd.0 as isize;
        let cfg = self.cfg.clone();
        std::thread::spawn(move || {
            let progress = |text: &str| {
                let _ = tx.send(Msg::SearchProgress(gen, text.to_string()));
                window::wake(wake);
            };
            let result = discovery::find(&cfg, &progress, &cancel);
            let _ = tx.send(Msg::SearchDone(gen, result));
            window::wake(wake);
        });
    }

    fn start_mirror(&mut self, result: DiscoveryResult) {
        if self.closing {
            return;
        }
        self.gen = self.gen.wrapping_add(1);
        let gen = self.gen;
        self.current = Some(result.clone());
        self.cfg.last_ip = result.ip.clone();
        self.cfg.save();
        self.view = View::Video;
        self.mirroring = true;
        self.embed_timeout = false;
        self.focus = None;
        self.set_status(&format!("已连接：{} ({})", result.model, result.ip), StatusKind::Connected);
        self.log(&format!("启动投屏：{} / {}", result.serial, result.model));
        let _ = self.relayout(true);
        let tx = self.tx.clone();
        let wake = self.hwnd.0 as isize;
        let serial = result.serial.clone();
        let model = result.model.clone();
        let cfg = self.cfg.clone();
        std::thread::spawn(move || {
            let _ = adb::run(&["-s", &serial, "shell", "setprop debug.oculus.guardian_pause 0"], 5000);
            let _ = tx.send(Msg::LaunchScrcpy(gen, serial, model, cfg));
            window::wake(wake);
        });
    }

    fn launch_scrcpy(&mut self, gen: u64, serial: String, model: String, cfg: AppConfig) {
        if gen != self.gen || !self.mirroring || self.closing {
            return;
        }
        match self.launcher.start(&serial, &model, &cfg) {
            Ok(()) => self.update_video_position(),
            Err(e) => {
                self.mirroring = false;
                self.view = View::Onboarding;
                self.set_status("启动失败", StatusKind::Error);
                self.search_text = format!("启动投屏失败：{}", e);
                self.log(&format!("启动 scrcpy 失败：{}", e));
                let _ = self.relayout(true);
                self.watch_last = Instant::now();
            }
        }
    }

    fn on_scrcpy_exited(&mut self) {
        if !self.mirroring {
            return;
        }
        self.mirroring = false;
        let _ = self.launcher.stop();
        let gen = self.gen;
        if self.fullscreen {
            self.toggle_fullscreen();
        }
        self.view = View::Onboarding;
        self.set_status("画面已断开，正在重连…", StatusKind::Waiting);
        self.search_text = "画面已断开，正在重新连接…".into();
        let _ = self.relayout(true);
        let tx = self.tx.clone();
        let wake = self.hwnd.0 as isize;
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(1500));
            let _ = tx.send(Msg::SearchAgain(gen));
            window::wake(wake);
        });
    }

    fn start_pair(&mut self) {
        if self.pairing_busy {
            return;
        }
        let code = self.field_code.text.trim().to_string();
        if code.len() != 6 || !code.chars().all(|c| c.is_ascii_digit()) {
            self.pair_hint = "请输入头显上显示的 6 位配对码。".into();
            self.focus = Some(Field::Code);
            let _ = self.field_code.set_focus(true, &self.pal);
            let _ = self.field_addr.set_focus(false, &self.pal);
            let _ = self.relayout(false);
            return;
        }
        let addr = self.field_addr.text.trim().to_string();
        let mut endpoint = self.last_pairing_endpoint.clone();
        if !addr.is_empty() {
            if !addr.contains(':') {
                self.pair_hint = "地址格式应为 IP:端口，例如 192.168.1.50:37123".into();
                let _ = self.relayout(false);
                return;
            }
            endpoint = addr;
        }
        if endpoint.is_empty() {
            self.pair_hint = "还没发现配对服务：请确认头显上已打开“使用配对码配对设备”页面，或在地址栏填写头显显示的 IP:端口。".into();
            let _ = self.relayout(false);
            return;
        }
        self.pairing_busy = true;
        self.pair_hint = "正在配对…".into();
        let _ = self.btn_pair.set_enabled(false, &self.pal);
        let _ = self.relayout(false);
        let gen = self.gen;
        let cancel = self.cancel.clone();
        let tx = self.tx.clone();
        let wake = self.hwnd.0 as isize;
        std::thread::spawn(move || {
            let progress = |text: &str| {
                let _ = tx.send(Msg::PairProgress(gen, text.to_string()));
                window::wake(wake);
            };
            let result = discovery::pair_and_connect(&endpoint, &code, None, &progress, &cancel);
            let _ = tx.send(Msg::PairDone(gen, result));
            window::wake(wake);
        });
    }

    fn watch_tick(&mut self) {
        if self.closing || self.watch_busy || self.mirroring || self.pairing_busy || self.usb_busy || self.settings_open || self.view != View::Onboarding {
            return;
        }
        self.watch_busy = true;
        let gen = self.gen;
        let cancel = self.cancel.clone();
        let tx = self.tx.clone();
        let wake = self.hwnd.0 as isize;
        let manual = self.field_addr.text.trim().to_string();
        std::thread::spawn(move || {
            let services = adb::mdns();
            if let Some(p) = services.iter().find(|s| s.kind.contains("_adb-tls-pairing")) {
                let _ = tx.send(Msg::WatchPairing(gen, format!("{}:{}", p.host, p.port)));
                window::wake(wake);
            }
            if let Some(c) = services.iter().find(|s| s.kind.contains("_adb-tls-connect")) {
                let host_port = format!("{}:{}", c.host, c.port);
                if adb::connect(&host_port) {
                    if let Some(model) = adb::verify_quest(&host_port) {
                        let _ = tx.send(Msg::WatchConnect(gen, DiscoveryResult { serial: host_port, model, ip: c.host.clone(), via_usb: false }));
                        let _ = tx.send(Msg::WatchDone(gen));
                        window::wake(wake);
                        return;
                    }
                }
            }
            if manual.contains(':') && adb::connect(&manual) {
                if let Some(model) = adb::verify_quest(&manual) {
                    let ip = manual.split(':').next().unwrap_or("").to_string();
                    let _ = tx.send(Msg::WatchConnect(gen, DiscoveryResult { serial: manual.clone(), model, ip, via_usb: false }));
                    let _ = tx.send(Msg::WatchDone(gen));
                    window::wake(wake);
                    return;
                }
            }
            let devices = adb::devices();
            if let Some(usb) = devices.iter().find(|d| !d.serial.contains(':') && d.state == "device") {
                let model = if usb.model.is_empty() { adb::model(&usb.serial) } else { usb.model.clone() };
                if adb::is_quest_model(&model) {
                    let _ = tx.send(Msg::WatchUsbHint(gen, "检测到 USB 连接的 Quest，正在开启无线调试…".into()));
                    window::wake(wake);
                    adb::tcpip(&usb.serial, 5555);
                    let ip = adb::wifi_ip(&usb.serial);
                    if !ip.is_empty() {
                        let _ = tx.send(Msg::WatchUsbHint(gen, format!("正在通过 WiFi 连接 {}…（头显里如弹出“允许无线调试”，请点允许）", ip)));
                        window::wake(wake);
                        let host_port = format!("{}:5555", ip);
                        for _ in 0..6 {
                            if cancel.load(Ordering::Relaxed) {
                                break;
                            }
                            if adb::connect(&host_port) {
                                if let Some(wm) = adb::verify_quest(&host_port) {
                                    let _ = tx.send(Msg::WatchConnect(gen, DiscoveryResult { serial: host_port, model: wm, ip: ip.clone(), via_usb: false }));
                                    let _ = tx.send(Msg::WatchDone(gen));
                                    window::wake(wake);
                                    return;
                                }
                            }
                            std::thread::sleep(Duration::from_millis(1000));
                        }
                    }
                    let _ = tx.send(Msg::WatchUsbResult(gen, Some(DiscoveryResult { serial: usb.serial.clone(), model, ip, via_usb: true })));
                }
            } else if devices.iter().any(|d| d.state == "unauthorized") {
                let _ = tx.send(Msg::WatchUsbHint(gen, "请在头显里点“允许 USB 调试”。".into()));
            }
            let _ = tx.send(Msg::WatchDone(gen));
            window::wake(wake);
        });
    }

    fn open_settings(&mut self) {
        self.draft = Draft::from_cfg(&self.cfg);
        self.settings_open = true;
        self.focus = None;
        let _ = self.field_code.set_focus(false, &self.pal);
        let _ = self.field_addr.set_focus(false, &self.pal);
        let _ = self.seg_quality.select(quality_index(&self.draft.quality), &self.pal, self.motion);
        let _ = self.seg_view.select(view_index(&self.draft.view_mode), &self.pal, self.motion);
        let _ = self.seg_fps.select(if self.draft.fps == 30 { 0 } else { 1 }, &self.pal, self.motion);
        let _ = self.toggle_auto.set_on(self.draft.auto_start, &self.pal, self.motion);
        let _ = self.relayout(true);
        let l = self.layout;
        let s = self.scale;
        let _ = self.panel.pop_in((l.panel.cx() * s, l.panel.cy() * s), self.motion.popover());
    }

    fn close_settings(&mut self, save: bool) {
        if !self.settings_open {
            return;
        }
        self.settings_open = false;
        if save {
            self.cfg.quality = self.draft.quality.clone();
            self.cfg.view_mode = self.draft.view_mode.clone();
            self.cfg.fps = self.draft.fps;
            self.cfg.auto_start = self.draft.auto_start;
            self.cfg.save();
            AppConfig::apply_auto_start(self.cfg.auto_start);
            self.log("设置已保存。");
        }
        let _ = self.panel.pop_out(self.motion.popover());
        let _ = fade(&self.scrim, None, 0.0, self.motion.popover(), Duration::ZERO);
        let _ = self.relayout(false);
        if save && self.mirroring {
            if let Some(result) = self.current.clone() {
                self.mirroring = false;
                let _ = self.launcher.stop();
                self.gen = self.gen.wrapping_add(1);
                let gen = self.gen;
                let tx = self.tx.clone();
                let wake = self.hwnd.0 as isize;
                let cfg = self.cfg.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(300));
                    let _ = tx.send(Msg::LaunchScrcpy(gen, result.serial, result.model, cfg));
                    window::wake(wake);
                });
            }
        }
    }

    fn toggle_fullscreen(&mut self) {
        if !self.fullscreen && self.view != View::Video {
            return;
        }
        if !self.fullscreen {
            let wr = window::window_rect(self.hwnd);
            self.saved_rect = Some((wr.left, wr.top, wr.right - wr.left, wr.bottom - wr.top));
            self.saved_maximized = window::is_maximized(self.hwnd);
            self.fullscreen = true;
            window::set_fullscreen(true);
            let mon = window::monitor_rect(self.hwnd);
            window::set_window_rect(self.hwnd, mon.left, mon.top, mon.right - mon.left, mon.bottom - mon.top);
        } else {
            self.fullscreen = false;
            window::set_fullscreen(false);
            if self.saved_maximized {
                window::set_window_rect(self.hwnd, 0, 0, 0, 0);
                unsafe {
                    let _ = ShowWindow(self.hwnd, SW_MAXIMIZE);
                }
            } else if let Some((x, y, w, h)) = self.saved_rect {
                window::set_window_rect(self.hwnd, x, y, w, h);
            }
        }
        let _ = self.relayout(false);
    }

    fn activate(&mut self, hit: Hit) {
        match hit {
            Hit::Rescan => self.start_search(),
            Hit::Fullscreen => self.toggle_fullscreen(),
            Hit::Settings => self.open_settings(),
            Hit::Min => window::minimize(self.hwnd),
            Hit::Max => {
                window::toggle_maximize(self.hwnd);
                let _ = self.relayout(false);
            }
            Hit::Close => self.request_close(),
            Hit::PairCode => {
                self.focus = Some(Field::Code);
                let _ = self.field_code.set_focus(true, &self.pal);
                let _ = self.field_addr.set_focus(false, &self.pal);
            }
            Hit::PairAddr => {
                self.focus = Some(Field::Addr);
                let _ = self.field_code.set_focus(false, &self.pal);
                let _ = self.field_addr.set_focus(true, &self.pal);
            }
            Hit::Pair => self.start_pair(),
            Hit::Scrim => self.close_settings(false),
            Hit::CloseSettings | Hit::Cancel => self.close_settings(false),
            Hit::Save => self.close_settings(true),
            Hit::Quality(i) => {
                self.draft.quality = quality_value(i).into();
                let _ = self.seg_quality.select(i, &self.pal, self.motion);
            }
            Hit::ViewMode(i) => {
                self.draft.view_mode = view_value(i).into();
                let _ = self.seg_view.select(i, &self.pal, self.motion);
            }
            Hit::Fps(i) => {
                self.draft.fps = if i == 0 { 30 } else { 60 };
                let _ = self.seg_fps.select(i, &self.pal, self.motion);
            }
            Hit::AutoStart => {
                self.draft.auto_start = !self.draft.auto_start;
                let on = self.draft.auto_start;
                let _ = self.toggle_auto.set_on(on, &self.pal, self.motion);
            }
        }
    }

    fn request_close(&mut self) {
        if self.closing {
            return;
        }
        self.closing = true;
        self.cancel.store(true, Ordering::Relaxed);
        let _ = self.launcher.stop();
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }

    fn hit_at(&self, x: f32, y: f32) -> Option<Hit> {
        HITS.with(|h| h.borrow().iter().rev().find(|(_, r)| r.contains(x, y)).map(|(id, _)| *id))
    }

    fn set_hover(&mut self, hit: Option<Hit>) {
        if self.hover == hit {
            return;
        }
        self.hover = hit;
        let pal = self.pal.clone();
        let m = self.motion;
        let _ = self.btn_rescan.set_hover(hit == Some(Hit::Rescan), &pal, m);
        let _ = self.btn_fullscreen.set_hover(hit == Some(Hit::Fullscreen), &pal, m);
        let _ = self.btn_settings.set_hover(hit == Some(Hit::Settings), &pal, m);
        let _ = self.btn_min.set_hover(hit == Some(Hit::Min), &pal, m);
        let _ = self.btn_max.set_hover(hit == Some(Hit::Max), &pal, m);
        let _ = self.btn_close.set_hover(hit == Some(Hit::Close), &pal, m);
        let _ = self.btn_pair.set_hover(hit == Some(Hit::Pair), &pal, m);
        let _ = self.btn_save.set_hover(hit == Some(Hit::Save), &pal, m);
        let _ = self.btn_cancel.set_hover(hit == Some(Hit::Cancel), &pal, m);
        let _ = self.btn_close_settings.set_hover(hit == Some(Hit::CloseSettings), &pal, m);
        let _ = self.field_code.set_hover(hit == Some(Hit::PairCode), &pal);
        let _ = self.field_addr.set_hover(hit == Some(Hit::PairAddr), &pal);
        let _ = self.seg_quality.set_hover(match hit { Some(Hit::Quality(i)) => Some(i), _ => None }, &pal);
        let _ = self.seg_view.set_hover(match hit { Some(Hit::ViewMode(i)) => Some(i), _ => None }, &pal);
        let _ = self.seg_fps.set_hover(match hit { Some(Hit::Fps(i)) => Some(i), _ => None }, &pal);
        let _ = self.toggle_auto.set_hover(hit == Some(Hit::AutoStart), &pal);
        let cursor = match hit {
            Some(Hit::PairCode) | Some(Hit::PairAddr) => CursorKind::IBeam,
            Some(_) => CursorKind::Hand,
            None => CursorKind::Arrow,
        };
        window::set_cursor(cursor);
    }

    fn set_pressed(&mut self, hit: Option<Hit>) {
        if self.pressed == hit {
            return;
        }
        self.pressed = hit;
        let pal = self.pal.clone();
        let m = self.motion;
        let _ = self.btn_rescan.set_pressed(hit == Some(Hit::Rescan), &pal, m);
        let _ = self.btn_fullscreen.set_pressed(hit == Some(Hit::Fullscreen), &pal, m);
        let _ = self.btn_settings.set_pressed(hit == Some(Hit::Settings), &pal, m);
        let _ = self.btn_min.set_pressed(hit == Some(Hit::Min), &pal, m);
        let _ = self.btn_max.set_pressed(hit == Some(Hit::Max), &pal, m);
        let _ = self.btn_close.set_pressed(hit == Some(Hit::Close), &pal, m);
        let _ = self.btn_pair.set_pressed(hit == Some(Hit::Pair), &pal, m);
        let _ = self.btn_save.set_pressed(hit == Some(Hit::Save), &pal, m);
        let _ = self.btn_cancel.set_pressed(hit == Some(Hit::Cancel), &pal, m);
        let _ = self.btn_close_settings.set_pressed(hit == Some(Hit::CloseSettings), &pal, m);
    }

    fn on_event(&mut self, ev: Ev) {
        match ev {
            Ev::Move(x, y) => {
                let (dx, dy) = (x as f32 / self.scale, y as f32 / self.scale);
                let hit = self.hit_at(dx, dy);
                self.set_hover(hit);
            }
            Ev::Leave => self.set_hover(None),
            Ev::Press(Button::Left, x, y) => {
                if x < 0 {
                    return;
                }
                let (dx, dy) = (x as f32 / self.scale, y as f32 / self.scale);
                let hit = self.hit_at(dx, dy);
                self.set_pressed(hit);
                if let Some(h) = hit {
                    match h {
                        Hit::PairCode => self.activate(h),
                        Hit::PairAddr => self.activate(h),
                        _ => {}
                    }
                } else {
                    self.blur_fields();
                }
            }
            Ev::Release(Button::Left, x, y) => {
                let pressed = self.pressed.take();
                self.set_pressed(None);
                if x < 0 {
                    return;
                }
                let (dx, dy) = (x as f32 / self.scale, y as f32 / self.scale);
                let hit = self.hit_at(dx, dy);
                if let (Some(p), Some(h)) = (pressed, hit) {
                    if p == h {
                        self.activate(h);
                    }
                }
            }
            Ev::Key(vk) => self.on_key(vk),
            Ev::Char(c) => self.on_char(c),
            Ev::Tick => self.on_tick(),
            Ev::Resize(w, h) => {
                self.size = (w as f32 / self.scale, h as f32 / self.scale);
                let _ = self.apply_theme();
                let _ = self.relayout(false);
            }
            Ev::MoveWindow => self.update_video_position(),
            Ev::Dpi(scale) => {
                self.scale = scale;
                window::set_scale(scale);
                let (cw, ch) = window::client_size(self.hwnd);
                self.size = (cw as f32 / scale, ch as f32 / scale);
                let _ = self.apply_theme();
                let _ = self.relayout(false);
            }
            Ev::Theme => {
                self.dark = system_dark();
                self.accent = system_accent();
                let _ = self.apply_theme();
                let _ = self.relayout(false);
            }
            Ev::Close => self.request_close(),
            Ev::Activate(_) | Ev::Wake | Ev::Wheel(_) | Ev::Press(Button::Right, _, _) | Ev::Release(Button::Right, _, _) => {}
        }
    }

    fn blur_fields(&mut self) {
        if self.focus.take().is_some() {
            let _ = self.field_code.set_focus(false, &self.pal);
            let _ = self.field_addr.set_focus(false, &self.pal);
        }
    }

    fn on_key(&mut self, vk: u16) {
        match vk {
            v if v == VK_F11.0 => self.toggle_fullscreen(),
            v if v == VK_ESCAPE.0 => {
                if self.settings_open {
                    self.close_settings(false);
                } else if self.fullscreen {
                    self.toggle_fullscreen();
                } else {
                    self.blur_fields();
                }
            }
            v if v == VK_RETURN.0 => {
                if self.focus.is_some() && self.view == View::Onboarding && !self.settings_open {
                    self.start_pair();
                }
            }
            v if v == VK_TAB.0 => {
                if self.view == View::Onboarding && !self.settings_open {
                    let next = if self.focus == Some(Field::Code) { Field::Addr } else { Field::Code };
                    self.focus = Some(next);
                    let _ = self.field_code.set_focus(next == Field::Code, &self.pal);
                    let _ = self.field_addr.set_focus(next == Field::Addr, &self.pal);
                }
            }
            v if v == VK_BACK.0 => {
                if let Some(f) = self.focus {
                    let pal = self.pal.clone();
                    let _ = match f {
                        Field::Code => self.field_code.backspace(&pal),
                        Field::Addr => self.field_addr.backspace(&pal),
                    };
                }
            }
            v if v == b'V' as u16 => {
                let ctrl = unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0;
                if ctrl {
                    if let Some(text) = clipboard_text() {
                        self.paste_text(&text);
                    }
                }
            }
            _ => {}
        }
    }

    fn paste_text(&mut self, text: &str) {
        let Some(f) = self.focus else { return };
        let pal = self.pal.clone();
        match f {
            Field::Code => {
                let digits: String = text.chars().filter(|c| c.is_ascii_digit()).take(6).collect();
                if !digits.is_empty() {
                    let _ = self.field_code.set_text(&digits, &pal);
                }
            }
            Field::Addr => {
                let clean: String = text.chars().filter(|c| c.is_ascii_graphic()).take(64).collect();
                if !clean.is_empty() {
                    let _ = self.field_addr.set_text(&clean, &pal);
                }
            }
        }
    }

    fn on_char(&mut self, c: char) {
        if self.settings_open {
            return;
        }
        let Some(f) = self.focus else { return };
        let pal = self.pal.clone();
        let _ = match f {
            Field::Code => self.field_code.push(c, &pal),
            Field::Addr => self.field_addr.push(c, &pal),
        };
    }

    fn on_tick(&mut self) {
        let now = Instant::now();
        if self.panel.leaving() {
            let _ = self.panel.tick(now);
            if !self.panel.leaving() {
                let _ = self.scrim.SetIsVisible(false);
                self.launcher.set_visible(true);
            }
        }
        if self.mirroring && now.duration_since(self.resize_last) > Duration::from_millis(500) {
            self.resize_last = now;
            self.update_video_position();
        }
        if now.duration_since(self.watch_last) > Duration::from_millis(2000) {
            self.watch_last = now;
            if self.view == View::Onboarding && !self.mirroring && !self.settings_open && self.status_kind == StatusKind::Waiting {
                self.watch_tick();
            }
        }
    }

    fn on_msg(&mut self, msg: Msg) {
        if self.closing {
            return;
        }
        match msg {
            Msg::SearchProgress(gen, text) => {
                if gen == self.gen {
                    self.search_text = text.clone();
                    self.log(&text);
                    let _ = self.relayout(false);
                }
            }
            Msg::SearchDone(gen, result) => {
                if gen != self.gen {
                    return;
                }
                if let Some(r) = result {
                    self.start_mirror(r);
                } else {
                    self.search_text = "没有自动找到头显。如果头显刚重启，无线调试会自动关闭——重新打开它，或插一次 USB 线即可：".into();
                    self.set_status("等待配对", StatusKind::Waiting);
                    self.watch_last = Instant::now();
                    let _ = self.relayout(false);
                }
            }
            Msg::PairProgress(gen, text) => {
                if gen == self.gen {
                    self.pair_hint = text;
                    let _ = self.relayout(false);
                }
            }
            Msg::PairDone(gen, result) => {
                if gen != self.gen {
                    return;
                }
                self.pairing_busy = false;
                let _ = self.btn_pair.set_enabled(true, &self.pal);
                match result {
                    Ok(r) => {
                        let pal = self.pal.clone();
                        let _ = self.field_code.set_text("", &pal);
                        self.start_mirror(r);
                    }
                    Err(e) => {
                        self.pair_hint = e.clone();
                        self.log(&format!("配对失败：{}", e));
                        let _ = self.relayout(false);
                    }
                }
            }
            Msg::WatchPairing(gen, endpoint) => {
                if msg::is_current(gen, self.gen) && endpoint != self.last_pairing_endpoint {
                    self.last_pairing_endpoint = endpoint.clone();
                    self.pair_hint = format!("已发现配对服务：{}。请填头显上的 6 位配对码。", endpoint);
                    let _ = self.relayout(false);
                }
            }
            Msg::WatchConnect(gen, result) => {
                if msg::is_current(gen, self.gen) && self.view == View::Onboarding && !self.mirroring && !self.settings_open {
                    self.start_mirror(result);
                }
            }
            Msg::WatchUsbHint(gen, text) => {
                if msg::is_current(gen, self.gen) {
                    self.usb_hint = text;
                    let _ = self.relayout(false);
                }
            }
            Msg::WatchUsbResult(gen, result) => {
                if msg::is_current(gen, self.gen) {
                    self.usb_busy = false;
                    if let Some(r) = result {
                        if self.view == View::Onboarding && !self.mirroring && !self.settings_open {
                            self.start_mirror(r);
                        }
                    }
                }
            }
            Msg::WatchDone(gen) => {
                if msg::is_current(gen, self.gen) {
                    self.watch_busy = false;
                }
            }
            Msg::ScrcpyLog(gen, text) => {
                if gen == self.launcher.generation() {
                    self.log(&text);
                }
            }
            Msg::ScrcpyExited(gen) => {
                if gen == self.launcher.generation() {
                    self.on_scrcpy_exited();
                }
            }
            Msg::EmbedFound(gen, hwnd) => {
                if gen != self.launcher.generation() || !self.mirroring {
                    return;
                }
                let l = self.layout;
                let s = self.scale;
                let wr = window::window_rect(self.hwnd);
                let x = wr.left + (l.video.x * s).round() as i32;
                let y = wr.top + (l.video.y * s).round() as i32;
                let w = (l.video.w * s).round() as i32;
                let h = (l.video.h * s).round() as i32;
                if self.launcher.attach(hwnd, self.hwnd.0 as isize, (x, y, w, h)) {
                    self.log(&format!("scrcpy 窗口已嵌入 {}", hwnd));
                    self.launcher.set_visible(!(self.settings_open || self.panel.leaving()));
                    let _ = self.paint_video(&l, &self.pal.clone());
                } else {
                    self.log("scrcpy 窗口无响应，跳过嵌入");
                }
            }
            Msg::EmbedTimeout(gen) => {
                if gen == self.launcher.generation() && self.mirroring && !self.launcher.embedded() {
                    self.embed_timeout = true;
                    let l = self.layout;
                    let pal = self.pal.clone();
                    let _ = self.paint_video(&l, &pal);
                }
            }
            Msg::LaunchScrcpy(gen, serial, model, cfg) => self.launch_scrcpy(gen, serial, model, cfg),
            Msg::SearchAgain(gen) => {
                if msg::is_current(gen, self.gen) && !self.mirroring {
                    self.start_search();
                }
            },
        }
    }

    pub fn pump(&mut self) {
        for ev in window::take_events() {
            self.on_event(ev);
        }
        while let Ok(msg) = self.rx.try_recv() {
            self.on_msg(msg);
        }
    }
}

fn clipboard_text() -> Option<String> {
    unsafe {
        if OpenClipboard(None).is_err() {
            return None;
        }
        let h = GetClipboardData(CF_UNICODETEXT.0 as u32);
        let out = match h {
            Ok(h) if !h.0.is_null() => {
                let p = GlobalLock(HGLOBAL(h.0)) as *const u16;
                if p.is_null() {
                    None
                } else {
                    let mut len = 0usize;
                    while *p.add(len) != 0 && len < 4096 {
                        len += 1;
                    }
                    let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, len));
                    let _ = GlobalUnlock(HGLOBAL(h.0));
                    Some(s)
                }
            }
            _ => None,
        };
        let _ = CloseClipboard();
        out
    }
}

pub fn run(demo_video: bool) -> Result<()> {
    let _queue = unsafe {
        let _ = RoInitialize(RO_INIT_SINGLETHREADED);
        CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })?
    };
    let dark = system_dark();
    let hwnd = window::create("Quest 3 投屏", 1180, 840, dark)?;
    window::set_hit(hit_test);
    let scale = window::dpi_scale(hwnd);
    window::set_min_size((980.0 * scale) as i32, (760.0 * scale) as i32);
    let gfx = Gfx::new()?;
    let (tx, rx) = channel::<Msg>();
    let mut app = App::new(hwnd, gfx, tx, rx, demo_video)?;
    window::run_loop(move || app.pump());
    Ok(())
}
