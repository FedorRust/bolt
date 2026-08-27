//! Одна молния: ломаный ствол, вилки, рост сверху вниз.

use crate::buffer::FrameBuffer;

#[derive(Clone, Copy, Debug)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

pub struct Strike {
    pub at: Point,
    pub thickness: f32,
}

struct Fork {
    points: Vec<Point>,
    start_at: f32,
    thickness: f32,
    progress: f32,
    grow_secs: f32,
    hits_ground: bool,
    exploded: bool,
}

pub struct Bolt {
    trunk: Vec<Point>,
    forks: Vec<Fork>,
    progress: f32,
    grow_secs: f32,
    glow: f32,
    exploded: bool,
    thickness: f32,
}

impl Bolt {
    pub fn spawn(width: f32, height: f32, forbidden: &[f32]) -> Self {
        let margin = (width * 0.12).max(4.0);
        let radius = exclusion_radius(width);
        let x0 = pick_x(width, margin, forbidden, radius);
        let drift = (fastrand::f32() - 0.5) * width * 0.28;
        let mut x1 = (x0 + drift).clamp(2.0, (width - 3.0).max(2.0));
        if too_close(x1, forbidden, radius) {
            x1 = (x0 - drift).clamp(2.0, (width - 3.0).max(2.0));
        }
        if too_close(x1, forbidden, radius) {
            x1 = x0;
        }
        let start = Point { x: x0, y: 1.0 };
        let end = Point {
            x: x1,
            y: (height - 1.0).max(2.0),
        };
        let displace = (width * 0.16).clamp(6.0, 28.0);
        let trunk = jagged_line(start, end, displace, 2.8);

        let thickness = pick_thickness();
        let grow_secs = (0.16 + height / 420.0).clamp(0.18, 0.38);
        let n_forks = fork_count(thickness);
        let mut forks = Vec::new();
        if trunk.len() > 8 {
            for _ in 0..n_forks {
                if let Some(fork) = make_fork(&trunk, width, height, thickness) {
                    forks.push(fork);
                }
            }
        }

        Self {
            trunk,
            forks,
            progress: 0.0,
            grow_secs,
            glow: 0.82 + thickness * 0.14,
            exploded: false,
            thickness,
        }
    }

    pub fn start_x(&self) -> f32 {
        self.trunk.first().map(|p| p.x).unwrap_or(0.0)
    }

    pub fn tip(&self) -> Point {
        *self.trunk.last().unwrap_or(&Point { x: 0.0, y: 0.0 })
    }

    pub fn strike_xs(&self) -> impl Iterator<Item = f32> + '_ {
        let tip = self.tip().x;
        let start = self.start_x();
        self.forks
            .iter()
            .filter(|f| f.hits_ground)
            .filter_map(|f| f.points.last().map(|p| p.x))
            .chain([start, tip])
    }

    pub fn is_dead(&self) -> bool {
        self.exploded && self.glow < 0.04 && self.forks.iter().all(|f| f.progress >= 1.0)
    }

    pub fn still_falling(&self) -> bool {
        !self.exploded
    }

    /// Растит ствол и вилки. Возвращает новые удары о пол (для взрыва).
    pub fn grow(&mut self, dt: f32) -> Vec<Strike> {
        let mut hits = Vec::new();
        if !self.exploded {
            self.progress = (self.progress + dt / self.grow_secs).min(1.0);
            if self.progress >= 1.0 {
                self.exploded = true;
                hits.push(Strike {
                    at: self.tip(),
                    thickness: self.thickness,
                });
            }
        } else {
            self.glow *= 0.86_f32.powf(dt * 60.0);
        }

        for fork in &mut self.forks {
            if self.progress >= fork.start_at && fork.progress < 1.0 {
                fork.progress = (fork.progress + dt / fork.grow_secs).min(1.0);
                if fork.progress >= 1.0 && fork.hits_ground && !fork.exploded {
                    fork.exploded = true;
                    if let Some(&at) = fork.points.last() {
                        hits.push(Strike {
                            at,
                            thickness: fork.thickness,
                        });
                    }
                }
            }
        }
        hits
    }

    pub fn paint(&self, buf: &mut FrameBuffer) {
        buf.stamp_polyline(
            prefix(&self.trunk, self.progress),
            self.thickness,
            self.glow,
        );
        for fork in &self.forks {
            if fork.progress > 0.0 {
                buf.stamp_polyline(
                    prefix(&fork.points, fork.progress),
                    fork.thickness,
                    self.glow * 0.85,
                );
            }
        }
    }
}

pub fn exclusion_radius(width: f32) -> f32 {
    (width * 0.12).clamp(7.0, 16.0)
}

fn fork_count(thickness: f32) -> usize {
    if thickness > 1.8 {
        3 + fastrand::usize(0..3)
    } else if thickness < 0.85 {
        1 + fastrand::usize(0..2)
    } else {
        2 + fastrand::usize(0..3)
    }
}

fn too_close(x: f32, forbidden: &[f32], radius: f32) -> bool {
    forbidden.iter().any(|fx| (x - fx).abs() < radius)
}

fn min_dist(x: f32, forbidden: &[f32]) -> f32 {
    forbidden
        .iter()
        .map(|fx| (x - fx).abs())
        .fold(f32::INFINITY, f32::min)
}

fn pick_x(width: f32, margin: f32, forbidden: &[f32], radius: f32) -> f32 {
    let span = (width - margin * 2.0).max(1.0);
    let mut best = margin + fastrand::f32() * span;
    if forbidden.is_empty() {
        return best;
    }
    let mut best_d = min_dist(best, forbidden);
    for _ in 0..24 {
        let cand = margin + fastrand::f32() * span;
        let d = min_dist(cand, forbidden);
        if d > best_d {
            best_d = d;
            best = cand;
        }
        if d >= radius {
            return cand;
        }
    }
    best
}

fn pick_thickness() -> f32 {
    let roll = fastrand::f32();
    if roll < 0.40 {
        0.42 + fastrand::f32() * 0.32
    } else if roll < 0.78 {
        1.05 + fastrand::f32() * 0.40
    } else {
        2.10 + fastrand::f32() * 0.90
    }
}

fn make_fork(trunk: &[Point], width: f32, height: f32, parent: f32) -> Option<Fork> {
    let last = trunk.len().saturating_sub(4).max(3);
    let idx = fastrand::usize(2..last);
    let origin = trunk[idx];
    let start_at = idx as f32 / (trunk.len() - 1) as f32;
    let remaining = (height - origin.y).max(8.0);
    let len = remaining * (0.22 + fastrand::f32() * 0.42);
    let side = if fastrand::bool() { 1.0 } else { -1.0 };
    let angle = std::f32::consts::FRAC_PI_2 + side * (0.35 + fastrand::f32() * 0.55);
    let end = Point {
        x: (origin.x + angle.cos() * len).clamp(1.0, width - 2.0),
        y: (origin.y + angle.sin() * len).min(height - 1.0),
    };
    let hits_ground = end.y >= height - 2.5;
    let points = jagged_line(origin, end, (width * 0.08).clamp(3.0, 14.0), 2.4);
    if points.len() < 3 {
        return None;
    }
    Some(Fork {
        points,
        start_at,
        thickness: (parent * (0.32 + fastrand::f32() * 0.28)).max(0.28),
        progress: 0.0,
        grow_secs: 0.10 + fastrand::f32() * 0.10,
        hits_ground,
        exploded: false,
    })
}

fn jagged_line(a: Point, b: Point, displace: f32, min_seg: f32) -> Vec<Point> {
    let mut out = vec![a];
    subdivide(a, b, displace, min_seg, &mut out);
    out
}

fn subdivide(a: Point, b: Point, displace: f32, min_seg: f32, out: &mut Vec<Point>) {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let len = dx.hypot(dy);
    if len < min_seg || displace < 0.8 {
        out.push(b);
        return;
    }
    let nx = if len > 0.001 { -dy / len } else { 0.0 };
    let ny = if len > 0.001 { dx / len } else { 0.0 };
    let mag = (fastrand::f32() * 2.0 - 1.0) * displace;
    let mid = Point {
        x: (a.x + b.x) * 0.5 + nx * mag,
        y: (a.y + b.y) * 0.5 + ny * mag,
    };
    subdivide(a, mid, displace * 0.52, min_seg, out);
    subdivide(mid, b, displace * 0.52, min_seg, out);
}

fn prefix(points: &[Point], progress: f32) -> &[Point] {
    if points.is_empty() {
        return points;
    }
    let n = ((points.len() as f32) * progress.clamp(0.0, 1.0)).ceil() as usize;
    &points[..n.clamp(1, points.len())]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trunk_reaches_the_floor() {
        for _ in 0..20 {
            let bolt = Bolt::spawn(80.0, 50.0, &[]);
            let tip = bolt.tip();
            assert!(tip.y > 45.0, "tip y = {}", tip.y);
            assert!(bolt.trunk.len() > 4);
        }
    }

    #[test]
    fn spawn_avoids_a_hot_column() {
        let forbidden = [40.0_f32];
        let radius = exclusion_radius(80.0);
        for _ in 0..30 {
            let bolt = Bolt::spawn(80.0, 50.0, &forbidden);
            assert!(
                (bolt.start_x() - 40.0).abs() >= radius * 0.8,
                "start {} too close to 40",
                bolt.start_x()
            );
        }
    }
}
