//! Fields that are cleared when a village goes short of food, and what becomes of farmers without any.
use super::*;
use crate::world::OCC_FIELD;

/// As many fields as a village ever has.
const MOST: usize = 12;
/// A store for fewer days than this has them look for more land.
const SHORT: f32 = 3.0;
/// How near to the green new ground is broken, and how far away.
const NEAR: f32 = 36.0;
const FAR: f32 = 104.0;
/// How much longer the way may be on foot than as the crow flies.
const DETOUR: f32 = 2.0;
/// At most one in so many is out with the sheep.
const SHEPHERDS: usize = 5;

/// How many farmers find enough to do on so many fields.
pub(super) fn hands(fields: usize) -> usize {
    fields * 2 + 2
}

impl Sim {
    /// Those who eat from the stores at home. Who follows a captain eats where the host is.
    pub fn mouths(&self, v: usize) -> usize {
        self.villages[v].folk.iter().filter(|&&p| self.p(p).host.is_none_or(|h| self.host(h).is_none_or(|h| h.militia.is_some()))).count()
    }

    /// Once a day: a hungry village with hands to spare clears another field, and if there is no land for one,
    /// somebody takes up herding instead.
    pub fn look_for_land(&mut self, v: usize) {
        let vil = &self.villages[v];
        if vil.food >= self.mouths(v) as f32 * SHORT || self.alarm(v).is_some() {
            return;
        }
        let at = |j: Job| vil.folk.iter().copied().filter(|&p| self.p(p).job == j && self.p(p).host.is_none()).collect::<Vec<Pid>>();
        let (farmers, shepherds, fields) = (at(Job::Farmer), at(Job::Shepherd).len(), vil.fields.len());
        if fields < MOST && farmers.len() * 2 >= (fields + 1) * 3 {
            if let Some((p, dir, half)) = self.new_ground(v) {
                return self.clear_field(v, p, dir, half);
            }
        }
        if farmers.len() > hands(fields) && shepherds * SHEPHERDS < self.villages[v].folk.len() {
            let id = *farmers.iter().min_by(|&&a, &&b| self.p(a).skill.total_cmp(&self.p(b).skill)).unwrap();
            self.set_job(id, Job::Shepherd);
            let day = self.day;
            self.pm(id).remember(day, "There was no field for me to work, so I took up herding.");
        }
    }

    /// How far it is to walk.
    fn on_foot(&mut self, a: Vec2, b: Vec2) -> f32 {
        self.world.path(&mut self.search, a, b, false).map_or(f32::MAX, |l| l.windows(2).map(|w| (w[1] - w[0]).length()).sum())
    }
    /// The best of these places that is not behind a cliff or a river, with a long way round to it.
    fn handy_place(&mut self, c: Vec2, mut l: Vec<(f32, Vec2, Vec2)>) -> Option<(Vec2, Vec2)> {
        l.sort_by(|a, b| a.0.total_cmp(&b.0));
        for _ in 0..16 {
            let &(_, p, dir) = l.first()?;
            if self.on_foot(c, p) < (p - c).length() * DETOUR + 20.0 {
                return Some((p, dir));
            }
            l.retain(|o| (o.1 - p).length() > 14.0);
        }
        None
    }
    /// Places round a village with room for something, the nearest and gentlest with the lowest score.
    fn places(&self, v: usize, half: Vec2, drop: f32) -> Vec<(f32, Vec2, Vec2)> {
        let (vil, w, wall) = (&self.villages[v], &self.world, self.craft.towns.get(v).and_then(|t| t.wall.as_ref()));
        let (c, r) = (vil.c, half.length());
        (0..72 * 18).filter_map(|k| {
            let p = c + Vec2::from_angle((k % 72) as f32 * 0.08727) * (NEAR + (k / 72) as f32 * (FAR - NEAR) / 17.0);
            if !w.walkable(p) || !w.connected(c, p) {
                return None;
            }
            // The rows run along the hillside.
            let g = vec2(w.h(p + vec2(4.0, 0.0)) - w.h(p - vec2(4.0, 0.0)), w.h(p + vec2(0.0, 4.0)) - w.h(p - vec2(0.0, 4.0)));
            let dir = if g.length() > 0.4 { g.perp().normalize() } else { (c - p).normalize_or(Vec2::Y) };
            let free = w.clear(p, dir, half + 2.6, drop)
                && !vil.buildings.iter().map(|&b| &self.buildings[b as usize]).any(|b| (b.p - p).length() < b.kind.half().length() + r + 2.0)
                && !wall.is_some_and(|w| w.encloses(p) || w.segs.iter().any(|s| (s.mid() - p).length() < r + 4.0));
            free.then(|| ((p - c).length() + w.slope(p) * 25.0, p, dir))
        }).collect()
    }

    /// Another field: near and gentle, or else a small one dug into a hillside.
    fn new_ground(&mut self, v: usize) -> Option<(Vec2, Vec2, Vec2)> {
        let (c, pasture) = (self.villages[v].c, self.villages[v].pasture);
        [(vec2(6.0, 8.5), 5.0), (vec2(3.6, 7.5), 5.5), (vec2(3.0, 6.0), 7.5)].into_iter().find_map(|(half, drop)| {
            let mut l = self.places(v, half, drop);
            l.retain(|o| (pasture - o.1).length() > half.length() + 7.0);
            self.handy_place(c, l).map(|(p, dir)| (p, dir, half))
        })
    }

    /// Sheep that graze behind a cliff cost their shepherds the whole day on the road: find them a place nearer home.
    /// Villages that have their sheep on the green get a pasture too, if there is room for one.
    pub fn near_pastures(&mut self) {
        for v in 0..self.villages.len() {
            let (c, old) = (self.villages[v].c, self.villages[v].pasture);
            if old != c && self.on_foot(c, old) < (old - c).length() * DETOUR + 20.0 {
                continue;
            }
            let l = self.places(v, Vec2::splat(7.0), 9.0);
            let new = self.handy_place(c, l).map_or(c, |p| p.0);
            self.villages[v].pasture = new;
            for i in 0..self.sheep.len() {
                let at = new + (self.sheep[i].pos - old).clamp_length_max(6.0);
                let b = &mut self.sheep[i];
                if self.people[b.owner as usize].village as usize == v && new != old {
                    (b.pos, b.prev, b.goal) = (at, at, at);
                }
            }
        }
    }

    fn clear_field(&mut self, v: usize, p: Vec2, dir: Vec2, half: Vec2) {
        self.world.terrace(p, dir, half + 0.4, 2.4);
        self.world.stamp(p, dir, half, OCC_FIELD);
        self.world.fell(p, half.length());
        self.world.refresh_nav(p, half.length() + 4.0);
        self.villages[v].fields.push(self.fields.len() as u32);
        self.fields.push(Field { village: v as u16, p, dir, half, sown: 0.0, tended: 0.0, crop: 0.0, kind: (self.fields.len() % 3) as u8 });
        self.buildings_dirty = true;
        let (n, realm) = (self.villages[v].name.clone(), self.villages[v].realm);
        self.tell(What::Work, p, None, &[realm], format!("{n} is short of food, and has cleared land for another field."));
    }
}
