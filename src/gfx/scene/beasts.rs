//! Animals, and whatever else flies.
use super::*;

/// Sheep.
pub(super) fn sheep(pic: &mut View, d: &mut Decor) {
    let (s, x, eye, dt) = (pic.s, pic.x, pic.eye, pic.dt);
    d.beast_walk.resize(s.sheep.len(), 0.0);
    for (k, a) in s.sheep.iter().enumerate() {
        let pos = a.prev.lerp(a.pos, x.alpha);
        let v = (a.pos - a.prev).length() / DT;
        d.beast_walk[k] += v * dt * 5.5;
        let p = vec3(pos.x, s.world.stand(pos), pos.y);
        if (p - eye).length() > pic.far(380.0) || !pic.sees(p, 1.0) {
            continue;
        }
        let mut i = plain(p, a.yaw, Vec3::splat(0.92 + a.shade as f32 / 1500.0), if v < 0.05 { 20 } else if v > 3.0 { 22 } else { 21 });
        i.ph = d.beast_walk[k] + if v < 0.05 { a.shade as f32 } else { 0.0 };
        let sh = a.shade as f32 / 255.0;
        i.c1 = if a.shade > 235 { [70, 60, 54, 255] } else { [(226.0 + sh * 24.0) as u8, (218.0 + sh * 22.0) as u8, (200.0 + sh * 16.0) as u8, 255] };
        pic.put(M::Sheep, i);
    }
}

/// Wild animals, dogs and hens.
pub(super) fn wildlife(pic: &mut View) {
    let (s, x, eye, t, day) = (pic.s, pic.x, pic.eye, pic.t, pic.s.day);
    let w = &s.world;
    let surface = |p: Vec2| w.h(p).max(w.river_at(p)).max(0.0);
    let tint = |c: [f32; 3], sh: f32| { let k = 0.86 + sh * 0.28; [(c[0] * k).min(255.0) as u8, (c[1] * k).min(255.0) as u8, (c[2] * k).min(255.0) as u8, 255] };
    for a in &s.wild.animals {
        if a.act == Act::Den {
            continue;
        }
        let pos = a.prev.lerp(a.pos, x.alpha);
        let small = matches!(a.sp, Sp::Hare | Sp::Hen | Sp::Duck | Sp::Crow | Sp::Gull);
        let mut p = vec3(pos.x, 0.0, pos.y);
        let q = (vec3(pos.x, w.h(pos), pos.y) - eye).length();
        if q > pic.far(if small { 330.0 } else { 640.0 }) || !pic.sees(vec3(pos.x, w.h(pos).max(0.0) + a.y, pos.y), if a.sp == Sp::Whale { 9.0 } else { 1.5 }) {
            continue;
        }
        let y = lerp(a.py, a.y, x.alpha);
        let step = (a.pos - a.prev).length();
        let v = step / DT;
        // Like the people, a little larger from far away.
        let big = lerp(1.0, 1.8, sstep(90.0, 420.0, q));
        let sh = a.shade as f32 / 255.0;
        let grown = a.size(day) * (0.94 + sh * 0.12) * big;
        let ph = a.gait - (1.0 - x.alpha) * step * 3.4;
        let (m, k, c1, c2, c3) = look(a, tint, sh, day);
        let size = k * grown;
        let own = a.id as f32 * 1.7 % 40.0;
        let (an, ph) = if a.sp.at_sea() {
            match a.act {
                Act::Swim if a.sp == Sp::Seal => {
                    p.y = -0.075 * size;
                    (32, own)
                }
                Act::Swim => {
                    p.y = y;
                    // Nose up on the way up, down on the way down.
                    (33, ((a.y - a.py) / step.max(0.05)).atan().clamp(-0.6, 0.6) * if a.sp == Sp::Whale { 0.6 } else { 1.0 })
                }
                _ => {
                    p.y = w.h(pos) + 0.13 * size;
                    (34, if v > 0.05 { t * 6.0 + own } else { 0.0 })
                }
            }
        } else if a.sp.flies() || a.sp == Sp::Hen {
            let leg = match a.sp { Sp::Heron => 0.62, Sp::Eagle => 0.24, Sp::Hen => 0.2, Sp::Duck => 0.13, _ => 0.15 } * size;
            let air = y > 0.12 && a.sp != Sp::Hen;
            p.y = surface(pos) + y;
            if air {
                (if a.act == Act::Soar { 27 } else if a.sp == Sp::Duck { 23 } else { 36 }, own)
            } else if a.act == Act::Float {
                p.y += 0.03 * size + (t * 1.3 + own).sin() * 0.012;
                (29, own)
            } else {
                p.y = if a.sp == Sp::Heron { w.h(pos).max(surface(pos) - 0.35) } else { p.y } + leg;
                (if a.act == Act::Graze { 31 } else { 28 }, own)
            }
        } else {
            p.y = w.h(pos).max(surface(pos) - 0.4 * size);
            // Up on a bridge, in the company of people.
            let deck = w.stand(pos);
            if a.owner.is_some() && deck > surface(pos) + 0.02 {
                p.y = deck;
            }
            if v > 3.0 {
                (22, ph)
            } else if v > 0.05 {
                (if a.act == Act::Stalk { 26 } else { 21 }, ph)
            } else {
                match a.act {
                    Act::Graze | Act::Eat => (20, own),
                    Act::Sleep => {
                        p.y -= if a.sp == Sp::Deer { 0.4 } else { 0.3 } * size;
                        (25, own)
                    }
                    _ => (24, own),
                }
            }
        };
        let mut i = plain(p, a.yaw, Vec3::splat(size), an);
        (i.ph, i.c1, i.c2, i.c3) = (ph, c1, c2, c3);
        pic.put(m, i);
        if a.sp == Sp::Whale && a.y > 0.0 && a.y > a.py {
            let f = (a.y / 0.3).min(1.0);
            let n = vec2(a.yaw.sin(), a.yaw.cos()) * size * 0.3;
            pic.puffs.push([p.x + n.x, 0.8, p.z + n.y, 6.0, 0.8, own, 1.3, f]);
        }
    }
}

/// What the hunters and the wolves have not taken home yet.
pub(super) fn carcasses(pic: &mut View) {
    let (s, eye) = (pic.s, pic.eye);
    for c in &s.wild.carcasses {
        let p = pic.ground(c.pos);
        if (p - eye).length() > pic.far(300.0) || !pic.sees(p, 1.5) {
            continue;
        }
        let (m, c1) = match c.sp { Sp::Deer => (M::Hind, [150, 108, 72, 255]), Sp::Boar => (M::Boar, [84, 68, 58, 255]), Sp::Wolf => (M::Wolf, [120, 114, 108, 255]), Sp::Hare => (M::Hare, [150, 122, 92, 255]), Sp::Duck => (M::Duck, [130, 110, 90, 255]), _ => (M::Sheep, [226, 218, 200, 255]) };
        let k = match c.sp { Sp::Hare => 0.45, _ => 1.0 } * c.size;
        let mut i = plain(p - Vec3::Y * if c.sp == Sp::Duck { 0.0 } else { 0.42 * k }, c.yaw, Vec3::splat(k), if c.sp == Sp::Duck { 29 } else { 35 });
        (i.c1, i.c2) = (c1, c1);
        pic.put(m, i);
    }
}

/// Weapons on a battlefield, until somebody has picked them up.
pub(super) fn dropped(pic: &mut View) {
    let (s, eye) = (pic.s, pic.eye);
    for d in s.spoils.ground.iter().filter(|d| s.in_sight(pic.x.me, d.pos)) {
        let p = pic.ground(d.pos);
        if (p - eye).length() < pic.far(220.0) && pic.sees(p, 1.0) {
            let m = if d.make == Make::Bows { M::LostBow } else { M::LostSword };
            pic.put(m, plain(p, d.pos.x * 7.0 + d.pos.y * 3.0, Vec3::splat(1.15), 41));
        }
    }
}

/// Shoals: dark backs just under the surface, and now and then one that jumps.
pub(super) fn shoals(pic: &mut View) {
    let (s, x, eye, t) = (pic.s, pic.x, pic.eye, pic.t);
    let w = &s.world;
    let surface = |p: Vec2| w.surface(p);
    let salmon = s.season() == Season::Autumn;
    for (k, sl) in s.wild.shoals.iter().enumerate() {
        let c = sl.prev.lerp(sl.pos, x.alpha);
        let q = (vec3(c.x, 0.0, c.y) - eye).length();
        if q > pic.far(280.0) || !pic.sees(vec3(c.x, surface(c), c.y), 6.0) {
            continue;
        }
        let n = (sl.n * 0.5).clamp(2.0, 40.0) as u32;
        let river = sl.river.is_some();
        let (f, r) = (vec2(sl.yaw.sin(), sl.yaw.cos()), vec2(sl.yaw.cos(), -sl.yaw.sin()));
        let size = if river { 0.62 } else { [0.42, 0.5, 0.75][k % 3] } * lerp(1.0, 1.6, sstep(60.0, 220.0, q));
        for i in 0..n {
            let h = i as f32;
            let (a, d) = (h * 2.4 + k as f32, 0.46 * (h + 0.5).sqrt() * size.sqrt() * 1.3);
            let wob = vec2((t * 0.6 + h * 1.9).sin(), (t * 0.47 + h * 2.7).cos()) * 0.28;
            let o = f * (a.cos() * d * 1.6 + wob.x) + r * (a.sin() * d + wob.y) * if river { 0.4 } else { 1.0 };
            let at = c + o;
            let lvl = if river { w.river_at(at) } else { 0.0 };
            if lvl < -900.0 || w.h(at) > lvl - 0.2 {
                continue;
            }
            let mut j = plain(vec3(at.x, lvl + 0.012, at.y), sl.yaw + (t * 0.9 + h * 2.1).sin() * 0.3, vec3(size, size * 0.1, size), 32);
            j.ph = h * 1.3;
            j.c1 = if river { [46, 62, 48, 255] } else { [30, 58, 68, 255] };
            let every = if river && salmon { 3.0 } else { 11.0 };
            let u = (t / every + k as f32 * 0.37).fract() * every;
            if i == 0 && u < 0.8 {
                // Up, over and back in.
                let g = u / 0.8;
                j.s = Vec3::splat(size);
                j.p.y = lvl + (g * 3.1416).sin() * 0.65;
                j.p += vec3(f.x, 0.0, f.y) * (g - 0.5) * 1.1;
                j.an = 33;
                j.ph = (0.5 - g) * 1.9;
                j.c1 = [150, 166, 172, 255];
            }
            if i == 0 && u < 1.7 && q < 160.0 {
                let after = u > 0.8;
                pic.puffs.push([j.p.x, lvl + 0.02, j.p.z, 5.0, 0.9, h + k as f32, 0.55, if after { (u - 0.8) / 0.9 } else { u / 0.9 }]);
            }
            pic.put(M::Fish, j);
        }
    }
}

/// Splashes, arrows and stones.
pub(super) fn in_the_air(pic: &mut View, d: &Decor) {
    let (s, x) = (pic.s, pic.x);
    let w = &s.world;
    let surface = |p: Vec2| w.surface(p);
    for (p, age) in &d.splashes {
        let q = vec3(p.x, surface(*p) + 0.02, p.y);
        if pic.sees(q, 2.0) {
            pic.puffs.push([q.x, q.y, q.z, 5.0, 1.0, p.x * 0.7, 1.0, *age]);
        }
    }
    for q in s.craft.shots.iter().filter(|q| s.in_sight(pic.x.me, q.from) || s.in_sight(pic.x.me, q.to)) {
        let m = q.kind.spec();
        let d = q.to - q.from;
        if q.kind == Missile::Pot && q.t > q.flight() {
            let left = 1.0 - (q.t - q.flight()) / crate::sim::craft::BURNS;
            pic.fire(vec3(q.to.x, w.h(q.to) + 0.1, q.to.y), 0.25 + 0.6 * left.max(0.0), (q.to - q.from).length());
            continue;
        }
        let k = ((q.t + x.alpha * DT) * m.speed / d.length().max(0.1)).min(1.0);
        let at = q.from.lerp(q.to, k);
        let y = lerp(w.h(q.from) + q.up, w.h(q.to) + 0.8, k) + k * (1.0 - k) * 4.0 * d.length() * m.arc * 0.5;
        let (m, size) = match q.kind { Missile::Arrow => (M::Arrow, 1.0), Missile::Stone => (M::Rock, 0.2), Missile::Pot => (M::FirePot, 1.0) };
        pic.put(m, plain(vec3(at.x, y, at.y), d.x.atan2(d.y), Vec3::splat(size), 41));
    }
    for (from, to, u) in &d.arrows {
        // It flies in a shallow arc and stands in the ground for a moment.
        let k = u.min(1.0);
        let at = from.lerp(*to, k);
        let d = *to - *from;
        let y = lerp(w.h(*from) + 1.3, surface(*to) + 0.35, k) + k * (1.0 - k) * d.length() * 0.12;
        pic.put(M::Arrow, plain(vec3(at.x, y, at.y), d.x.atan2(d.y), Vec3::ONE, 41));
    }
}

/// Butterflies over the summer grass.
pub(super) fn butterflies(pic: &mut View) {
    let (s, cam, eye, t, y) = (pic.s, pic.cam, pic.eye, pic.t, pic.y);
    let w = &s.world;
    if cam.dist < 80.0 && s.wet < 0.3 && (7.0..19.0).contains(&s.hour()) && (0.8..4.6).contains(&y) {
        for k in 0..64 {
            let cell = (cam.at / 9.0).floor() + vec2((k % 8) as f32 - 4.0, (k / 8) as f32 - 4.0);
            let r = hash2(cell.x as i32, cell.y as i32, 71);
            if r > 0.45 {
                continue;
            }
            let u = t * (0.25 + r * 0.3) + r * 90.0;
            let at = (cell + vec2(0.5 + 0.45 * u.sin(), 0.5 + 0.45 * (u * 1.37).cos())) * 9.0;
            if w.is_water(at) || w.h(at) > 26.0 {
                continue;
            }
            let p = vec3(at.x, w.h(at) + 0.7 + 0.35 * (u * 4.0).sin(), at.y);
            if (p - eye).length() < 70.0 && pic.sees(p, 0.5) {
                let mut i = plain(p, u * 1.3, vec3(0.26, 0.26, 0.42), 23);
                i.ph = r * 40.0;
                i.c1 = [[248, 236, 150, 255], [250, 250, 244, 255], [226, 128, 52, 255], [120, 150, 226, 255]][(r * 97.0) as usize % 4];
                pic.put(M::Bird, i);
            }
        }
    }
}

/// Small birds.
pub(super) fn flocks(pic: &mut View, d: &Decor) {
    let (eye, t) = (pic.eye, pic.t);
    for fk in &d.flocks {
        let k = if fk.life < 2.0 { fk.life * 0.5 } else { 1.0 };
        for i in 0..fk.n {
            let a = i as f32 * 2.4;
            let r = 0.8 + (i as f32).sqrt() * if fk.gull { 1.8 } else { 0.9 };
            let w = t * 0.7 + i as f32;
            let p = fk.c + vec3(a.cos() * r + w.sin() * 0.6, (w * 1.3).sin() * 0.7 + (i % 3) as f32 * 0.5, a.sin() * r + w.cos() * 0.6);
            if pic.sees(p, 1.0) && (p - eye).length() > 9.0 {
                let sz = if fk.gull { 1.25 } else { 0.8 };
                let mut q = plain(p, fk.dir + (w * 0.8).sin() * 0.25, Vec3::splat(sz * k), 23);
                q.ph = i as f32 * 1.7;
                q.c1 = if fk.gull { [240, 240, 238, 255] } else { [56, 50, 48, 255] };
                pic.put(M::Bird, q);
            }
        }
    }
}
