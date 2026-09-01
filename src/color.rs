//! Палитра: яркость пикселя (0..1) → цвет ядра / кромки / фона.

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    pub fn lerp(self, other: Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        Self {
            r: lerp_u8(self.r, other.r, t),
            g: lerp_u8(self.g, other.g, t),
            b: lerp_u8(self.b, other.b, t),
        }
    }

    pub fn is_near_black(self) -> bool {
        u16::from(self.r) + u16::from(self.g) + u16::from(self.b) < 12
    }
}

fn lerp_u8(a: u8, b: u8, t: f32) -> u8 {
    (f32::from(a) + (f32::from(b) - f32::from(a)) * t).round() as u8
}

#[derive(Clone, Copy)]
pub struct Palette {
    pub core: Rgb,
    pub rim: Rgb,
    pub bg: Rgb,
}

const NAMES: &str = "blue, gold, violet, green, red, cyan, orange, ice";

impl Palette {
    pub fn from_name(name: &str) -> Result<Self, String> {
        match name.to_ascii_lowercase().as_str() {
            "blue" => Ok(Self::blue()),
            "gold" => Ok(Self::gold()),
            "violet" => Ok(Self::violet()),
            "green" => Ok(Self::green()),
            "red" => Ok(Self::red()),
            "cyan" => Ok(Self::cyan()),
            "orange" => Ok(Self::orange()),
            "ice" => Ok(Self::ice()),
            other => Err(format!("unknown color '{other}'. try: {NAMES}")),
        }
    }

    pub fn blue() -> Self {
        Self::make(236, 246, 255, 70, 150, 255, 2, 4, 10)
    }

    fn gold() -> Self {
        Self::make(255, 250, 220, 255, 176, 36, 8, 4, 0)
    }

    fn violet() -> Self {
        Self::make(248, 236, 255, 176, 82, 255, 6, 0, 12)
    }

    fn green() -> Self {
        Self::make(220, 255, 230, 24, 220, 96, 0, 8, 2)
    }

    fn red() -> Self {
        Self::make(255, 236, 228, 255, 56, 48, 8, 0, 0)
    }

    fn cyan() -> Self {
        Self::make(230, 255, 255, 0, 210, 220, 0, 6, 10)
    }

    fn orange() -> Self {
        Self::make(255, 244, 220, 255, 112, 32, 10, 3, 0)
    }

    fn ice() -> Self {
        Self::make(248, 252, 255, 160, 220, 255, 4, 8, 14)
    }

    fn make(cr: u8, cg: u8, cb: u8, rr: u8, rg: u8, rb: u8, br: u8, bg: u8, bb: u8) -> Self {
        Self {
            core: Rgb::new(cr, cg, cb),
            rim: Rgb::new(rr, rg, rb),
            bg: Rgb::new(br, bg, bb),
        }
    }

    pub fn map(self, intensity: f32) -> Rgb {
        let i = intensity.clamp(0.0, 1.4);
        if i < 0.012 {
            return self.bg;
        }
        let rim_t = (i / 0.48).min(1.0);
        let mut c = self.bg.lerp(self.rim, smooth(rim_t));
        if i > 0.42 {
            let core_t = ((i - 0.42) / 0.7).clamp(0.0, 1.0);
            c = c.lerp(self.core, smooth(core_t));
        }
        c
    }
}

fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_known_colors() {
        assert!(Palette::from_name("blue").is_ok());
        assert!(Palette::from_name("orange").is_ok());
        assert!(Palette::from_name("ICE").is_ok());
        assert!(Palette::from_name("nope").is_err());
    }
}
