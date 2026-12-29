#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r: r as f32 / 255.0, g: g as f32 / 255.0, b: b as f32 / 255.0, a: 1.0 }
    }
    pub const fn rgba(r: u8, g: u8, b: u8, a: f32) -> Self {
        Self { r: r as f32 / 255.0, g: g as f32 / 255.0, b: b as f32 / 255.0, a }
    }
    pub const fn white() -> Self {
        Self { r: 1.0, g: 1.0, b: 1.0, a: 1.0 }
    }
    pub const fn black() -> Self {
        Self { r: 0.0, g: 0.0, b: 0.0, a: 1.0 }
    }
    pub fn alpha(self, a: f32) -> Self {
        Self { a: a.clamp(0.0, 1.0), ..self }
    }
    pub fn fade(self, k: f32) -> Self {
        Self { a: (self.a * k).clamp(0.0, 1.0), ..self }
    }
    pub fn mix(self, other: Color, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        Self {
            r: self.r + (other.r - self.r) * t,
            g: self.g + (other.g - self.g) * t,
            b: self.b + (other.b - self.b) * t,
            a: self.a + (other.a - self.a) * t,
        }
    }
    pub fn lighten(self, k: f32) -> Self {
        self.mix(Color::white(), k)
    }
    pub fn darken(self, k: f32) -> Self {
        self.mix(Color::black(), k)
    }
}

#[derive(Clone)]
pub struct Palette {
    pub dark: bool,
    pub accent: Color,
    pub accent_soft: Color,
    pub text: Color,
    pub muted: Color,
    pub faint: Color,
    pub tint: (Color, Color),
    pub rim: Color,
    pub solid: Color,
    pub card_tint: (Color, Color),
    pub card_rim: Color,
    pub field: Color,
    pub field_border: Color,
    pub primary: Color,
    pub primary_hover: Color,
    pub primary_text: Color,
    pub ghost: Color,
    pub ghost_hover: Color,
    pub green: Color,
    pub orange: Color,
    pub red: Color,
    pub scrim: Color,
    pub video: Color,
    pub video_rim: Color,
}

impl Palette {
    pub fn new(dark: bool, accent: Color) -> Self {
        if dark {
            Self {
                dark,
                accent,
                accent_soft: accent.alpha(0.22),
                text: Color::rgb(242, 244, 250),
                muted: Color::rgb(160, 168, 186),
                faint: Color::rgb(108, 116, 136),
                tint: (Color::rgba(22, 24, 33, 0.66), Color::rgba(13, 15, 21, 0.78)),
                rim: Color::rgba(255, 255, 255, 0.18),
                solid: Color::rgb(20, 22, 30),
                card_tint: (Color::rgba(36, 39, 51, 0.68), Color::rgba(22, 24, 33, 0.78)),
                card_rim: Color::rgba(255, 255, 255, 0.14),
                field: Color::rgba(255, 255, 255, 0.07),
                field_border: Color::rgba(255, 255, 255, 0.16),
                primary: accent,
                primary_hover: accent.lighten(0.14),
                primary_text: Color::white(),
                ghost: Color::rgba(255, 255, 255, 0.08),
                ghost_hover: Color::rgba(255, 255, 255, 0.15),
                green: Color::rgb(52, 211, 153),
                orange: Color::rgb(251, 191, 36),
                red: Color::rgb(248, 113, 113),
                scrim: Color::rgba(0, 0, 0, 0.48),
                video: Color::rgb(4, 5, 9),
                video_rim: Color::rgba(255, 255, 255, 0.12),
            }
        } else {
            Self {
                dark,
                accent,
                accent_soft: accent.alpha(0.14),
                text: Color::rgb(27, 31, 51),
                muted: Color::rgb(107, 115, 135),
                faint: Color::rgb(154, 161, 178),
                tint: (Color::rgba(247, 249, 255, 0.72), Color::rgba(235, 240, 252, 0.80)),
                rim: Color::rgba(255, 255, 255, 0.72),
                solid: Color::rgb(244, 246, 253),
                card_tint: (Color::rgba(255, 255, 255, 0.66), Color::rgba(255, 255, 255, 0.44)),
                card_rim: Color::rgba(255, 255, 255, 0.82),
                field: Color::rgba(255, 255, 255, 0.58),
                field_border: Color::rgba(27, 31, 51, 0.14),
                primary: accent,
                primary_hover: accent.lighten(0.12),
                primary_text: Color::white(),
                ghost: Color::rgba(255, 255, 255, 0.55),
                ghost_hover: Color::rgba(255, 255, 255, 0.85),
                green: Color::rgb(34, 197, 94),
                orange: Color::rgb(245, 158, 11),
                red: Color::rgb(239, 68, 68),
                scrim: Color::rgba(15, 20, 35, 0.30),
                video: Color::rgb(0, 0, 0),
                video_rim: Color::rgba(27, 31, 51, 0.16),
            }
        }
    }
}
