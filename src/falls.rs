//! Waterfalls: where rivers go over an edge, and the shape of the land round them.
use crate::util::*;
use crate::world::*;
use glam::{Vec2, Vec3, vec2, vec3};

/// Water going over an edge.
#[derive(Clone, Copy)]
pub struct Fall {
    pub lip: Vec2,
    pub dir: Vec2, // downstream
    pub top: f32,
    pub low: f32,
    pub w: f32, // half the width
}
const STEEP: f32 = 0.25; // a river is not steeper than this without breaking into steps
const EDGE: f32 = 0.5; // metres along the river from the lip to the pool
const LEAST: f32 = 0.7; // lower ones are only a ripple

impl Fall {
    pub fn drop(&self) -> f32 {
        self.top - self.low
    }
    /// How far out the water has got when it has fallen `y` metres.
    pub fn out(&self, y: f32) -> f32 {
        0.25 + 0.85 * y.max(0.0).sqrt()
    }
    /// The middle of the place where it lands.
    pub fn foot(&self) -> Vec3 {
        let p = self.lip + self.dir * self.out(self.drop());
        vec3(p.x, self.low, p.y)
    }
    fn between(a: &RiverPt, b: &RiverPt) -> Option<Fall> {
        let (d, drop) = (b.p - a.p, a.y - b.y);
        (drop > LEAST && d.length() < EDGE * 1.5).then(|| Fall { lip: a.p, dir: d.normalize_or(Vec2::X), top: a.y, low: b.y, w: a.w })
    }
}

/// The nearest place on a line of river: how far away, how high the water is there, half its width.
fn nearest(r: &[RiverPt], p: Vec2) -> (f32, f32, f32) {
    let mut best = (f32::MAX, 0.0, 0.0);
    for s in r.windows(2) {
        let d = s[1].p - s[0].p;
        let f = ((p - s[0].p).dot(d) / d.length_squared().max(1e-6)).clamp(0.0, 1.0);
        let l = (s[0].p + d * f - p).length();
        if l < best.0 {
            // Water is never halfway down a fall.
            let y = if Fall::between(&s[0], &s[1]).is_some() { if f < 0.5 { s[0].y } else { s[1].y } } else { lerp(s[0].y, s[1].y, f) };
            best = (l, y, lerp(s[0].w, s[1].w, f));
        }
    }
    best
}
fn along(a: &RiverPt, b: &RiverPt, f: f32, y: f32) -> RiverPt {
    RiverPt { p: a.p.lerp(b.p, f), y, w: lerp(a.w, b.w, f) }
}

/// Turn every steep stretch into pools with falls between them. Returns the stretches that changed.
fn steps(r: &mut Vec<RiverPt>) -> Vec<(usize, usize)> {
    let mut done = vec![];
    let slope = |a: &RiverPt, b: &RiverPt| (a.y - b.y) / (b.p - a.p).length().max(0.01);
    let mut i = 0;
    while i + 2 < r.len() {
        let mut j = i;
        while j + 1 < r.len() && slope(&r[j], &r[j + 1]) > STEEP {
            j += 1;
        }
        let drop = r[i].y - r[j].y;
        // One steep piece by itself is a fall already.
        if j < i + 2 || drop < 1.5 {
            i = j.max(i + 1);
            continue;
        }
        let old: Vec<RiverPt> = r[i..=j].to_vec();
        let mut at = vec![0.0];
        for s in old.windows(2) {
            at.push(at.last().unwrap() + (s[1].p - s[0].p).length());
        }
        let len = *at.last().unwrap();
        // The steeper, the higher the falls: there is always room for a pool between them.
        let n = (len / 6.5).round().max(1.0);
        let level = |x: f32| {
            let k = at.windows(2).position(|a| x <= a[1]).unwrap_or(at.len() - 2);
            along(&old[k], &old[k + 1], (x - at[k]) / (at[k + 1] - at[k]).max(1e-4), 0.0).p.extend(lerp(old[k].y, old[k + 1].y, ((x - at[k]) / (at[k + 1] - at[k]).max(1e-4)).clamp(0.0, 1.0)))
        };
        let mut new = vec![old[0]];
        let wide = |x: f32| lerp(old[0].w, old[old.len() - 1].w, x / len);
        for k in 0..n as usize {
            // Every pool lies as low as the river did at its lower end, so none of them can spill over the banks.
            let (from, to) = (len * k as f32 / n, len * (k + 1) as f32 / n);
            let y = level(to).z;
            let mut add = |x: f32| new.push(RiverPt { p: level(x).truncate(), y, w: wide(x) });
            add(from + EDGE);
            at.iter().filter(|&&a| a > from + EDGE + 0.3 && a < to - 0.3).for_each(|&a| add(a));
            add(to);
        }
        // The fish know their places by number: there must never be fewer of them.
        while new.len() < old.len() {
            let k = (1..new.len()).max_by(|&a, &b| (new[a].p - new[a - 1].p).length().total_cmp(&(new[b].p - new[b - 1].p).length())).unwrap();
            let m = along(&new[k - 1], &new[k], 0.5, lerp(new[k - 1].y, new[k].y, 0.5));
            new.insert(k, m);
        }
        let end = i + new.len() - 1;
        r.splice(i..=j, new);
        done.push((i, end));
        i = end;
    }
    done
}

impl World {
    /// Give the rivers their falls: steep stretches become steps, and a stream that reaches another river high above it
    /// falls into it from the bank. Does nothing where that has been done, so older lands can be mended when they are opened.
    pub fn make_falls(&mut self) -> bool {
        let mut any = false;
        for i in 0..self.rivers.len() {
            let mut r = std::mem::take(&mut self.rivers[i]);
            let mut new = steps(&mut r);
            // What it flows into was laid down before it.
            let end = r.last().map(|e| e.p).unwrap_or_default();
            let into = (0..i).map(|k| (k, nearest(&self.rivers[k], end))).filter(|n| n.1.0 < 1.0).min_by(|a, b| a.1.0.total_cmp(&b.1.0));
            if let Some((k, (_, y, _))) = into
                && r.last().unwrap().y > y + 0.05
            {
                let main = &self.rivers[k];
                let clear = |p: Vec2, own: f32| { let (d, _, w) = nearest(main, p); d > w + own + 1.8 };
                let mut n = r.len() - 1;
                while n > 1 && !clear(r[n - 1].p, r[n - 1].w) {
                    n -= 1;
                }
                // The edge is where there is still firm ground on both sides of it.
                let (a, b) = (r[n - 1], r[n]);
                let f = (0..=20).map(|k| k as f32 / 20.0).take_while(|&f| clear(a.p.lerp(b.p, f), a.w)).last().unwrap_or(0.0);
                let l = (b.p - a.p).length().max(0.01);
                for p in &mut r[n..] {
                    p.y = p.y.min(y);
                }
                r.insert(n, along(&a, &b, f, a.y));
                r.insert(n + 1, along(&a, &b, (f + EDGE / l).min(0.98), y));
                new.push((n - 1, r.len() - 1));
            }
            any |= !new.is_empty();
            for (a, b) in new {
                self.carve(&r[a..=b], 3.0);
            }
            if let Some((k, _)) = into {
                // Nothing of the edge may stand in the river below.
                let near: Vec<RiverPt> = self.rivers[k].iter().copied().filter(|q| (q.p - end).length() < 16.0).collect();
                if any {
                    self.carve(&near, 0.0);
                }
            }
            self.rivers[i] = r;
        }
        any
    }

    /// Lower the land to the bed of this stretch, and its banks as far as `bank` metres from the water.
    fn carve(&mut self, r: &[RiverPt], bank: f32) {
        if r.len() < 2 {
            return;
        }
        let e = r.iter().fold(0.0f32, |a, p| a.max(p.w)) + bank + 1.0;
        let lo = r.iter().fold(Vec2::MAX, |a, p| a.min(p.p)) - e;
        let hi = r.iter().fold(Vec2::MIN, |a, p| a.max(p.p)) + e;
        for z in lo.y.max(0.0) as usize..=(hi.y as usize).min(N - 1) {
            for x in lo.x.max(0.0) as usize..=(hi.x as usize).min(N - 1) {
                let (l, y, w) = nearest(r, vec2(x as f32, z as f32));
                let (d, i) = (l - w, idx(x, z));
                let h = &mut self.height[i];
                if d < 0.0 {
                    let t = 1.0 + d / w;
                    *h = h.min(y - 0.25 - 1.1 * (1.0 - t * t));
                    self.river[i] = y;
                } else if d < bank {
                    *h = h.min(y + 0.2 + d * 1.7);
                    if d < 1.5 {
                        self.river[i] = y;
                    }
                }
            }
        }
    }

    pub fn falls(&self) -> impl Iterator<Item = Fall> + '_ {
        // Under the sea there are none.
        self.rivers.iter().flat_map(|r| r.windows(2)).filter_map(|s| Fall::between(&s[0], &s[1])).filter(|f| f.top > 0.5)
    }
}
