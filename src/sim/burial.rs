//! Where the dead are laid to rest: a plot on the outskirts, away from the green, the houses and the walls.
use super::*;

/// Nobody is buried closer to the middle of the green than this.
const GREEN: f32 = 20.0;
/// How near to the green a new burial ground may be, and how far away.
const NEAR: f32 = 34.0;
const FAR: f32 = 112.0;
const HALF: Vec2 = vec2(6.2, 6.0);

/// The places in a burial ground, row by row.
fn places(yard: Vec2) -> impl Iterator<Item = Vec2> {
    (0..35).map(move |n| yard + vec2((n % 7) as f32 * 1.5 - 4.5, (n / 7) as f32 * 1.9 - 3.6))
}

impl Sim {
    /// Dig a grave, and mark out a burial ground first if there is none or no room left in it.
    pub(super) fn lay_to_rest(&mut self, v: usize, id: Pid) -> Vec2 {
        if self.free_place(v).is_none() {
            if let Some(p) = self.burial_ground(v) {
                self.villages[v].yard = p;
                self.world.stamp(p, Vec2::Y, HALF, crate::world::OCC_GREEN);
                self.world.fell(p, HALF.length());
            }
        }
        let n = self.villages[v].graves.len();
        let g = self.free_place(v).unwrap_or_else(|| places(self.villages[v].yard).nth(n % 35).unwrap());
        self.villages[v].graves.push((g, id));
        self.buildings_dirty = true;
        g
    }

    fn free_place(&self, v: usize) -> Option<Vec2> {
        let vil = &self.villages[v];
        if (vil.yard - vil.c).length() < GREEN {
            return None;
        }
        places(vil.yard).find(|p| self.world.walkable(*p) && self.world.connected(vil.c, *p) && vil.graves.iter().all(|g| (g.0 - *p).length() > 0.5))
    }

    /// The nearest open and gentle spot outside the village, or next to the old burial ground when that is full.
    fn burial_ground(&self, v: usize) -> Option<Vec2> {
        let (vil, w, wall) = (&self.villages[v], &self.world, self.craft.towns.get(v).and_then(|t| t.wall.as_ref()));
        let c = vil.c;
        let old = Some(vil.yard).filter(|y| (*y - c).length() >= GREEN);
        // Away from the sheep, unless there is no other ground left.
        for (drop, sheep) in [(3.5, 15.0), (6.0, 15.0), (10.0, 15.0), (10.0, 0.0)] {
            let mut best: Option<(f32, Vec2)> = None;
            for k in 0..72 * 27 {
                let p = c + Vec2::from_angle((k % 72) as f32 * 0.08727) * (NEAR + (k / 72) as f32 * (FAR - NEAR) / 26.0);
                let wet = (1..12).any(|i| w.is_water(c.lerp(p, i as f32 / 12.0)));
                let score = (p - old.unwrap_or(c)).length() + w.slope(p) * 20.0 + if wet { 60.0 } else { 0.0 };
                if best.is_some_and(|b| score >= b.0) || !w.clear(p, Vec2::Y, HALF + 0.5, drop) || !w.walkable(p) || !w.connected(c, p) {
                    continue;
                }
                let houses = vil.buildings.iter().map(|&b| &self.buildings[b as usize]).any(|b| (b.p - p).length() < b.kind.half().length() + 10.0);
                let walls = wall.is_some_and(|w| w.encloses(p) || w.segs.iter().any(|s| (s.mid() - p).length() < 12.0));
                if !houses && !walls && (vil.pasture - p).length() >= sheep {
                    best = Some((score, p));
                }
            }
            if best.is_some() {
                return best.map(|b| b.1);
            }
        }
        None
    }

    /// Up to 0.1.7 many villages buried their dead on the green, and some graves lay on top of others.
    pub fn move_graves(&mut self) {
        for v in 0..self.villages.len() {
            let c = self.villages[v].c;
            for (g, id) in std::mem::take(&mut self.villages[v].graves) {
                let good = (g - c).length() >= GREEN && self.villages[v].graves.iter().all(|o| (o.0 - g).length() > 0.5);
                if good {
                    self.villages[v].graves.push((g, id));
                    continue;
                }
                let g = self.lay_to_rest(v, id);
                (self.pm(id).pos, self.pm(id).prev) = (g, g);
            }
        }
    }
}
