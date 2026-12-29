use crate::color::{Color, Palette};
use crate::gfx::{Gfx, Layer};
use crate::glass::{fade, go, scale as scale_anim, span, ui_color};
use crate::motion::Motion;
use crate::painter::{Align, TextStyle};
use crate::rect::{rect, Rect};
use std::rc::Rc;
use std::time::Duration;
use windows::core::*;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

fn v2(x: f32, y: f32) -> Vector2 {
    Vector2 { X: x, Y: y }
}
fn v3(x: f32, y: f32) -> Vector3 {
    Vector3 { X: x, Y: y, Z: 0.0 }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ButtonKind {
    Primary,
    Ghost,
    Icon,
}

pub struct PillButton {
    pub layer: Layer,
    pub rect: Rect,
    pub label: String,
    pub icon: Option<char>,
    pub kind: ButtonKind,
    pub hovered: bool,
    pub pressed: bool,
    pub enabled: bool,
    pub scale: f32,
}

impl PillButton {
    pub fn new(gfx: &Rc<Gfx>, kind: ButtonKind, label: &str, icon: Option<char>) -> Result<Self> {
        Ok(Self { layer: gfx.layer()?, rect: rect(0.0, 0.0, 10.0, 10.0), label: label.into(), icon, kind, hovered: false, pressed: false, enabled: true, scale: 1.0 })
    }
    pub fn attach(&self, parent: &ContainerVisual) -> Result<()> {
        parent.Children()?.InsertAtTop(&self.layer.visual)
    }
    pub fn place(&mut self, r: Rect, scale: f32, pal: &Palette) -> Result<()> {
        self.rect = r;
        self.scale = scale;
        self.layer.visual.SetOffset(v3(r.x * scale, r.y * scale))?;
        self.paint(pal, scale)
    }
    pub fn paint(&self, pal: &Palette, scale: f32) -> Result<()> {
        let r = self.rect;
        let kind = self.kind;
        let hovered = self.hovered;
        let pressed = self.pressed;
        let enabled = self.enabled;
        let label = self.label.clone();
        let icon = self.icon;
        self.layer.paint(r.w, r.h, scale, |p| {
            let radius = match kind {
                ButtonKind::Icon => r.h / 2.0,
                _ => r.h / 2.0,
            };
            let a = p.area();
            let (fill, border, text) = match kind {
                ButtonKind::Primary => {
                    let base = if !enabled { pal.primary.alpha(0.35) } else if pressed { pal.primary.darken(0.12) } else if hovered { pal.primary_hover } else { pal.primary };
                    (base, base, if enabled { pal.primary_text } else { pal.primary_text.alpha(0.6) })
                }
                ButtonKind::Ghost => {
                    let base = if !enabled { pal.ghost.alpha(0.5) } else if pressed { pal.ghost_hover } else if hovered { pal.ghost_hover } else { pal.ghost };
                    (base, pal.card_rim, if enabled { pal.text } else { pal.muted })
                }
                ButtonKind::Icon => {
                    let base = if pressed { pal.ghost_hover } else if hovered { pal.ghost_hover } else { Color { a: 0.0, ..pal.ghost } };
                    (base, Color { a: 0.0, ..pal.card_rim }, if enabled { pal.text } else { pal.muted })
                }
            };
            if fill.a > 0.0 {
                p.fill(a, radius, fill);
            }
            if border.a > 0.0 && kind != ButtonKind::Primary {
                p.stroke(a, radius, 1.0, border);
            }
            if let Some(g) = icon {
                if label.is_empty() {
                    p.icon(g, a, 13.0, text);
                } else {
                    let tw = p.measure(&label, 13.0, 600);
                    let total = 16.0 + 6.0 + tw;
                    let x0 = (a.w - total) / 2.0;
                    p.icon(g, rect(x0, 0.0, 16.0, a.h), 12.0, text);
                    p.text(&label, rect(x0 + 22.0, 0.0, tw + 4.0, a.h), TextStyle::new(13.0, 600, text));
                }
            } else {
                p.text(&label, a, TextStyle::new(13.0, 600, text).align(Align::Center));
            }
        })
    }
    fn animate_scale(&self, target: f32, motion: Motion) {
        let _ = self.layer.visual.SetCenterPoint(v3(self.rect.w * self.scale / 2.0, self.rect.h * self.scale / 2.0));
        let _ = scale_anim(&self.layer.visual, None, target, motion.feedback(), Duration::ZERO);
    }
    pub fn set_hover(&mut self, on: bool, pal: &Palette, motion: Motion) -> Result<()> {
        if self.hovered == on {
            return Ok(());
        }
        self.hovered = on;
        self.paint(pal, self.scale)?;
        let target = if self.pressed { 0.96 } else if on { 1.035 } else { 1.0 };
        self.animate_scale(target, motion);
        Ok(())
    }
    pub fn set_pressed(&mut self, on: bool, pal: &Palette, motion: Motion) -> Result<()> {
        if self.pressed == on {
            return Ok(());
        }
        self.pressed = on;
        self.paint(pal, self.scale)?;
        let target = if on { 0.955 } else if self.hovered { 1.035 } else { 1.0 };
        self.animate_scale(target, motion);
        Ok(())
    }
    pub fn set_enabled(&mut self, on: bool, pal: &Palette) -> Result<()> {
        if self.enabled == on {
            return Ok(());
        }
        self.enabled = on;
        self.paint(pal, self.scale)
    }
    pub fn show(&self, on: bool) -> Result<()> {
        self.layer.visual.SetIsVisible(on)
    }
}

pub struct TextField {
    pub layer: Layer,
    pub caret: SpriteVisual,
    caret_brush: CompositionColorBrush,
    pub rect: Rect,
    pub text: String,
    pub placeholder: String,
    pub focused: bool,
    pub hovered: bool,
    pub numeric: bool,
    pub max_len: usize,
    pub centered: bool,
    pub font_size: f32,
    pub bold: bool,
    pub scale: f32,
    measured: std::cell::Cell<f32>,
}

impl TextField {
    pub fn new(gfx: &Rc<Gfx>, placeholder: &str, numeric: bool, max_len: usize, centered: bool, font_size: f32, bold: bool) -> Result<Self> {
        let caret = gfx.compositor.CreateSpriteVisual()?;
        let caret_brush = gfx.compositor.CreateColorBrushWithColor(ui_color(Color::white()))?;
        caret.SetBrush(&caret_brush)?;
        caret.SetIsVisible(false)?;
        Ok(Self {
            layer: gfx.layer()?,
            caret,
            caret_brush,
            rect: rect(0.0, 0.0, 10.0, 10.0),
            text: String::new(),
            placeholder: placeholder.into(),
            focused: false,
            hovered: false,
            numeric,
            max_len,
            centered,
            font_size,
            bold,
            scale: 1.0,
            measured: std::cell::Cell::new(0.0),
        })
    }
    pub fn attach(&self, parent: &ContainerVisual) -> Result<()> {
        parent.Children()?.InsertAtTop(&self.layer.visual)?;
        parent.Children()?.InsertAtTop(&self.caret)
    }
    pub fn place(&mut self, r: Rect, scale: f32, pal: &Palette) -> Result<()> {
        self.rect = r;
        self.scale = scale;
        self.layer.visual.SetOffset(v3(r.x * scale, r.y * scale))?;
        self.paint(pal, scale)
    }
    pub fn paint(&self, pal: &Palette, scale: f32) -> Result<()> {
        let r = self.rect;
        let text = self.text.clone();
        let placeholder = self.placeholder.clone();
        let focused = self.focused;
        let hovered = self.hovered;
        let centered = self.centered;
        let font_size = self.font_size;
        let bold = self.bold;
        let measured = &self.measured;
        self.layer.paint(r.w, r.h, scale, |p| {
            let a = p.area();
            let radius = 14.0f32.min(a.h / 2.0);
            let fill = if focused { pal.field.mix(pal.accent, 0.10) } else if hovered { pal.field.mix(Color::white(), 0.06) } else { pal.field };
            p.fill(a, radius, fill);
            let border = if focused { pal.accent } else { pal.field_border };
            p.stroke(a, radius, if focused { 1.5 } else { 1.0 }, border);
            let weight = if bold { 700 } else { 400 };
            let area = if centered { a } else { rect(a.x + 14.0, a.y, a.w - 28.0, a.h) };
            if text.is_empty() {
                let style = TextStyle::new(font_size, weight, pal.faint).align(if centered { Align::Center } else { Align::Left });
                p.text(&placeholder, area, style);
                measured.set(0.0);
            } else {
                let style = TextStyle::new(font_size, weight, pal.text).align(if centered { Align::Center } else { Align::Left });
                p.text(&text, area, style);
                measured.set(p.measure(&text, font_size, weight));
            }
        })?;
        self.place_caret(pal, scale);
        Ok(())
    }
    fn place_caret(&self, pal: &Palette, scale: f32) {
        let r = self.rect;
        let tw = self.measured.get();
        let x = if self.centered { (r.w - tw) / 2.0 + tw + 2.0 } else { 14.0 + tw + 2.0 };
        let h = (self.font_size * 1.25).round();
        let y = (r.h - h) / 2.0;
        let _ = self.caret.SetOffset(v3((r.x + x) * scale, (r.y + y) * scale));
        let _ = self.caret.SetSize(v2(2.0 * scale, h * scale));
        let _ = self.caret_brush.SetColor(ui_color(pal.accent));
        let _ = self.caret.SetIsVisible(self.focused);
        if self.focused {
            let _ = blink(&self.caret);
        }
    }
    pub fn set_focus(&mut self, on: bool, pal: &Palette) -> Result<()> {
        if self.focused == on {
            return Ok(());
        }
        self.focused = on;
        self.paint(pal, self.scale)
    }
    pub fn set_hover(&mut self, on: bool, pal: &Palette) -> Result<()> {
        if self.hovered == on {
            return Ok(());
        }
        self.hovered = on;
        self.paint(pal, self.scale)
    }
    pub fn push(&mut self, c: char, pal: &Palette) -> Result<bool> {
        if self.text.chars().count() >= self.max_len {
            return Ok(false);
        }
        if self.numeric && !c.is_ascii_digit() {
            return Ok(false);
        }
        if !self.numeric && (c.is_control() || !c.is_ascii_graphic()) {
            return Ok(false);
        }
        self.text.push(c);
        self.paint(pal, self.scale)?;
        Ok(true)
    }
    pub fn backspace(&mut self, pal: &Palette) -> Result<bool> {
        if self.text.pop().is_some() {
            self.paint(pal, self.scale)?;
            return Ok(true);
        }
        Ok(false)
    }
    pub fn set_text(&mut self, s: &str, pal: &Palette) -> Result<()> {
        self.text = s.to_string();
        self.paint(pal, self.scale)
    }
    pub fn show(&self, on: bool) -> Result<()> {
        self.layer.visual.SetIsVisible(on)?;
        if !on {
            self.caret.SetIsVisible(false)?;
        }
        Ok(())
    }
}

pub struct Segmented {
    pub bg: Layer,
    pub fg: Layer,
    pub pill: ShapeVisual,
    pub geo: CompositionRoundedRectangleGeometry,
    pub rect: Rect,
    pub options: Vec<String>,
    pub selected: usize,
    pub hovered: Option<usize>,
    pub scale: f32,
    pub placed: bool,
}

impl Segmented {
    pub fn new(gfx: &Rc<Gfx>, options: &[&str]) -> Result<Self> {
        let c = &gfx.compositor;
        let pill = c.CreateShapeVisual()?;
        let geo = c.CreateRoundedRectangleGeometry()?;
        let shape = c.CreateSpriteShapeWithGeometry(&geo)?;
        pill.Shapes()?.Append(&shape)?;
        Ok(Self {
            bg: gfx.layer()?,
            fg: gfx.layer()?,
            pill,
            geo,
            rect: rect(0.0, 0.0, 10.0, 10.0),
            options: options.iter().map(|s| s.to_string()).collect(),
            selected: 0,
            hovered: None,
            scale: 1.0,
            placed: false,
        })
    }
    pub fn attach(&self, parent: &ContainerVisual) -> Result<()> {
        parent.Children()?.InsertAtTop(&self.bg.visual)?;
        parent.Children()?.InsertAtTop(&self.pill)?;
        parent.Children()?.InsertAtTop(&self.fg.visual)?;
        Ok(())
    }
    fn option_rect(&self, i: usize) -> Rect {
        let n = self.options.len().max(1) as f32;
        let pad = 4.0;
        let w = (self.rect.w - pad * 2.0) / n;
        rect(self.rect.x + pad + i as f32 * w, self.rect.y + pad, w, self.rect.h - pad * 2.0)
    }
    pub fn place(&mut self, r: Rect, scale: f32, pal: &Palette, motion: Motion) -> Result<()> {
        self.rect = r;
        self.scale = scale;
        self.bg.visual.SetOffset(v3(r.x * scale, r.y * scale))?;
        self.fg.visual.SetOffset(v3(r.x * scale, r.y * scale))?;
        self.pill.SetOffset(v3(r.x * scale, r.y * scale))?;
        self.pill.SetSize(v2(r.w * scale, r.h * scale))?;
        self.paint(pal, scale)?;
        let o = self.option_rect(self.selected);
        let radius = o.h / 2.0;
        self.geo.SetCornerRadius(v2(radius * scale, radius * scale))?;
        let (gx, gy, gw, gh) = ((o.x - r.x) * scale, (o.y - r.y) * scale, o.w * scale, o.h * scale);
        if self.placed {
            let _ = go(&self.geo, h!("Offset.X"), None, gx, motion.follow(), Duration::ZERO);
            let _ = go(&self.geo, h!("Offset.Y"), None, gy, motion.follow(), Duration::ZERO);
            let _ = go(&self.geo, h!("Size.X"), None, gw, motion.follow(), Duration::ZERO);
            let _ = go(&self.geo, h!("Size.Y"), None, gh, motion.follow(), Duration::ZERO);
        } else {
            self.geo.SetOffset(v2(gx, gy))?;
            self.geo.SetSize(v2(gw, gh))?;
            self.placed = true;
        }
        Ok(())
    }
    pub fn paint(&self, pal: &Palette, scale: f32) -> Result<()> {
        let r = self.rect;
        let options = self.options.clone();
        let selected = self.selected;
        let hovered = self.hovered;
        let pill_col = pal.accent_soft;
        let track = if pal.dark { Color::rgba(255, 255, 255, 0.06) } else { Color::rgba(27, 31, 51, 0.06) };
        self.bg.paint(r.w, r.h, scale, |p| {
            let a = p.area();
            let radius = a.h / 2.0;
            p.fill(a, radius, track);
            p.stroke(a, radius, 1.0, pal.card_rim.fade(0.6));
        })?;
        self.fg.paint(r.w, r.h, scale, |p| {
            let n = options.len().max(1) as f32;
            let pad = 4.0;
            let w = (r.w - pad * 2.0) / n;
            for (i, label) in options.iter().enumerate() {
                let area = rect(pad + i as f32 * w, pad, w, r.h - pad * 2.0);
                let col = if i == selected { pal.text } else if hovered == Some(i) { pal.text.mix(pal.muted, 0.35) } else { pal.muted };
                let weight = if i == selected { 600 } else { 400 };
                p.text(label, area, TextStyle::new(13.0, weight, col).align(Align::Center));
            }
        })?;
        let c = self.pill.Compositor()?;
        let shape = self.pill.Shapes()?.GetAt(0)?.cast::<CompositionSpriteShape>()?;
        shape.SetFillBrush(&c.CreateColorBrushWithColor(ui_color(pill_col))?)?;
        Ok(())
    }
    pub fn select(&mut self, i: usize, pal: &Palette, motion: Motion) -> Result<()> {
        if i == self.selected || i >= self.options.len() {
            return Ok(());
        }
        self.selected = i;
        self.paint(pal, self.scale)?;
        let r = self.rect;
        let o = self.option_rect(i);
        let _ = go(&self.geo, h!("Offset.X"), None, (o.x - r.x) * self.scale, motion.follow(), Duration::ZERO);
        let _ = go(&self.geo, h!("Offset.Y"), None, (o.y - r.y) * self.scale, motion.follow(), Duration::ZERO);
        let _ = go(&self.geo, h!("Size.X"), None, o.w * self.scale, motion.follow(), Duration::ZERO);
        let _ = go(&self.geo, h!("Size.Y"), None, o.h * self.scale, motion.follow(), Duration::ZERO);
        Ok(())
    }
    pub fn set_hover(&mut self, i: Option<usize>, pal: &Palette) -> Result<()> {
        if self.hovered == i {
            return Ok(());
        }
        self.hovered = i;
        self.paint(pal, self.scale)
    }
    pub fn show(&self, on: bool) -> Result<()> {
        self.bg.visual.SetIsVisible(on)?;
        self.fg.visual.SetIsVisible(on)?;
        self.pill.SetIsVisible(on)
    }
}

pub struct Toggle {
    pub track: ShapeVisual,
    pub track_geo: CompositionRoundedRectangleGeometry,
    pub knob: ShapeVisual,
    pub knob_geo: CompositionRoundedRectangleGeometry,
    pub rect: Rect,
    pub on: bool,
    pub hovered: bool,
    pub scale: f32,
    pub placed: bool,
}

impl Toggle {
    pub fn new(gfx: &Rc<Gfx>) -> Result<Self> {
        let c = &gfx.compositor;
        let track = c.CreateShapeVisual()?;
        let track_geo = c.CreateRoundedRectangleGeometry()?;
        let s1 = c.CreateSpriteShapeWithGeometry(&track_geo)?;
        track.Shapes()?.Append(&s1)?;
        let knob = c.CreateShapeVisual()?;
        let knob_geo = c.CreateRoundedRectangleGeometry()?;
        let s2 = c.CreateSpriteShapeWithGeometry(&knob_geo)?;
        knob.Shapes()?.Append(&s2)?;
        Ok(Self { track, track_geo, knob, knob_geo, rect: rect(0.0, 0.0, 10.0, 10.0), on: false, hovered: false, scale: 1.0, placed: false })
    }
    pub fn attach(&self, parent: &ContainerVisual) -> Result<()> {
        parent.Children()?.InsertAtTop(&self.track)?;
        parent.Children()?.InsertAtTop(&self.knob)?;
        Ok(())
    }
    fn knob_x(&self, on: bool) -> f32 {
        let d = self.rect.h - 6.0;
        if on { self.rect.w - d - 3.0 } else { 3.0 }
    }
    pub fn place(&mut self, r: Rect, scale: f32, pal: &Palette, motion: Motion) -> Result<()> {
        self.rect = r;
        self.scale = scale;
        let c = self.track.Compositor()?;
        self.track.SetOffset(v3(r.x * scale, r.y * scale))?;
        self.track.SetSize(v2(r.w * scale, r.h * scale))?;
        self.knob.SetOffset(v3(r.x * scale, r.y * scale))?;
        self.knob.SetSize(v2(r.w * scale, r.h * scale))?;
        self.track_geo.SetOffset(v2(0.0, 0.0))?;
        self.track_geo.SetSize(v2(r.w * scale, r.h * scale))?;
        self.track_geo.SetCornerRadius(v2(r.h * scale / 2.0, r.h * scale / 2.0))?;
        let d = r.h - 6.0;
        self.knob_geo.SetSize(v2(d * scale, d * scale))?;
        self.knob_geo.SetCornerRadius(v2(d * scale / 2.0, d * scale / 2.0))?;
        self.knob_geo.SetOffset(v2(self.knob_x(self.on) * scale, 3.0 * scale))?;
        let track_shape = self.track.Shapes()?.GetAt(0)?.cast::<CompositionSpriteShape>()?;
        let off = if pal.dark { Color::rgba(255, 255, 255, 0.18) } else { Color::rgba(27, 31, 51, 0.16) };
        let col = if self.on { pal.accent } else if self.hovered { off.lighten(0.1) } else { off };
        track_shape.SetFillBrush(&c.CreateColorBrushWithColor(ui_color(col))?)?;
        let knob_shape = self.knob.Shapes()?.GetAt(0)?.cast::<CompositionSpriteShape>()?;
        knob_shape.SetFillBrush(&c.CreateColorBrushWithColor(ui_color(Color::white()))?)?;
        self.placed = true;
        let _ = motion;
        Ok(())
    }
    pub fn set_on(&mut self, on: bool, pal: &Palette, motion: Motion) -> Result<()> {
        if self.on == on {
            return Ok(());
        }
        self.on = on;
        let c = self.track.Compositor()?;
        let track_shape = self.track.Shapes()?.GetAt(0)?.cast::<CompositionSpriteShape>()?;
        let off = if pal.dark { Color::rgba(255, 255, 255, 0.18) } else { Color::rgba(27, 31, 51, 0.16) };
        let col = if on { pal.accent } else { off };
        let brush = c.CreateColorBrushWithColor(ui_color(col))?;
        track_shape.SetFillBrush(&brush)?;
        let _ = go(&self.knob_geo, h!("Offset.X"), None, self.knob_x(on) * self.scale, motion.follow(), Duration::ZERO);
        Ok(())
    }
    pub fn set_hover(&mut self, on: bool, pal: &Palette) -> Result<()> {
        if self.hovered == on {
            return Ok(());
        }
        self.hovered = on;
        if !self.on {
            let c = self.track.Compositor()?;
            let track_shape = self.track.Shapes()?.GetAt(0)?.cast::<CompositionSpriteShape>()?;
            let off = if pal.dark { Color::rgba(255, 255, 255, 0.18) } else { Color::rgba(27, 31, 51, 0.16) };
            let col = if on { off.lighten(0.12) } else { off };
            track_shape.SetFillBrush(&c.CreateColorBrushWithColor(ui_color(col))?)?;
        }
        Ok(())
    }
    pub fn show(&self, on: bool) -> Result<()> {
        self.track.SetIsVisible(on)?;
        self.knob.SetIsVisible(on)
    }
}

pub struct StatusPill {
    pub layer: Layer,
    pub rect: Rect,
    pub text: String,
    pub color: Color,
    pub width: f32,
    pub scale: f32,
}

impl StatusPill {
    pub fn new(gfx: &Rc<Gfx>) -> Result<Self> {
        Ok(Self { layer: gfx.layer()?, rect: rect(0.0, 0.0, 10.0, 10.0), text: String::new(), color: Color::rgb(160, 168, 186), width: 10.0, scale: 1.0 })
    }
    pub fn attach(&self, parent: &ContainerVisual) -> Result<()> {
        parent.Children()?.InsertAtTop(&self.layer.visual)
    }
    pub fn place(&mut self, x: f32, y: f32, h: f32, scale: f32, pal: &Palette) -> Result<()> {
        self.scale = scale;
        self.rect = rect(x, y, self.width, h);
        self.layer.visual.SetOffset(v3(x * scale, y * scale))?;
        self.paint(pal, scale)
    }
    pub fn set(&mut self, text: &str, color: Color, pal: &Palette, scale: f32) -> Result<()> {
        self.text = text.to_string();
        self.color = color;
        self.scale = scale;
        self.paint(pal, scale)?;
        let _ = fade(&self.layer.visual, Some(0.35), 1.0, Duration::from_millis(220), Duration::ZERO);
        Ok(())
    }
    pub fn paint(&self, pal: &Palette, scale: f32) -> Result<()> {
        let r = self.rect;
        let text = self.text.clone();
        let color = self.color;
        let dark = pal.dark;
        self.layer.paint(r.w, r.h, scale, |p| {
            let a = p.area();
            let radius = a.h / 2.0;
            let bg = if dark { color.alpha(0.16).mix(Color::rgba(255, 255, 255, 0.05), 0.5) } else { color.alpha(0.14).mix(Color::rgba(255, 255, 255, 0.55), 0.55) };
            p.fill(a, radius, bg);
            p.stroke(a, radius, 1.0, color.alpha(0.28));
            p.circle(15.0, a.h / 2.0, 3.5, color);
            p.text(&text, rect(26.0, 0.0, a.w - 36.0, a.h), TextStyle::new(12.5, 500, pal.text));
        })
    }
    pub fn show(&self, on: bool) -> Result<()> {
        self.layer.visual.SetIsVisible(on)
    }
}

pub struct Marquee {
    pub track: ShapeVisual,
    pub seg: ShapeVisual,
    pub seg_geo: CompositionRoundedRectangleGeometry,
    pub rect: Rect,
    pub scale: f32,
}

impl Marquee {
    pub fn new(gfx: &Rc<Gfx>) -> Result<Self> {
        let c = &gfx.compositor;
        let track = c.CreateShapeVisual()?;
        let tg = c.CreateRoundedRectangleGeometry()?;
        let ts = c.CreateSpriteShapeWithGeometry(&tg)?;
        track.Shapes()?.Append(&ts)?;
        let seg = c.CreateShapeVisual()?;
        let seg_geo = c.CreateRoundedRectangleGeometry()?;
        let ss = c.CreateSpriteShapeWithGeometry(&seg_geo)?;
        seg.Shapes()?.Append(&ss)?;
        Ok(Self { track, seg, seg_geo, rect: rect(0.0, 0.0, 10.0, 6.0), scale: 1.0 })
    }
    pub fn attach(&self, parent: &ContainerVisual) -> Result<()> {
        parent.Children()?.InsertAtTop(&self.track)?;
        parent.Children()?.InsertAtTop(&self.seg)?;
        Ok(())
    }
    pub fn place(&mut self, r: Rect, scale: f32, pal: &Palette) -> Result<()> {
        self.rect = r;
        self.scale = scale;
        let c = self.track.Compositor()?;
        let w = r.w * scale;
        let h = r.h * scale;
        let radius = h / 2.0;
        self.track.SetOffset(v3(r.x * scale, r.y * scale))?;
        self.track.SetSize(v2(w, h))?;
        self.seg.SetOffset(v3(r.x * scale, r.y * scale))?;
        self.seg.SetSize(v2(w, h))?;
        let tg = self.track.Shapes()?.GetAt(0)?.cast::<CompositionSpriteShape>()?;
        let geo = tg.Geometry()?.cast::<CompositionRoundedRectangleGeometry>()?;
        geo.SetOffset(v2(0.0, 0.0))?;
        geo.SetSize(v2(w, h))?;
        geo.SetCornerRadius(v2(radius, radius))?;
        let track_col = if pal.dark { Color::rgba(255, 255, 255, 0.12) } else { Color::rgba(27, 31, 51, 0.10) };
        tg.SetFillBrush(&c.CreateColorBrushWithColor(ui_color(track_col))?)?;
        let seg_w = (w * 0.28).max(70.0 * scale);
        self.seg_geo.SetOffset(v2(0.0, 0.0))?;
        self.seg_geo.SetSize(v2(seg_w, h))?;
        self.seg_geo.SetCornerRadius(v2(radius, radius))?;
        let ss = self.seg.Shapes()?.GetAt(0)?.cast::<CompositionSpriteShape>()?;
        ss.SetFillBrush(&c.CreateColorBrushWithColor(ui_color(pal.accent))?)?;
        let a = c.CreateScalarKeyFrameAnimation()?;
        let linear = c.CreateLinearEasingFunction()?;
        a.InsertKeyFrame(0.0, -seg_w)?;
        a.InsertKeyFrameWithEasingFunction(1.0, w, &linear)?;
        a.SetDuration(span(Duration::from_millis(1500)))?;
        a.SetIterationBehavior(AnimationIterationBehavior::Forever)?;
        self.seg_geo.StartAnimation(h!("Offset.X"), &a)?;
        Ok(())
    }
    pub fn show(&self, on: bool) -> Result<()> {
        self.track.SetIsVisible(on)?;
        self.seg.SetIsVisible(on)
    }
}

pub fn blink(v: &SpriteVisual) -> Result<()> {
    let c = v.Compositor()?;
    let a = c.CreateScalarKeyFrameAnimation()?;
    let step = c.CreateStepEasingFunctionWithStepCount(1)?;
    a.InsertKeyFrame(0.0, 1.0)?;
    a.InsertKeyFrameWithEasingFunction(0.5, 0.0, &step)?;
    a.InsertKeyFrameWithEasingFunction(1.0, 1.0, &step)?;
    a.SetDuration(span(Duration::from_millis(1060)))?;
    a.SetIterationBehavior(AnimationIterationBehavior::Forever)?;
    v.StartAnimation(h!("Opacity"), &a)
}


