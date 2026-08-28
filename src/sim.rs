//! Режиссёр грозы: пачки ударов, горячие колонки, искры и взрывы.

use crate::buffer::FrameBuffer;
use crate::lightning::{Bolt, Strike};

const QUIET_MIN: f32 = 1.4;
const QUIET_EXTRA: f32 = 1.6;
const STRIKES_MAX: u8 = 4;
const GAP_MIN: f32 = 0.14;
const GAP_EXTRA: f32 = 0.28;
const HOT_PACKS: u8 = 3;

enum Mode {
    Quiet { left: f32 },
    Burst { left: u8, wait: f32 },
}

struct Particle {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    life: f32,
    max_life: f32,
}

struct Blast {
    x: f32,
    y: f32,
    age: f32,
    power: f32,
    particles: Vec<Particle>,
}

struct Hotspot {
    x: f32,
    packs_left: u8,
}

struct Hotspots {
    spots: Vec<Hotspot>,
}

pub struct Storm {
    bolts: Vec<Bolt>,
    blasts: Vec<Blast>,
    sparks: Vec<Particle>,
    hot: Hotspots,
    mode: Mode,
}

impl Storm {
    pub fn new() -> Self {
        Self {
            bolts: Vec::new(),
            blasts: Vec::new(),
            sparks: Vec::new(),
            hot: Hotspots { spots: Vec::new() },
            mode: Mode::Quiet {
                left: 0.4 + fastrand::f32() * 0.5,
            },
        }
    }

    pub fn resize(&mut self) {
        self.bolts.clear();
        self.blasts.clear();
        self.sparks.clear();
        self.hot.clear();
        self.mode = Mode::Quiet { left: 0.35 };
    }

    pub fn tick(&mut self, dt: f32, buf: &mut FrameBuffer) {
        let w = buf.width() as f32;
        let h = buf.height() as f32;
        buf.decay(dt);
        self.tick_director(dt, w, h);
        self.tick_bolts(dt, h, buf);
        self.tick_blasts(dt, buf);
        self.tick_sparks(dt, w, h, buf);
    }

    fn tick_director(&mut self, dt: f32, w: f32, h: f32) {
        let mut spawn = false;
        let mut end_burst = false;
        let mut begin_burst = false;
        match &mut self.mode {
            Mode::Quiet { left } => {
                *left -= dt;
                if *left <= 0.0 {
                    begin_burst = true;
                }
            }
            Mode::Burst { left, wait } => {
                *wait -= dt;
                if *wait <= 0.0 && *left > 0 {
                    spawn = true;
                    *left -= 1;
                    *wait = GAP_MIN + fastrand::f32() * GAP_EXTRA;
                    if *left == 0 {
                        end_burst = true;
                    }
                }
            }
        }
        if begin_burst {
            self.mode = Mode::Burst {
                left: 1 + fastrand::u8(0..STRIKES_MAX),
                wait: 0.0,
            };
        }
        if spawn {
            let forbidden = self.hot.xs();
            let bolt = Bolt::spawn(w, h, &forbidden);
            self.hot.mark(&bolt, w);
            self.bolts.push(bolt);
        }
        if end_burst {
            self.hot.age();
            self.mode = Mode::Quiet {
                left: QUIET_MIN + fastrand::f32() * QUIET_EXTRA,
            };
        }
    }

    fn tick_bolts(&mut self, dt: f32, h: f32, buf: &mut FrameBuffer) {
        for bolt in &mut self.bolts {
            for hit in bolt.grow(dt) {
                self.blasts.push(Blast::from_strike(hit, h));
            }
            bolt.paint(buf);
        }
        self.bolts.retain(|b| !b.is_dead());
    }

    fn tick_blasts(&mut self, dt: f32, buf: &mut FrameBuffer) {
        let ground = buf.height() as f32 - 1.0;
        for blast in &mut self.blasts {
            blast.age += dt;
            let p = blast.power;
            let core_amt = (-blast.age * 5.4).exp() * 1.2 * p;
            let core_r = (5.0 + blast.age * 18.0) * p.sqrt().clamp(0.7, 1.4);
            buf.stamp_disk(blast.x, blast.y, core_r, core_amt);
            buf.stamp_disk(blast.x, blast.y, core_r * 0.42, core_amt * 0.85);

            let ring_r = 5.0 + blast.age * (58.0 + 16.0 * p);
            let ring_amt = (1.0 - blast.age / 0.5).clamp(0.0, 1.0);
            if ring_amt > 0.02 {
                buf.stamp_ring(
                    blast.x,
                    blast.y,
                    ring_r,
                    1.5 + 0.5 * p,
                    0.9 * ring_amt * p.min(1.25),
                );
                buf.stamp_ring(
                    blast.x,
                    blast.y,
                    ring_r * 0.55,
                    1.1,
                    0.35 * ring_amt * p.min(1.1),
                );
            }

            for particle in &mut blast.particles {
                particle.vy += 160.0 * dt;
                particle.step(dt);
                if particle.y > ground {
                    particle.y = ground;
                    particle.vy = 0.0;
                    particle.vx *= 0.72;
                    particle.life -= dt * 2.5;
                }
                let t = particle.life_t();
                buf.stamp_disk(particle.x, particle.y, 0.7 + 0.45 * t, 0.7 * t);
            }
            blast
                .particles
                .retain(|particle| particle.life > 0.0 && particle.y <= ground + 0.5);
        }
        self.blasts.retain(|b| b.age < 0.65);
    }

    fn tick_sparks(&mut self, dt: f32, w: f32, h: f32, buf: &mut FrameBuffer) {
        let busy =
            matches!(self.mode, Mode::Burst { .. }) || self.bolts.iter().any(Bolt::still_falling);
        let rate = if busy { 10.0 } else { 22.0 };
        let mut acc = rate * dt;
        while acc > 0.0 {
            if fastrand::f32() < acc.min(1.0) {
                let life = 0.55 + fastrand::f32() * 0.9;
                self.sparks.push(Particle {
                    x: fastrand::f32() * w,
                    y: fastrand::f32() * h * 0.12,
                    vx: 0.0,
                    vy: 22.0 + fastrand::f32() * 42.0,
                    life,
                    max_life: life,
                });
            }
            acc -= 1.0;
        }

        for spark in &mut self.sparks {
            spark.step(dt);
            let t = spark.life_t();
            for i in 0..5 {
                let fade = 1.0 - i as f32 / 5.0;
                buf.stamp_disk(spark.x, spark.y - i as f32 * 1.15, 0.55, 0.16 * t * fade);
            }
        }
        self.sparks
            .retain(|s| s.life > 0.0 && s.y < h + 2.0 && s.x >= 0.0 && s.x < w);
    }
}

impl Particle {
    fn step(&mut self, dt: f32) {
        self.x += self.vx * dt;
        self.y += self.vy * dt;
        self.life -= dt;
    }

    fn life_t(&self) -> f32 {
        (self.life / self.max_life).clamp(0.0, 1.0)
    }
}

impl Blast {
    fn from_strike(hit: Strike, height: f32) -> Self {
        let y = height - 1.0;
        let n = (14.0 + hit.thickness * 12.0) as usize + fastrand::usize(0..8);
        let mut particles = Vec::with_capacity(n);
        for _ in 0..n {
            let side = if fastrand::bool() { 1.0 } else { -1.0 };
            let speed = 16.0 + fastrand::f32() * 42.0;
            let hop = 6.0 + fastrand::f32() * 22.0;
            let life = 0.22 + fastrand::f32() * 0.32;
            particles.push(Particle {
                x: hit.at.x + (fastrand::f32() - 0.5) * 1.5,
                y,
                vx: side * speed,
                vy: -hop,
                life,
                max_life: life,
            });
        }
        Self {
            x: hit.at.x,
            y,
            age: 0.0,
            power: (hit.thickness / 1.25).clamp(0.4, 1.85),
            particles,
        }
    }
}

impl Hotspots {
    fn xs(&self) -> Vec<f32> {
        self.spots.iter().map(|h| h.x).collect()
    }

    fn mark(&mut self, bolt: &Bolt, width: f32) {
        let radius = crate::lightning::exclusion_radius(width);
        for x in bolt.strike_xs() {
            if self.spots.iter().any(|h| (h.x - x).abs() < radius * 0.45) {
                continue;
            }
            self.spots.push(Hotspot {
                x,
                packs_left: HOT_PACKS,
            });
        }
    }

    fn age(&mut self) {
        for h in &mut self.spots {
            h.packs_left = h.packs_left.saturating_sub(1);
        }
        self.spots.retain(|h| h.packs_left > 0);
    }

    fn clear(&mut self) {
        self.spots.clear();
    }
}
