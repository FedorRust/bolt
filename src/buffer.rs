//! Буфер яркости в «полупикселях» и вывод в терминал символом ▀.

use std::io::{self, Write};

use crossterm::{cursor::MoveTo, queue, style::Print};

use crate::color::{Palette, Rgb};
use crate::lightning::Point;

pub struct FrameBuffer {
    cols: u16,
    rows: u16,
    width: usize,
    height: usize,
    intensity: Vec<f32>,
}

impl FrameBuffer {
    pub fn new(cols: u16, rows: u16) -> Self {
        let width = cols.max(1) as usize;
        let height = (rows.max(1) as usize).saturating_mul(2);
        Self {
            cols: cols.max(1),
            rows: rows.max(1),
            width,
            height,
            intensity: vec![0.0; width * height],
        }
    }

    pub fn cols(&self) -> u16 {
        self.cols
    }

    pub fn rows(&self) -> u16 {
        self.rows
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }

    pub fn resize(&mut self, cols: u16, rows: u16) {
        *self = Self::new(cols, rows);
    }

    pub fn decay(&mut self, dt: f32) {
        let k = 0.72_f32.powf(dt * 60.0);
        for v in &mut self.intensity {
            *v *= k;
            if *v < 0.002 {
                *v = 0.0;
            }
        }
    }

    pub fn stamp_disk(&mut self, cx: f32, cy: f32, radius: f32, amount: f32) {
        if amount <= 0.0 || radius <= 0.0 {
            return;
        }
        let r = radius.ceil() as i32;
        let r2 = radius * radius;
        let x0 = cx.round() as i32;
        let y0 = cy.round() as i32;
        for dy in -r..=r {
            for dx in -r..=r {
                let px = x0 + dx;
                let py = y0 + dy;
                let ddx = px as f32 - cx;
                let ddy = py as f32 - cy;
                let d2 = ddx * ddx + ddy * ddy;
                if d2 <= r2 {
                    let t = 1.0 - d2 / r2.max(0.0001);
                    self.add(px, py, amount * t * t);
                }
            }
        }
    }

    pub fn stamp_polyline(&mut self, points: &[Point], thickness: f32, glow: f32) {
        if points.is_empty() || glow <= 0.0 {
            return;
        }
        if points.len() == 1 {
            self.stamp_disk(points[0].x, points[0].y, thickness * 1.8, 0.9 * glow);
            return;
        }
        let core_r = thickness;
        let glow_r = thickness * 3.2;
        for pair in points.windows(2) {
            self.stamp_line(pair[0], pair[1], core_r, glow_r, 1.15 * glow, 0.22 * glow);
        }
    }

    pub fn stamp_ring(&mut self, cx: f32, cy: f32, radius: f32, thickness: f32, amount: f32) {
        if radius <= 0.2 || amount <= 0.0 {
            return;
        }
        let max_r = radius + thickness;
        let r = max_r.ceil() as i32;
        let x0 = cx.round() as i32;
        let y0 = cy.round() as i32;
        let inner = (radius - thickness).max(0.0);
        let inner2 = inner * inner;
        let outer2 = max_r * max_r;
        for dy in -r..=r {
            for dx in -r..=r {
                let px = x0 + dx;
                let py = y0 + dy;
                let ddx = px as f32 - cx;
                let ddy = py as f32 - cy;
                let d2 = ddx * ddx + ddy * ddy;
                if d2 >= inner2 && d2 <= outer2 {
                    let d = d2.sqrt();
                    let edge = 1.0 - ((d - radius).abs() / thickness.max(0.001)).min(1.0);
                    self.add(px, py, amount * edge * edge);
                }
            }
        }
    }

    pub fn stamp_flash(&mut self, cx: f32, amount: f32) {
        if amount <= 0.0 {
            return;
        }
        let spread = (self.width as f32 * 0.42).max(8.0);
        let floor = self.height.saturating_sub(7);
        for x in 0..self.width {
            let dx = (x as f32 - cx) / spread;
            let g = (-dx * dx * 2.2).exp();
            for y in floor..self.height {
                let fade = (y - floor) as f32 / 7.0;
                self.add(x as i32, y as i32, amount * g * (0.35 + 0.65 * fade));
            }
        }
    }

    pub fn flush(&self, pal: Palette, out: &mut impl Write) -> io::Result<()> {
        let mut line = String::with_capacity(self.width * 24);

        for row in 0..self.rows {
            line.clear();
            let mut last_fg: Option<Rgb> = None;
            let mut last_bg: Option<Rgb> = None;
            let uy = row as usize * 2;
            let ly = uy + 1;
            for x in 0..self.width {
                let upper = pal.map(self.sample(x, uy));
                let lower = pal.map(self.sample(x, ly));
                if upper.is_near_black() && lower.is_near_black() {
                    push_sgr(&mut line, 48, pal.bg, &mut last_bg);
                    last_fg = None;
                    line.push(' ');
                } else {
                    push_sgr(&mut line, 38, upper, &mut last_fg);
                    push_sgr(&mut line, 48, lower, &mut last_bg);
                    line.push('▀');
                }
            }
            queue!(out, MoveTo(0, row), Print(&line))?;
        }
        out.flush()
    }

    fn add(&mut self, x: i32, y: i32, amount: f32) {
        if amount <= 0.0 || x < 0 || y < 0 {
            return;
        }
        let x = x as usize;
        let y = y as usize;
        if x >= self.width || y >= self.height {
            return;
        }
        let cell = &mut self.intensity[y * self.width + x];
        *cell = (*cell + amount).min(1.6);
    }

    fn stamp_line(&mut self, a: Point, b: Point, core_r: f32, glow_r: f32, core: f32, glow: f32) {
        let dx = b.x - a.x;
        let dy = b.y - a.y;
        let len = dx.hypot(dy).max(1.0);
        let steps = (len * 1.4).ceil() as usize;
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            self.stamp_disk(a.x + dx * t, a.y + dy * t, glow_r, glow);
            self.stamp_disk(a.x + dx * t, a.y + dy * t, core_r, core);
        }
    }

    fn sample(&self, x: usize, y: usize) -> f32 {
        if x >= self.width || y >= self.height {
            0.0
        } else {
            self.intensity[y * self.width + x]
        }
    }
}

/// Truecolor: `38` = foreground, `48` = background. Не пишет код, если цвет тот же.
fn push_sgr(out: &mut String, kind: u8, c: Rgb, last: &mut Option<Rgb>) {
    if *last == Some(c) {
        return;
    }
    *last = Some(c);
    out.push_str("\x1b[");
    push_u8(out, kind);
    out.push_str(";2;");
    push_u8(out, c.r);
    out.push(';');
    push_u8(out, c.g);
    out.push(';');
    push_u8(out, c.b);
    out.push('m');
}

fn push_u8(out: &mut String, v: u8) {
    if v >= 100 {
        out.push(char::from(b'0' + v / 100));
        out.push(char::from(b'0' + (v / 10) % 10));
        out.push(char::from(b'0' + v % 10));
    } else if v >= 10 {
        out.push(char::from(b'0' + v / 10));
        out.push(char::from(b'0' + v % 10));
    } else {
        out.push(char::from(b'0' + v));
    }
}
