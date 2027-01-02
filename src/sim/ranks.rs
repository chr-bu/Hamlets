//! Who stands where in a host: the column on the march with its carts, the ring round the fire, and the lines before a fight.
use super::*;

/// How far apart the points of a trail are, in metres.
pub(super) const PRINT: f32 = 0.8;

/// From one cart horse to the next, and from the last of the column to the first of them, in metres.
const APART: f32 = 5.2;
const GAP: f32 = 3.5;

/// How somebody in a host gets about: on horseback, on foot, or on foot beside a cart horse.
#[derive(Clone, Copy, PartialEq)]
enum Gait { Rides, Walks, Led }

impl Host {
    /// The last few of them each lead a cart; this many walk in the column.
    fn ranks(&self) -> usize {
        self.members.len().saturating_sub(self.wagons)
    }
    /// Which cart somebody leads.
    pub fn tends(&self, i: usize) -> Option<usize> {
        i.checked_sub(self.ranks()).filter(|&k| k < self.wagons)
    }
    /// How far behind the newest point of the trail the horse of a cart is, in metres.
    pub fn cart_at(&self, k: usize) -> f32 {
        let column = (3 + (self.ranks().max(1) - 1) / 2 * 2) as f32 * PRINT;
        column + GAP + k as f32 * APART - self.trail.front().map_or(0.0, |t| (self.pos - *t).length())
    }
    /// The point so many metres back along the trail, if it is that long.
    pub fn back_along(&self, mut m: f32) -> Option<Vec2> {
        for (&a, &b) in self.trail.iter().zip(self.trail.iter().skip(1)) {
            let l = (b - a).length();
            if m <= l {
                return Some(a.lerp(b, (m / l.max(1e-4)).max(0.0)));
            }
            m -= l;
        }
        None
    }
    /// Where on the trail behind the captain somebody walks, two abreast, or beside a cart.
    pub(super) fn place(&self, i: usize) -> Option<usize> {
        let k = self.tends(i).map_or(3 + (i / 2) * 2, |c| (self.cart_at(c) / PRINT) as usize);
        Some(k.min(self.trail.len().checked_sub(1)?))
    }
}

impl Sim {
    pub(super) fn keep_ranks(&mut self, hi: usize) {
        let carts = self.carts(&self.hosts[hi]);
        let h = &mut self.hosts[hi];
        h.wagons = if h.path.is_empty() { carts } else { carts.max(h.wagons).min(h.members.len()) };
        let h = &self.hosts[hi];
        let (cap, pos, yaw, marching) = (h.captain, h.pos, h.yaw, !h.path.is_empty());
        let near_v = self.villages.iter().find(|v| (v.c - pos).length() < 16.0).map(|v| v.c);
        // The first host has the fire; others in the same village make camps of their own round the green.
        // Rivals leave the fire alone and draw up in lines facing each other.
        let town = self.village_at(pos).map(|v| self.villages[v].c);
        let here = |o: &Host| town.is_some_and(|c| o.camped() && o.at(c));
        let before = self.hosts[..hi].iter().filter(|o| here(o)).count();
        let tense = !marching && self.hosts.iter().any(|o| here(o) && o.facing().is_some());
        let line = town.filter(|_| tense).map(|c| (c, Vec2::from_angle(0.6 + before as f32 * 6.283 / self.hosts.iter().filter(|o| here(o)).count().max(1) as f32)));
        let camp = near_v.filter(|_| before > 0 && !marching).map(|c| {
            let at = |k: usize| c + Vec2::from_angle(0.6 + k as f32 * 0.7) * 11.0;
            (0..9).map(|k| at(before * 3 + k)).find(|&p| self.world.walkable(p)).unwrap_or(at(before * 3))
        });
        let mut moves = Vec::with_capacity(h.members.len() + 1);
        let cp = if marching { pos } else { camp.unwrap_or(pos) + vec2(if camp.is_some() { 0.6 } else { 1.9 }, 0.0) };
        let (cp, cy) = match line {
            Some((c, d)) => (c + d * 4.6, (-d.x).atan2(-d.y)),
            None => (cp, if marching { yaw } else { -1.57 }),
        };
        // While the others beat on a gate, the captain waits behind them, clear of the stones.
        let back = if h.besieging() && self.shielded(h) { h.trail.get((h.members.len() + 6).min(h.trail.len().saturating_sub(1))).copied() } else { None };
        let quick = if marching { self.stride(h) } else { 1.0 };
        moves.push((cap, back.unwrap_or(cp), cy, Gait::Rides));
        let gate = self.before_gate(h);
        if let Some((g, out)) = gate {
            // Behind the rows, or beside the ram if there is nobody to stand behind.
            let far = self.siege_place(g, out, alarm::RAM + 45).filter(|_| self.shielded(h));
            let to = far.or(back).unwrap_or(pos);
            moves[0] = (cap, to, (g.x - to.x).atan2(g.y - to.y), Gait::Rides);
        }
        for (i, &m) in h.members.iter().enumerate() {
            let (to, face);
            if let Some((g, p)) = gate.and_then(|(g, out)| Some((g, self.siege_place(g, out, i)?))) {
                to = p;
                face = (g.x - p.x).atan2(g.y - p.y);
            } else if let Some((k, p, q)) = h.tends(i).filter(|_| marching).and_then(|k| Some((k, h.back_along(h.cart_at(k) - 0.75)?, h.back_along(h.cart_at(k) + 0.75)?))) {
                // At the horse's head, a step to the side.
                let d = (p - q).normalize_or(vec2(yaw.sin(), yaw.cos()));
                to = p + d.perp() * if k % 2 == 0 { 0.72 } else { -0.72 };
                face = d.x.atan2(d.y);
                moves.push((m, to, face, Gait::Led));
                continue;
            } else if marching {
                let k = h.place(i).unwrap_or(0);
                let t = h.trail[k];
                let ahead = h.trail[k.saturating_sub(2)];
                let d = (ahead - t).normalize_or(vec2(yaw.sin(), yaw.cos()));
                to = t + d.perp() * if i % 2 == 0 { 0.65 } else { -0.65 };
                face = d.x.atan2(d.y);
            } else if let Some((c, d)) = line {
                let (row, k) = ((i / 8) as f32, (i % 8) as f32 - 3.5);
                to = c + d * (6.0 + row * 1.1) + d.perp() * k * 0.95;
                face = (-d.x).atan2(-d.y);
            } else {
                // Rings round the campfire.
                let c = camp.or(near_v).unwrap_or(pos);
                let (ring, n, k) = if i < 10 { (2.6, 10, i) } else if i < 28 { (4.4, 18, i - 10) } else { (6.2 + ((i - 28) / 30) as f32 * 1.7, 30, (i - 28) % 30) };
                let ring = if near_v.is_some() && camp.is_none() { ring + 2.6 } else { ring };
                let a = k as f32 / n as f32 * 6.283 + ring;
                to = c + Vec2::from_angle(a) * ring;
                face = (c.x - to.x).atan2(c.y - to.y);
            }
            moves.push((m, to, face, Gait::Walks));
        }
        for (m, to, face, gait) in moves {
            self.step_member(m, to, face, gait, quick);
        }
    }

    fn step_member(&mut self, m: Pid, to: Vec2, face: f32, gait: Gait, quick: f32) {
        let pos = self.p(m).pos;
        let d = to - pos;
        let dist = d.length();
        let mut target = to;
        if dist > 14.0 {
            // Far from the column: find a proper way there.
            let stale = self.p(m).path.first().is_none_or(|e| (*e - to).length() > 12.0);
            if stale && (self.ticks + m as u64) % 40 == 0 {
                if !self.walk_to(m, to) {
                    self.pm(m).path.clear();
                }
            }
            let p = self.pm(m);
            while let Some(&n) = p.path.last() {
                if (n - pos).length() < 0.7 {
                    p.path.pop();
                } else {
                    target = n;
                    break;
                }
            }
        } else {
            self.pm(m).path.clear();
        }
        let d = target - pos;
        let l = d.length();
        let sp = if gait == Gait::Rides { 6.0 } else if dist > 6.0 { 3.3 * quick } else { 2.7 * quick };
        let s = sp * DT;
        let p = self.pm(m);
        // A captain keeps right up with the host, and so does somebody with a cart horse. Otherwise they would stop and
        // start with every step it takes.
        if l > if gait == Gait::Walks { 0.12 } else { 0.001 } {
            let dir = d / l;
            p.pos += dir * s.min(l);
            p.yaw = turn(p.yaw, dir.x.atan2(dir.y), DT * 8.0);
        } else {
            p.yaw = turn(p.yaw, face, DT * 5.0);
        }
        let np = p.pos;
        if (self.ticks + m as u64) % 8 == 0 && l > 0.12 {
            self.world.tread(np, 0.005);
        }
    }
}
