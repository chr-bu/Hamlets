//! What the player is doing: camera, selection, orders, saving.
use crate::gfx::scene::{Camera, Decor};
pub use crate::save::*;
use crate::sim::*;
use crate::util::*;
use glam::{Mat4, Vec2, Vec3, vec2, vec3, vec4};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sel {
    None,
    Person(Pid),
    House(u32),
    Village(usize),
    Host(u32),
    Animal(u32),
    Shoal(usize),
    Wildlife,
    Retinue,
    Trade,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Voyage {
    pub seed: u32,
    pub tack: u32, // how many other lands were looked at
    pub rivals: Rivals,
    pub lead: Option<Pid>,
    /// Where to on the chart, if there is one, and who stays behind to look after this island.
    pub to: Option<usize>,
    pub steward: Option<Pid>,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Title,
    Play,
    Menu,
}

pub struct Game {
    pub sim: Sim,
    pub decor: Decor,
    pub cam: Camera,
    pub goal: Camera,
    pub vp: Mat4,
    pub eye: Vec3,
    pub size: Vec2,
    pub sel: Sel,
    pub active: Option<u32>,
    pub follow: bool,
    pub speed: f32,
    pub paused: bool,
    pub acc: f32,
    pub mode: Mode,
    pub all_news: bool,
    pub news: bool,
    pub help: bool,
    pub borders: bool,
    pub ask: Option<(usize, Vec2)>, // village the player right-clicked, and where
    pub toast: Option<(String, f32)>,
    pub ping: Option<(Vec2, f32)>,
    pub won_seen: bool,
    /// The plan for a voyage while the player makes up their mind: which land, how the lords there behave, and who leads.
    pub voyage: Option<Voyage>,
    /// Looking at the chart without going anywhere: which island was clicked.
    pub look: Option<usize>,
    /// The land is lost, and the player has not said yet what to do about it.
    pub fallen: bool,
    pub lost_seen: bool,
    pub names: Vec<(Vec2, Vec2, Sel)>, // where the names of villages, captains and spies are on the screen, to be clicked
    pub fresh_land: bool, // the renderer must reload the ground
    pub splat_age: f32,
    pub since_save: f32,
    pub new_seed: u32,
    pub new_rivals: Rivals,
    pub new_lord: u8,
    pub mini: Option<egui::TextureHandle>,
    pub quit: bool,
    pub music: bool,
    pub sound: bool,
    pub scale: f32,
    pub seen: f32,
    /// The realm that is played at this screen.
    pub me: u8,
    /// Scenery resolution as a share of the screen's, and what it has been lowered to for now.
    pub sharp: f32,
    pub sharp_now: f32,
    /// Lower the resolution by itself when the game is slow.
    pub ease: bool,
    /// Thinner grass and coarser shadows.
    pub light: bool,
    /// Height the Chronicle was dragged to, or 0 to fit what is in it.
    pub log: f32,
}

pub const MAC: bool = cfg!(target_os = "macos");

impl Game {
    pub fn new(sim: Sim) -> Game {
        let v = sim.villages.iter().find(|v| v.realm == sim.first()).unwrap_or(&sim.villages[0]);
        let at = v.c;
        let cam = Camera { at, y: sim.world.h(at), yaw: 0.7, dist: 75.0, tilt: 0.0 };
        let decor = Decor::new(&sim);
        let active = sim.hosts.iter().find(|h| h.realm == sim.first()).map(|h| h.id);
        let won_seen = sim.won;
        let (seen, me) = (sim.day, sim.first());
        Game {
            me, sim, decor, goal: cam.clone(), cam, vp: Mat4::IDENTITY, eye: Vec3::ZERO, size: vec2(1.0, 1.0), sel: Sel::None, active, follow: false, speed: 1.0, paused: false,
            acc: 0.0, mode: Mode::Title, all_news: false, news: true, help: false, borders: true, ask: None, toast: None, ping: None, won_seen, voyage: None, look: None, fallen: false, lost_seen: false, names: vec![], fresh_land: true,
            splat_age: 0.0, since_save: 0.0, new_seed: 0, new_rivals: Rivals::Contested, new_lord: me, mini: None, quit: false, music: true, sound: true, scale: if MAC { 1.0 } else { 1.1 }, seen,
            sharp: if MAC { 0.7 } else { 1.0 }, sharp_now: 1.0, ease: MAC, light: MAC, log: 0.0,
        }
    }

    /// Swap in another land but keep the player's settings.
    pub fn enter(&mut self, sim: Sim) {
        let mut g = Game::new(sim);
        (g.music, g.sound, g.scale, g.size, g.news, g.borders) = (self.music, self.sound, self.scale, self.size, self.news, self.borders);
        (g.sharp, g.sharp_now, g.ease, g.light, g.log) = (self.sharp, self.sharp_now, self.ease, self.light, self.log);
        g.mode = Mode::Play;
        *self = g;
    }

    /// Open the choice between sailing on and staying.
    pub fn plan_voyage(&mut self) {
        let (go, stay) = self.sim.retinue();
        let steward = stay.first().or(go.last().filter(|_| go.len() > 1)).copied().filter(|_| self.sim.chart.on());
        let lead = self.active.and_then(|a| self.sim.host(a)).map(|h| h.captain).filter(|c| go.contains(c) && Some(*c) != steward).or(go.first().copied());
        self.voyage = Some(Voyage { seed: self.sim.course(0), tack: 0, rivals: self.sim.rivals, lead, to: self.sim.chart.choices().first().copied(), steward });
        self.look = None;
        self.won_seen = true;
    }
    /// The same land once more, from the first day.
    pub fn try_again(&mut self) {
        let s = Sim::led_by(self.me, self.sim.world.seed, self.sim.rivals);
        self.enter(s);
    }
    /// Back to the island they came from, which was kept when they sailed.
    pub fn turn_back(&mut self) -> Result<(), String> {
        let old = std::fs::read(save_path().with_extension("previous")).map_err(|e| e.to_string()).and_then(|b| decode(&b))?;
        if old.saga.isles.len() + 1 != self.sim.saga.isles.len() || self.sim.saga.isles.last().is_none_or(|i| i.seed != old.world.seed) {
            return Err("it is another land".into());
        }
        self.enter(old);
        Ok(())
    }
    pub fn stay(&mut self) {
        self.command(Command::Peace);
        (self.voyage, self.look) = (None, None);
    }
    pub fn sail(&mut self) {
        let Some(v) = self.voyage.take() else { return };
        let s = match v.to {
            Some(i) => self.sim.sail_to(i, v.lead, v.steward),
            None => self.sim.set_sail(v.seed, v.rivals, v.lead),
        };
        self.enter(s);
        self.new_seed = self.sim.world.seed;
        self.new_rivals = v.rivals;
    }

    /// The player's settings, one to a line. They are kept beside the save.
    pub fn settings(&self) -> String {
        format!("music {}\nsound {}\nborders {}\ntext {:.2}\nsharpness {:.2}\nease {}\nlight {}\nchronicle {:.0}\n", self.music, self.sound, self.borders, self.scale, self.sharp, self.ease, self.light, self.log)
    }
    /// Anything missing or unreadable keeps the value it has.
    pub fn use_settings(&mut self, s: &str) {
        for (k, v) in s.lines().filter_map(|l| l.split_once(' ')) {
            let yes = |b: &mut bool| *b = v.parse().unwrap_or(*b);
            let num = |f: &mut f32, lo: f32, hi: f32| *f = v.parse().ok().filter(|x: &f32| x.is_finite()).map_or(*f, |x| x.clamp(lo, hi));
            match k {
                "music" => yes(&mut self.music),
                "sound" => yes(&mut self.sound),
                "borders" => yes(&mut self.borders),
                "text" => num(&mut self.scale, 0.6, 2.5),
                "sharpness" => num(&mut self.sharp, 0.4, 1.0),
                "ease" => yes(&mut self.ease),
                "light" => yes(&mut self.light),
                "chronicle" => num(&mut self.log, 0.0, 3000.0),
                _ => {}
            }
        }
    }

    pub fn save(&mut self, wait: bool) {
        self.since_save = 0.0;
        let data = match encode(&self.sim) {
            Ok(d) => d,
            Err(e) => return self.say(format!("Could not save: {e}")),
        };
        let job = move || -> std::io::Result<()> {
            let p = save_path();
            std::fs::create_dir_all(p.parent().unwrap())?;
            let tmp = p.with_extension("tmp");
            std::fs::write(&tmp, data)?;
            std::fs::rename(tmp, p)
        };
        if wait {
            match job() {
                Ok(()) => self.say("Saved."),
                Err(e) => self.say(format!("Could not save: {e}")),
            }
        } else {
            std::thread::spawn(move || {
                if let Err(e) = job() {
                    eprintln!("autosave failed: {e}");
                }
            });
        }
    }
    pub fn load() -> Result<Sim, String> {
        decode(&std::fs::read(save_path()).map_err(|e| e.to_string())?)
    }
    /// Before a new land replaces the saved one, keep the old one beside it.
    pub fn keep_old_save() {
        let p = save_path();
        if p.exists() {
            let _ = std::fs::rename(&p, p.with_extension("previous"));
        }
    }

    pub fn say(&mut self, s: impl Into<String>) {
        self.toast = Some((s.into(), 4.0));
    }

    pub fn update(&mut self, dt: f32) {
        let run = if self.paused || self.mode == Mode::Menu || self.voyage.is_some() || self.look.is_some() || self.fallen { 0.0 } else { self.speed };
        self.acc += dt.min(0.1) * run;
        let t = std::time::Instant::now();
        while self.acc >= DT {
            self.sim.tick();
            self.acc -= DT;
            if t.elapsed().as_millis() > 14 {
                self.acc = self.acc.min(DT);
            }
        }
        let c = self.cam.clone();
        self.decor.update(&mut self.sim, dt * if run > 0.0 { run.min(2.0) } else { 0.0 }, &c);
        if self.mode == Mode::Title {
            self.goal.yaw += dt * 0.035;
            self.goal.dist = 95.0;
        } else {
            self.since_save += dt;
            if self.since_save > 300.0 {
                self.save(false);
            }
        }
        if let Sel::Person(p) = self.sel {
            if self.follow && self.sim.out_of_sight(self.me, p) {
                self.follow = false;
                self.say(format!("{} is out of sight.", self.sim.p(p).name));
            }
        }
        if self.follow {
            match self.sel {
                Sel::Person(p) => self.goal.at = self.sim.p(p).pos,
                Sel::Host(h) => {
                    if let Some(h) = self.sim.host(h) {
                        self.goal.at = h.pos;
                    }
                }
                Sel::Animal(a) => {
                    if let Some(a) = self.sim.wild.get(a) {
                        self.goal.at = a.pos;
                    }
                }
                Sel::Shoal(k) => self.goal.at = self.sim.wild.shoals[k].pos,
                _ => self.follow = false,
            }
        }
        if let Sel::Animal(a) = self.sel {
            if self.sim.wild.get(a).is_none() {
                let how = self.sim.wild.fates.iter().rev().find(|f| f.0 == a).map(|f| f.1.clone());
                self.say(how.unwrap_or("It is gone.".into()));
                (self.sel, self.follow) = (Sel::None, false);
            }
        }
        if self.active.is_none_or(|a| self.sim.host(a).is_none_or(|h| h.realm != self.me)) {
            self.active = self.sim.banners(self.me).next().map(|h| h.id);
        }
        if let Sel::Host(h) = self.sel {
            if self.sim.host(h).is_none_or(|h| !self.sim.sees_host(self.me, h)) {
                self.sel = Sel::None;
            }
        }
        if self.sim.won && !self.won_seen && self.mode == Mode::Play {
            self.plan_voyage();
        }
        if self.sim.lost(self.me) && !self.lost_seen && self.mode == Mode::Play {
            (self.fallen, self.lost_seen) = (true, true);
            self.voyage = None;
        }
        if let Some(t) = &mut self.toast {
            t.1 -= dt;
            if t.1 < 0.0 {
                self.toast = None;
            }
        }
        if let Some(p) = &mut self.ping {
            p.1 -= dt;
            if p.1 < 0.0 {
                self.ping = None;
            }
        }
        // Ease the camera, up in the air if it follows a bird.
        let lift = match self.sel {
            Sel::Animal(a) if self.follow => self.sim.wild.get(a).map_or(0.0, |a| a.y.max(0.0)),
            _ => 0.0,
        };
        let g = &mut self.goal;
        g.at = g.at.clamp(Vec2::splat(20.0), Vec2::splat(1004.0));
        g.dist = g.dist.clamp(5.0, 900.0);
        g.tilt = g.tilt.clamp(-0.7, 0.7);
        g.y = self.sim.world.h(g.at).max(0.0) + lift;
        let k = 1.0 - (-dt * 9.0).exp();
        let c = &mut self.cam;
        c.at = c.at.lerp(g.at, k);
        c.y = lerp(c.y, g.y, 1.0 - (-dt * 4.0).exp());
        c.yaw = lerp(c.yaw, g.yaw, k);
        c.dist = lerp(c.dist, g.dist, k);
        c.tilt = lerp(c.tilt, g.tilt, k);
        let (vp, eye) = c.matrix(&self.sim.world, self.size.x / self.size.y);
        self.vp = vp;
        self.eye = eye;
    }

    pub fn pan(&mut self, d: Vec2) {
        let (s, c) = self.goal.yaw.sin_cos();
        self.goal.at += vec2(c, -s) * d.x + vec2(-s, -c) * d.y;
        self.follow = false;
    }

    /// World position to pixels.
    pub fn project(&self, p: Vec3) -> Option<Vec2> {
        let q = self.vp * vec4(p.x, p.y, p.z, 1.0);
        (q.w > 0.3).then(|| vec2(q.x / q.w * 0.5 + 0.5, 0.5 - q.y / q.w * 0.5) * self.size)
    }
    pub fn on_ground(&self, p: Vec2) -> Vec3 {
        vec3(p.x, self.sim.world.stand(p), p.y)
    }
    pub fn ground_at(&self, px: Vec2) -> Option<Vec2> {
        let n = px / self.size * vec2(2.0, -2.0) + vec2(-1.0, 1.0);
        let q = self.vp.inverse() * vec4(n.x, n.y, 0.5, 1.0);
        let d = (q.truncate() / q.w - self.eye).normalize();
        let mut t = 0.5;
        let mut p = self.eye;
        while t < 4000.0 {
            p = self.eye + d * t;
            let h = self.sim.world.h(vec2(p.x, p.z)).max(0.0);
            if p.y < h {
                // Refine between the last two steps.
                let (mut a, mut b) = (t * 0.96 - 0.3, t);
                for _ in 0..12 {
                    let m = (a + b) * 0.5;
                    let q = self.eye + d * m;
                    if q.y < self.sim.world.h(vec2(q.x, q.z)).max(0.0) { b = m } else { a = m }
                }
                p = self.eye + d * b;
                let p = vec2(p.x, p.z);
                return crate::world::World::inside(p).then_some(p);
            }
            t = t * 1.02 + 0.2;
        }
        let _ = p;
        None
    }

    /// The village, captain or spy whose name is under the pointer.
    pub fn name_at(&self, px: Vec2) -> Option<Sel> {
        self.names.iter().rev().find(|(a, b, _)| px.cmpge(*a).all() && px.cmple(*b).all()).map(|n| n.2)
    }
    pub fn pick(&self, px: Vec2) -> Sel {
        if let Some(n) = self.name_at(px) {
            return n;
        }
        let mut best: (f32, Sel) = (f32::MAX, Sel::None);
        let k = self.size.y / 1440.0;
        let unseen = self.sim.unseen(self.me);
        for &id in &self.sim.live {
            let p = self.sim.p(id);
            if p.inside || p.host.is_some_and(|h| unseen.contains(&h)) {
                continue;
            }
            let w = self.on_ground(p.pos) + Vec3::Y * if p.captain { 1.2 } else { 0.6 };
            let Some(s) = self.project(w) else { continue };
            let dist = (w - self.eye).length();
            let r = (1500.0 * k / dist).clamp(16.0 * k, 90.0 * k);
            let d = (s - px).length();
            if d < r && d + dist * 0.05 < best.0 {
                best = (d + dist * 0.05, Sel::Person(id));
            }
        }
        for a in self.sim.wild.animals.iter().filter(|a| a.act != Act::Den) {
            let g = a.pos;
            let y = self.sim.world.h(g).max(self.sim.world.river_at(g)).max(0.0) + a.y.max(0.0) + if a.sp.flies() { 0.1 } else { 0.4 };
            let w = vec3(g.x, y, g.y);
            let Some(s) = self.project(w) else { continue };
            let dist = (w - self.eye).length();
            if dist > 420.0 {
                continue;
            }
            let big = if a.sp == Sp::Whale { 6.0 } else { 1.0 };
            let r = (1100.0 * big * k / dist).clamp(13.0 * k, 80.0 * big * k);
            let d = (s - px).length();
            if d < r && d + dist * 0.05 < best.0 {
                best = (d + dist * 0.05, Sel::Animal(a.id));
            }
        }
        if let Sel::Animal(_) = best.1 {
            return best.1;
        }
        if let Sel::Person(p) = best.1 {
            if self.sim.p(p).captain && self.sim.realm_of(p) == self.me {
                return Sel::Host(self.sim.p(p).host.unwrap());
            }
            return best.1;
        }
        let Some(g) = self.ground_at(px) else { return Sel::None };
        if self.sim.world.is_water(g) && self.cam.dist < 250.0 {
            if let Some(k) = self.sim.wild.shoal_near(g, 4.5) {
                return Sel::Shoal(k);
            }
        }
        let ray = (vec3(g.x, self.sim.world.h(g), g.y) - self.eye).normalize();
        let mut best = (f32::MAX, Sel::None);
        for (i, b) in self.sim.buildings.iter().enumerate() {
            let c = vec3(b.p.x, self.sim.world.h(b.p) + 1.7, b.p.y);
            let along = (c - self.eye).dot(ray);
            let miss = (c - self.eye - ray * along).length();
            if miss < b.kind.half().max_element() + 0.4 && along < best.0 {
                best = (along, Sel::House(i as u32));
            }
        }
        // Gravestones tell who lies there, unless a house stands in the way.
        let mut stone = f32::MAX;
        for &(p, id) in self.sim.villages.iter().flat_map(|v| &v.graves) {
            let w = self.on_ground(p) + Vec3::Y * 0.35;
            let dist = (w - self.eye).length();
            if dist > 200.0 || dist > best.0 && best.1 != Sel::None && !matches!(best.1, Sel::Person(_)) {
                continue;
            }
            let Some(s) = self.project(w) else { continue };
            let d = (s - px).length();
            if d < (900.0 * k / dist).clamp(9.0 * k, 60.0 * k) && d < stone {
                (stone, best) = (d, (dist, Sel::Person(id)));
            }
        }
        if best.1 != Sel::None && self.cam.dist < 230.0 {
            return best.1;
        }
        match self.village_at(g) {
            Some(v) => Sel::Village(v),
            None => Sel::None,
        }
    }
    pub fn village_at(&self, p: Vec2) -> Option<usize> {
        self.sim.villages.iter().position(|v| (v.c - p).length() < 34.0)
    }

    pub fn right_click(&mut self, px: Vec2) {
        let Some(h) = self.active else { return self.say("You have no captain to send.") };
        if let Some(Sel::Village(v)) = self.name_at(px) {
            self.ask = Some((v, px));
            return;
        }
        // An enemy captain or soldier under the pointer: ride to meet them.
        if let Sel::Person(p) = self.pick(px) {
            if let Some(o) = self.sim.p(p).host.and_then(|x| self.sim.host(x)) {
                if o.realm != self.me {
                    let o = o.id;
                    self.give(h, Order::Attack(o));
                    return;
                }
            }
        }
        let Some(g) = self.ground_at(px) else { return };
        match self.village_at(g) {
            Some(v) => self.ask = Some((v, px)),
            None => {
                self.ask = None;
                self.ping = Some((g, 1.2));
                self.give(h, Order::Go(g));
            }
        }
    }
    /// Whatever the player asks of the land goes through here, and nowhere else.
    pub fn command(&mut self, c: Command) -> Answer {
        self.sim.obey(self.me, c)
    }
    pub fn give(&mut self, h: u32, o: Order) {
        self.command(Command::March(h, o));
        if let Some(h) = self.sim.host(h) {
            if h.path.is_empty() && !h.note.is_empty() && o != Order::Hold {
                let n = h.note.clone();
                self.say(n);
            }
        }
    }
    pub fn look_at(&mut self, p: Vec2, dist: f32) {
        self.goal.at = p;
        self.goal.dist = self.goal.dist.min(dist).max(dist * 0.5);
        self.follow = false;
    }
    pub fn next_captain(&mut self) {
        let l: Vec<u32> = self.sim.banners(self.me).map(|h| h.id).collect();
        if l.is_empty() {
            return;
        }
        let i = self.active.and_then(|a| l.iter().position(|&x| x == a)).map_or(0, |i| (i + 1) % l.len());
        self.active = Some(l[i]);
        self.sel = Sel::Host(l[i]);
        let p = self.sim.host(l[i]).unwrap().pos;
        self.look_at(p, 80.0);
    }
    /// Drop in on somebody with something going on.
    pub fn meet_someone(&mut self) {
        let mut r = Rng::new((self.decor.time * 1000.0) as u64);
        let mut best = (f32::MIN, 0);
        for _ in 0..40 {
            if self.sim.live.is_empty() {
                return;
            }
            let id = self.sim.live[r.below(self.sim.live.len())];
            let p = self.sim.p(id);
            let mut k = r.f() * 3.0 + p.log.len() as f32 * 0.4;
            if p.inside { k -= 6.0 }
            if self.sim.out_of_sight(self.me, id) { continue }
            if self.sim.realm_of(id) == self.me { k += 2.0 }
            if Sel::Person(id) == self.sel { k -= 50.0 }
            if k > best.0 {
                best = (k, id);
            }
        }
        self.sel = Sel::Person(best.1);
        self.goal.at = self.sim.p(best.1).pos;
        self.goal.dist = 16.0;
        self.follow = true;
    }
}

#[cfg(test)]
#[path = "tests/mod.rs"]
mod tests;
