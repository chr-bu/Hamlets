//! Turns the state of the simulation into a list of things to draw.
mod beasts;
mod folk;
mod land;
mod light;

use super::mesh::M;
use super::*;
use crate::sim::*;
use crate::util::*;
use glam::{Vec2, vec2, vec4};

fn look_at(eye: Vec3, to: Vec3, up: Vec3) -> Mat4 {
    let f = (to - eye).normalize();
    let r = f.cross(up).normalize();
    let u = r.cross(f);
    Mat4::from_cols(vec4(r.x, u.x, -f.x, 0.0), vec4(r.y, u.y, -f.y, 0.0), vec4(r.z, u.z, -f.z, 0.0), vec4(-r.dot(eye), -u.dot(eye), f.dot(eye), 1.0))
}
/// Infinite far plane with depth 1 at `near` and 0 at infinity, for even precision.
fn perspective(fov: f32, aspect: f32, near: f32) -> Mat4 {
    let k = 1.0 / (fov * 0.5).tan();
    Mat4::from_cols(vec4(k / aspect, 0.0, 0.0, 0.0), vec4(0.0, k, 0.0, 0.0), vec4(0.0, 0.0, 0.0, -1.0), vec4(0.0, 0.0, near, 0.0))
}
fn ortho(l: f32, r: f32, b: f32, t: f32, n: f32, f: f32) -> Mat4 {
    Mat4::from_cols(vec4(2.0 / (r - l), 0.0, 0.0, 0.0), vec4(0.0, 2.0 / (t - b), 0.0, 0.0), vec4(0.0, 0.0, 1.0 / (n - f), 0.0), vec4((l + r) / (l - r), (t + b) / (b - t), n / (n - f), 1.0))
}

#[derive(Clone)]
pub struct Camera {
    pub at: Vec2,
    pub y: f32,
    pub yaw: f32,
    pub dist: f32,
    pub tilt: f32, // extra pitch chosen by the player
}

impl Camera {
    pub fn pitch(&self) -> f32 {
        let far = sstep(12.0, 420.0, self.dist);
        (lerp(0.36, 1.02, far) + self.tilt).clamp(0.08, 1.5)
    }
    pub fn eye(&self, w: &crate::world::World) -> Vec3 {
        let p = self.pitch();
        let back = vec2(self.yaw.sin(), self.yaw.cos());
        let f = vec3(self.at.x, self.y + 1.0, self.at.y);
        let mut e = f + vec3(back.x * p.cos(), p.sin(), back.y * p.cos()) * self.dist;
        let g = w.h(vec2(e.x, e.z)).max(0.0) + 1.6;
        e.y = e.y.max(g);
        e
    }
    pub fn matrix(&self, w: &crate::world::World, aspect: f32) -> (Mat4, Vec3) {
        let e = self.eye(w);
        let f = vec3(self.at.x, self.y + 1.0, self.at.y);
        let v = look_at(e, f, Vec3::Y);
        let fov: f32 = if aspect > 2.4 { 0.50 } else { 0.62 };
        (perspective(fov, aspect, 0.4) * v, e)
    }
}

pub struct Flock {
    pub c: Vec3,
    pub dir: f32,
    pub n: u32,
    pub life: f32,
    pub up: f32,
    pub gull: bool,
}

/// Things that exist only to be looked at.
#[derive(Default)]
pub struct Decor {
    pub flocks: Vec<Flock>,
    pub time: f32,
    pub rng: Option<Rng>,
    pub rocks: Vec<(Vec2, f32)>,
    pub fences: Vec<(Vec2, f32)>,
    pub walk: Vec<f32>, // gait phase by person
    pub pace: Vec<f32>, // how fast they have been walking lately, m/s; less than nothing if not known yet
    pub trains: std::collections::HashMap<u32, Vec<folk::Wagon>>, // the carts behind each host
    pub beast_walk: Vec<f32>,
    pub bushes: Vec<(Vec2, f32)>,
    pub wind: f32,  // strength: 0.3 a breath, 1 fresh, 1.4 stormy
    pub blown: f32, // how far the air has moved, m
    pub splashes: Vec<(Vec2, f32)>,
    pub arrows: Vec<(Vec2, Vec2, f32)>,
    pub doors: std::collections::HashMap<(usize, usize), f32>, // how far gates stand open, 0 to 1
}

/// A ram strikes once in this many seconds.
pub const STROKE: f32 = 2.1;
/// How far the ram is drawn back, in metres: slowly, and then it goes home.
fn drawn_back(t: f32) -> f32 {
    let k = (t / STROKE).fract();
    1.1 * if k < 0.72 { sstep(0.08, 0.72, k) } else { 1.0 - ((k - 0.72) / 0.28).powi(2) }
}

fn rgb(c: [u8; 3]) -> [u8; 4] {
    [c[0], c[1], c[2], 255]
}
const SKINS: [[u8; 3]; 5] = [[236, 196, 164], [226, 178, 142], [204, 152, 114], [168, 118, 84], [240, 206, 180]];
const CLOTH: [[u8; 3]; 14] = [
    [150, 72, 56], [92, 112, 74], [186, 150, 92], [96, 92, 124], [178, 104, 62], [120, 86, 64], [84, 122, 128], [196, 178, 140],
    [138, 116, 58], [116, 66, 80], [164, 144, 118], [70, 92, 104], [190, 122, 84], [142, 148, 110],
];
const TROUSER: [[u8; 3]; 5] = [[96, 78, 60], [74, 68, 66], [118, 100, 76], [84, 88, 84], [66, 56, 52]];
const WALL: [[u8; 3]; 6] = [[232, 220, 192], [224, 204, 168], [214, 186, 146], [236, 230, 214], [222, 196, 172], [206, 206, 186]];
const ROOF: [[u8; 3]; 6] = [[172, 138, 84], [158, 118, 74], [186, 152, 96], [142, 100, 72], [150, 128, 92], [164, 96, 66]];

fn mix3(a: Vec3, b: Vec3, t: f32) -> Vec3 {
    a.lerp(b, t.clamp(0.0, 1.0))
}

impl Decor {
    pub fn new(s: &Sim) -> Decor {
        let mut r = Rng::new(s.world.seed as u64 + 5);
        let mut d = Decor::default();
        for _ in 0..60000 {
            let p = vec2(r.range(10.0, 1010.0), r.range(10.0, 1010.0));
            let h = s.world.h(p);
            if h < 0.2 || s.world.occ_at(p) != 0 || s.world.is_water(p) {
                continue;
            }
            let sl = s.world.slope(p);
            if r.chance(sstep(0.25, 0.8, sl) * 0.10 + sstep(24.0, 40.0, h) * 0.12 + 0.012) {
                d.rocks.push((p, r.range(0.3, 1.0) * (1.0 + sl)));
            } else if h > 1.2 && h < 26.0 && sl < 0.35 && s.world.wear_at(p) < 0.05 && r.chance(0.09 * sstep(0.45, 0.7, fbm(p.x * 0.03, p.y * 0.03, 3, 77))) {
                d.bushes.push((p, r.range(0.7, 1.35)));
            }
        }
        for v in &s.villages {
            // Hurdles round the sheepfold, with a gap to go in and out.
            for k in 0..30 {
                let a = k as f32 / 32.0 * 6.283;
                let p = v.pasture + Vec2::from_angle(a) * 8.2;
                if !s.world.is_water(p) && s.world.wear_at(p) < 0.4 && v.pasture != v.c {
                    d.fences.push((p, -a));
                }
            }
        }
        d.rng = Some(r);
        d
    }

    pub fn update(&mut self, s: &mut Sim, dt: f32, cam: &Camera) {
        self.time += dt;
        let t = self.time;
        let aim = 0.5 + 0.35 * s.cloud + 0.3 * s.wet + 0.16 * (t * 0.043).sin() + 0.12 * (t * 0.101 + 2.0).sin();
        let aim = if s.sky == Sky::Mist { 0.25 } else { aim.clamp(0.25, 1.35) };
        self.wind = if self.wind == 0.0 { aim } else { self.wind + (aim - self.wind) * (dt * 0.25).min(1.0) };
        self.blown = (self.blown + dt * (1.5 + 6.0 * self.wind)) % 20000.0;
        let r = self.rng.get_or_insert_with(|| Rng::new(1));
        for p in s.startled.drain(..) {
            if (p - cam.at).length() < 160.0 && self.flocks.len() < 9 {
                let y = s.world.h(p) + 4.0;
                self.flocks.push(Flock { c: vec3(p.x, y, p.y), dir: r.f() * 6.28, n: 5 + r.below(8) as u32, life: 16.0, up: 2.6, gull: false });
            }
        }
        let near = 60.0 + cam.dist;
        self.splashes.extend(s.wild.splashes.drain(..).filter(|p| (*p - cam.at).length() < near).map(|p| (p, 0.0)));
        self.arrows.extend(s.wild.shots.drain(..).map(|(a, b)| (a, b, 0.0)));
        self.splashes.iter_mut().for_each(|p| p.1 += dt);
        self.splashes.retain(|p| p.1 < 1.0);
        self.arrows.iter_mut().for_each(|a| a.2 += dt * 26.0 / (a.1 - a.0).length().max(1.0));
        self.arrows.retain(|a| a.2 < 1.6);
        let day = (6.0..20.0).contains(&s.hour());
        if day && self.flocks.len() < 7 && r.chance(dt * 0.25) {
            let p = cam.at + Vec2::from_angle(r.f() * 6.28) * (30.0 + r.f() * (60.0 + cam.dist));
            let h = s.world.h(p);
            let gull = false; // gulls and crows are real ones now
            if h > 1.0 { self.flocks.push(Flock { c: vec3(p.x, h.max(0.0) + 10.0 + r.f() * 10.0, p.y), dir: r.f() * 6.28, n: if gull { 3 + r.below(6) as u32 } else { 6 + r.below(14) as u32 }, life: 45.0, up: 0.0, gull }); }
        }
        let t = self.time;
        for f in &mut self.flocks {
            f.life -= dt;
            f.up *= 1.0 - dt * 0.35;
            f.dir += (t * 0.31 + f.n as f32).sin() * dt * if f.gull { 0.5 } else { 0.25 };
            let v = if f.gull { 4.0 } else { 6.5 };
            f.c += vec3(f.dir.sin() * v, f.up, f.dir.cos() * v) * dt;
            let low = s.world.h(vec2(f.c.x, f.c.z)).max(0.0) + 7.5;
            f.c.y += (low - f.c.y).max(0.0) * dt * 2.0;
        }
        self.flocks.retain(|f| f.life > 0.0);
    }
}

/// Sun height and direction for an hour of the day; days are longer in summer.
fn sun_at(day: f32) -> (Vec3, f32) {
    let year = (day % YEAR) / YEAR;
    let len = 0.57 + 0.13 * ((year - 0.125) * 6.2832).sin();
    let h = day.fract();
    let x = (h - 0.5) / len; // -0.5 at sunrise, 0.5 at sunset
    let alt = (x * std::f32::consts::PI).cos();
    let top = 0.82 + 0.22 * ((year - 0.125) * 6.2832).sin();
    let el = alt * top;
    let az = x * 2.9 + 0.35;
    (vec3(-az.sin() * el.cos(), el.sin(), az.cos() * el.cos() * 0.75 + 0.15).normalize(), el)
}

/// The same gusts as `wind` in shader.wgsl.
fn gust(p: Vec2, blown: f32, strength: f32) -> f32 {
    let fr = |x: f32| x - x.floor();
    let h1 = |x: f32, y: f32| {
        let q = vec3(fr(x * 0.1031), fr(y * 0.1031), fr(x * 0.1031));
        let q = q + q.dot(vec3(q.y, q.z, q.x) + 33.33);
        fr((q.x + q.y) * q.z)
    };
    let vn = |x: f32, y: f32| {
        let (i, j) = (x.floor(), y.floor());
        let s = |f: f32| f * f * (3.0 - 2.0 * f);
        let (u, v) = (s(x - i), s(y - j));
        lerp(lerp(h1(i, j), h1(i + 1.0, j), u), lerp(h1(i, j + 1.0), h1(i + 1.0, j + 1.0), u), v)
    };
    let wd = vec2(0.894, 0.447);
    let q = p - wd * blown;
    let front = vn(q.dot(wd) * 0.055, q.dot(vec2(-wd.y, wd.x)) * 0.02);
    strength * (0.22 + 1.15 * front * front + 0.3 * vn(q.x * 0.17, q.y * 0.17))
}

/// Model, size and colours of an animal.
fn look(a: &Animal, tint: impl Fn([f32; 3], f32) -> [u8; 4], sh: f32, day: f32) -> (M, f32, [u8; 4], [u8; 4], [u8; 4]) {
    let own = |m: M, k: f32, c: [f32; 3]| (m, k, tint(c, sh), tint(c, sh), tint([c[0] * 0.6, c[1] * 0.6, c[2] * 0.6], sh));
    match a.sp {
        Sp::Deer => own(if a.female || a.age(day) < 0.9 { M::Hind } else { M::Deer }, if a.female { 0.97 } else { 1.06 }, [162.0, 112.0, 70.0]),
        Sp::Boar => own(M::Boar, 0.95, if a.age(day) < 0.6 { [168.0, 120.0, 78.0] } else { [84.0, 68.0, 58.0] }),
        Sp::Hare => own(M::Hare, 0.46, [156.0, 126.0, 94.0]),
        Sp::Fox => own(M::Fox, 0.62, [208.0, 104.0, 44.0]),
        Sp::Wolf => (M::Wolf, 1.04, tint([128.0, 122.0, 116.0], sh), tint([172.0, 164.0, 152.0], sh), [255; 4]),
        Sp::Dog => {
            let (c, d) = [([52.0, 46.0, 44.0], [236.0, 232.0, 224.0]), ([150.0, 104.0, 64.0], [232.0, 222.0, 204.0]), ([206.0, 178.0, 134.0], [226.0, 208.0, 174.0])][a.shade as usize % 3];
            (M::Wolf, 0.72, tint(c, sh), tint(d, sh), [255; 4])
        }
        Sp::Bear => own(M::Bear, 1.15, [104.0, 72.0, 50.0]),
        Sp::Duck => (M::Duck, 1.05, tint(if a.female { [150.0, 118.0, 84.0] } else { [176.0, 170.0, 162.0] }, sh), tint(if a.female { [140.0, 108.0, 76.0] } else { [30.0, 104.0, 70.0] }, sh), [92, 84, 80, 255]),
        Sp::Heron => (M::Heron, 1.15, tint([164.0, 174.0, 186.0], sh), [232, 234, 236, 255], [70, 78, 92, 255]),
        Sp::Eagle => (M::Eagle, 1.2, tint([104.0, 76.0, 52.0], sh), tint([206.0, 178.0, 130.0], sh), [62, 46, 36, 255]),
        Sp::Crow => (M::Gull, 1.0, [48, 46, 52, 255], [40, 38, 44, 255], [38, 36, 44, 255]),
        Sp::Gull => (M::Gull, 1.15, [236, 238, 240, 255], [250, 250, 250, 255], [96, 100, 108, 255]),
        Sp::Hen => {
            let c = [[232.0, 226.0, 214.0], [176.0, 98.0, 52.0], [84.0, 66.0, 56.0]][a.shade as usize % 3];
            (M::Hen, 1.15, tint(c, sh), tint(c, sh), [54, 60, 52, 255])
        }
        Sp::Seal => own(M::Seal, 1.75, [134.0, 128.0, 120.0]),
        Sp::Dolphin => own(M::Dolphin, 2.6, [92.0, 106.0, 122.0]),
        Sp::Whale => own(M::Whale, 13.0, [66.0, 76.0, 88.0]),
    }
}

pub struct Extra {
    /// The realm of whoever is looking.
    pub me: u8,
    pub borders: f32,
    pub alpha: f32,
    /// How many times further than on a small graphics chip things keep their detail.
    pub reach: f32,
}

/// A picture in the making: what is looked at and from where, and everything found to be in it.
struct View<'a> {
    s: &'a Sim,
    x: &'a Extra,
    cam: &'a Camera,
    fr: Frustum,
    eye: Vec3,
    focus: Vec3,
    /// Seconds, for whatever moves by itself; seconds since the last picture; and the day of the year.
    t: f32,
    dt: f32,
    y: f32,
    night: f32,
    batches: Vec<Vec<Inst>>,
    puffs: Vec<[f32; 8]>,
    lights: Vec<(f32, [Vec4; 2])>, // with how far away they are
}
impl View<'_> {
    fn put(&mut self, m: M, i: Inst) {
        self.batches[m as usize].push(i);
    }
    fn ground(&self, p: Vec2) -> Vec3 {
        vec3(p.x, self.s.world.h(p), p.y)
    }
    /// Shadows of things just outside the picture still fall into it.
    fn sees(&self, p: Vec3, r: f32) -> bool {
        self.fr.sees(p, r + 14.0)
    }
    fn far(&self, d: f32) -> f32 {
        (d * self.x.reach).min(1500.0)
    }
    fn fire(&mut self, p: Vec3, k: f32, d: f32) {
        let t = self.t;
        for kind in [1.0, 2.0, 0.0] {
            self.puffs.push([p.x, p.y + if kind == 0.0 { 1.2 * k } else { 0.0 }, p.z, kind, if kind == 0.0 { 0.5 } else { 1.0 }, p.x * 0.1, k.sqrt() * 1.1, 0.0]);
        }
        let fl = 1.0 + (t * 11.0).sin() * 0.06 + (t * 17.3).sin() * 0.05;
        self.lights.push((d * 0.5, [vec4(p.x, p.y + 1.2, p.z, 13.0 + 11.0 * k), vec4(2.5, 1.2, 0.42, 0.0) * fl * k.sqrt()]));
    }
}
fn plain(p: Vec3, yaw: f32, s: Vec3, an: u32) -> Inst {
    Inst { p, yaw, s, ph: 0.0, c1: [255; 4], c2: [255; 4], c3: [255; 4], an }
}

/// Everything there is to see, found anew for every picture.
pub fn build(s: &Sim, d: &mut Decor, cam: &Camera, size: (u32, u32), dt: f32, x: &Extra) -> Scene {
    let (vp, eye) = cam.matrix(&s.world, size.0 as f32 / size.1 as f32);
    let mut g = light::globals(s, d, cam, size, vp, eye, x);
    let mut pic = View {
        s, x, cam, eye, dt,
        fr: Frustum::new(&vp),
        focus: vec3(cam.at.x, cam.y, cam.at.y),
        t: d.time,
        y: s.day % YEAR,
        night: g.sunc.w,
        batches: vec![vec![]; M::ALL.len()],
        puffs: vec![],
        lights: vec![],
    };
    land::trees(&mut pic, d);
    land::odds(&mut pic, d);
    land::buildings(&mut pic);
    land::walls(&mut pic, d);
    land::greens(&mut pic);
    land::crops(&mut pic);
    beasts::sheep(&mut pic, d);
    beasts::wildlife(&mut pic);
    beasts::carcasses(&mut pic);
    beasts::dropped(&mut pic);
    beasts::shoals(&mut pic);
    beasts::in_the_air(&mut pic, d);
    beasts::butterflies(&mut pic);
    beasts::flocks(&mut pic, d);
    let crew = folk::rams(&mut pic, d);
    folk::people(&mut pic, d, &crew);
    folk::camps(&mut pic);
    folk::trains(&mut pic, d);
    let View { batches, puffs, mut lights, .. } = pic;
    lights.sort_by(|a, b| a.0.total_cmp(&b.0));
    lights.truncate(32);
    for (k, l) in lights.iter().enumerate() {
        g.lights[k] = l.1;
    }
    g.grass2.w = lights.len() as f32;
    Scene { g, batches, puffs, grass: cam.dist < if x.reach > 1.0 { 540.0 } else { 270.0 } }
}
