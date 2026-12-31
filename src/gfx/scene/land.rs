//! The land and what is built on it.
use super::*;

/// How many seconds a felled tree is seen lying there.
const LIES: f32 = 24.0;

/// Trees in leaf, in blossom and bare, and what the wind takes off them.
pub(super) fn trees(pic: &mut View, d: &Decor) {
    let (s, cam, eye, focus, day, y) = (pic.s, pic.cam, pic.eye, pic.focus, pic.s.day, pic.y);
    let bloom = (1.0 - sstep(0.9, 1.7, y)) * sstep(0.0, 0.2, y);
    let fall = sstep(4.0, 4.6, y) * (1.0 - sstep(6.2, 6.8, y));
    let mut drift = 0;
    for tr in &s.world.trees {
        let p = pic.ground(tr.p);
        let q = (p - eye).length();
        if q > 1500.0 || !pic.sees(p + Vec3::Y * 3.0, 4.0) {
            continue;
        }
        let yaw = tr.size * 40.0;
        if tr.stump {
            if tr.t > 1e9 {
                continue; // cleared for building
            }
            if q < pic.far(260.0) {
                pic.put(M::Stump, plain(p, yaw, Vec3::splat(tr.size), 30));
                // It topples away from the village, and lies there for a while.
                let since = (day - tr.t) * DAY + pic.x.alpha * DT;
                if (0.0..LIES).contains(&since) {
                    let away = s.villages.iter().map(|v| tr.p - v.c).min_by(|a, b| a.length_squared().total_cmp(&b.length_squared())).unwrap_or(Vec2::X);
                    let m = [M::Pine, M::Oak, M::Birch][tr.kind.min(2) as usize];
                    let k = tr.size * (1.0 - sstep(LIES - 4.0, LIES, since));
                    let mut i = plain(p + Vec3::Y * 0.25 * tr.size, away.x.atan2(away.y), Vec3::splat(k.max(0.01)), 37);
                    i.ph = 1.45 * (since / 1.7).min(1.0).powf(2.4);
                    pic.put(m, i);
                }
            }
            continue;
        }
        let k = tr.size * tr.growth(day);
        if cam.dist < 45.0 && q < 60.0 {
            // Up close, a crown between the eye and what it looks at would fill the whole picture.
            let (c, to) = (p + Vec3::Y * 3.4 * k, focus - eye);
            let u = ((c - eye).dot(to) / to.length_squared()).clamp(0.0, 1.0);
            if (eye + to * u - c).length() < 2.5 * k {
                continue;
            }
        }
        let lod = if q < pic.far(75.0) { 0 } else if q < pic.far(240.0) { 1 } else { 2 };
        let m = match tr.kind {
            0 => [M::Pine, M::PineFar, M::PineFar][lod],
            1 => [M::Oak, M::OakFar, M::OakTiny][lod],
            _ => [M::Birch, M::BirchFar, M::BirchTiny][lod],
        };
        let mut i = plain(p, yaw, vec3(k, k * (0.9 + (tr.size * 13.0).fract() * 0.25), k), 30);
        i.ph = gust(tr.p, d.blown, d.wind).max(0.001);
        // Now and then a wild cherry, white or pink in spring.
        let odd = (tr.size * 977.0).fract();
        let cherry = tr.kind == 1 && odd < 0.14;
        if cherry && bloom > 0.0 {
            i.c1 = if odd < 0.07 { [250, 206, 218, 0] } else { [250, 244, 236, 0] };
            i.c1[3] = (255.0 * (1.0 - bloom)) as u8;
        }
        // Leaves, or petals, on the wind.
        let shed = if cherry && bloom > 0.0 { 0.8 } else if tr.kind > 0 { fall * 0.7 } else { 0.0 };
        if q < 110.0 && k > 0.5 && drift < 260 && (tr.size * 311.0).fract() < shed {
            drift += 1;
            pic.puffs.push([p.x, p.y, p.z, if cherry && bloom > 0.0 { 4.0 } else { 3.0 }, 1.0, odd * 50.0, k * 5.0, 0.0]);
        }
        pic.put(m, i);
    }
}

/// Rocks, bushes, fences and bridges.
pub(super) fn odds(pic: &mut View, d: &Decor) {
    let (s, eye) = (pic.s, pic.eye);
    for (p, k) in &d.rocks {
        let q = pic.ground(*p);
        if (q - eye).length() < pic.far(260.0) && pic.sees(q, 1.5) {
            pic.put(M::Rock, plain(q - Vec3::Y * 0.25 * *k, k * 37.0, vec3(*k, k * 0.8, k * 1.1), 30));
        }
    }
    for q in s.world.falls() {
        let f = q.foot();
        let away = (f - eye).length();
        if away > pic.far(420.0) || !pic.sees(f, q.drop() + 4.0) {
            continue;
        }
        let odd = hash2(q.lip.x as i32, q.lip.y as i32, 41);
        // Boulders that came down with it lie on either side of the foot.
        for k in 0..6 {
            let r = |n: u32| hash2(k, (odd * 1000.0) as i32, n);
            let sd = if k % 2 == 0 { 1.0 } else { -1.0 };
            let size = (0.6 + 0.7 * r(1)) * (0.7 + q.drop() * 0.08);
            let p = q.lip + q.dir * (0.3 + r(2) * (1.5 + q.drop() * 0.45)) + q.dir.perp() * sd * (q.w * (0.8 + 0.35 * r(3)) + 0.2);
            let y = s.world.h(p).max(q.low - 0.35);
            pic.put(M::Rock, plain(vec3(p.x, y - 0.1, p.y), r(4) * 6.28, vec3(size, size * (0.7 + 0.5 * r(5)), size * 1.1), 30));
        }
        let to = q.dir.y.atan2(q.dir.x);
        let parts: &[f32] = if away < 160.0 { &[7.0, 8.0, 8.0] } else { &[7.0] };
        for (i, kind) in parts.iter().enumerate() {
            pic.puffs.push([f.x, f.y, f.z, *kind, q.drop(), odd * 50.0 + i as f32 * 3.0, q.w, to]);
        }
    }
    for (p, k) in &d.bushes {
        let q = pic.ground(*p);
        if (q - eye).length() < pic.far(240.0) && pic.sees(q, 1.5) {
            pic.put(M::Bush, plain(q, k * 71.0, vec3(*k, k * (0.8 + (k * 19.0).fract() * 0.4), *k), 30));
        }
    }
    for (p, yaw) in &d.fences {
        let q = pic.ground(*p);
        if (q - eye).length() < pic.far(320.0) && pic.sees(q, 1.0) {
            pic.put(M::Fence, plain(q, yaw + 1.5708, Vec3::ONE, 30));
        }
    }
    for br in &s.world.bridges {
        let q = vec3(br.p.x, br.y, br.p.y);
        if pic.sees(q, br.len) {
            pic.put(M::Bridge, plain(q, br.dir.x.atan2(br.dir.y), vec3(1.0, 1.0, br.len), 41));
        }
    }
}

/// Houses, with their smoke and lit doors.
pub(super) fn buildings(pic: &mut View) {
    let (s, eye, focus, hour, night) = (pic.s, pic.eye, pic.focus, pic.s.hour(), pic.night);
    for bd in &s.buildings {
        let mut p = pic.ground(bd.p);
        if (p - eye).length() > 1300.0 || !pic.sees(p, 9.0) {
            continue;
        }
        let near = (p - eye).length() < 420.0;
        let yaw = bd.dir.x.atan2(bd.dir.y);
        let realm = rgb(REALM_RGB[s.villages[bd.village as usize].realm as usize]);
        let m = match bd.kind {
            BKind::Cottage => M::Cottage,
            BKind::Longhouse => M::Longhouse,
            BKind::Tall => M::Tall,
            BKind::Hall => M::Hall,
            BKind::Smithy => M::Smithy,
            BKind::Barn => M::Barn,
            BKind::Mill => M::Mill,
            BKind::Well => M::Well,
            BKind::Jetty => M::Jetty,
            BKind::Stall => M::Stall,
            BKind::Mine => M::Mine,
            BKind::Monument => M::Monument,
        };
        if bd.kind == BKind::Jetty {
            p.y = 0.0;
        }
        let mut i = plain(p, yaw, Vec3::ONE, 40);
        i.c1 = rgb(WALL[bd.hue as usize % 6]);
        i.c2 = if bd.kind == BKind::Stall { realm } else { rgb(ROOF[bd.hue as usize / 7 % 6]) };
        if bd.built < 1.0 {
            pic.put(M::Scaffold, plain(p, yaw, if bd.kind == BKind::Monument { vec3(0.5, 0.85, 0.65) } else { Vec3::ONE }, 41));
            i.s = vec3(1.0, bd.built.max(0.04), 1.0);
            if bd.kind == BKind::Monument {
                i.s.y = (bd.built * 1.5).clamp(0.06, 1.0); // the base first
            }
        }
        pic.put(m, i);
        if bd.kind == BKind::Monument && bd.built > 0.8 {
            pic.put(M::Statue, plain(p, yaw, Vec3::ONE, 40));
        }
        if bd.kind == BKind::Mill {
            i.ph = bd.hue as f32;
            pic.put(M::Sails, i);
        }
        if bd.kind == BKind::Hall {
            let q = bd.p + bd.dir * 6.6 + bd.dir.perp() * 3.2;
            let mut i = plain(pic.ground(q), -2.034, Vec3::ONE, 41); // the flag flies downwind
            i.c2 = realm;
            pic.put(M::Pole, i);
        }
        if bd.kind == BKind::Smithy && near && bd.built >= 1.0 {
            for q in s.blocks(bd.village as usize) {
                pic.put(M::Block, plain(pic.ground(q), q.x * 7.0, Vec3::ONE, 41));
            }
        }
        if bd.kind == BKind::Smithy && near {
            // What the smith has ready, on a rack beside the door.
            let town = s.town(bd.village as usize);
            let (n, bows) = (town.weapons().min(12), town.has(Make::Bows));
            if n > 0 {
                let mid = bd.p + bd.dir * 3.3 + vec2(bd.dir.y, -bd.dir.x) * -1.3;
                pic.put(M::Rack, plain(pic.ground(mid), yaw, Vec3::ONE, 41));
                for k in 0..n {
                    let q = mid + vec2(bd.dir.y, -bd.dir.x) * (k as f32 * 0.17 - 0.93);
                    let m = if k < bows { M::RackBow } else { M::RackSword };
                    pic.put(m, plain(vec3(q.x, s.world.h(mid), q.y), yaw, Vec3::ONE, 41));
                }
            }
        }
        if bd.kind == BKind::Smithy && near && bd.built >= 1.0 {
            // What the village gives its soldiers, on the side where there are no logs.
            for (k, w) in s.shops(bd.village as usize).into_iter().enumerate() {
                let q = bd.p + bd.dir.perp() * 4.0 + bd.dir * (1.1 - 2.2 * k as f32);
                if !s.world.walkable(q) {
                    continue;
                }
                let m = match w {
                    Shop::Leather => M::WareLeather,
                    Shop::Mail => M::WareMail,
                    Shop::Padding => M::WarePadded,
                    Shop::Shields => M::WareShield,
                    Shop::Salve => M::WareSalve,
                    Shop::Pots => M::WarePots,
                };
                let mut i = plain(pic.ground(q), yaw, Vec3::ONE, 41);
                i.c2 = realm;
                pic.put(m, i);
            }
        }
        let side = bd.dir.perp();
        let chim = match bd.kind {
            BKind::Cottage => Some((-side * 1.35 - bd.dir * 0.75, 4.5, 1.0)),
            BKind::Longhouse => Some((side * 1.6 - bd.dir * 0.5, 4.5, 1.0)),
            BKind::Tall => Some((side * 1.2 + bd.dir * 0.7, 6.0, 1.0)),
            BKind::Smithy => Some((side * 1.5, 4.6, 1.7)),
            _ => None,
        };
        if let Some((o, h, k)) = chim.filter(|_| near && bd.built >= 1.0) {
            let cook = sstep(5.0, 6.5, hour) * (1.0 - sstep(8.0, 10.0, hour)) + sstep(11.0, 12.0, hour) * (1.0 - sstep(13.0, 14.0, hour)) + sstep(16.0, 18.0, hour);
            let cold = if s.season() == Season::Winter { 0.8 } else { 0.25 };
            let k = k * (cold + cook).min(1.2) * if bd.folk.is_empty() && bd.kind != BKind::Smithy { 0.0 } else { 1.0 };
            if k > 0.1 {
                pic.puffs.push([p.x + o.x, p.y + h, p.z + o.y, 0.0, k, bd.hue as f32 * 0.37, 0.8, 0.0]);
            }
        }
        if near && night > 0.3 && bd.kind.is_home() && !bd.folk.is_empty() {
            let q = bd.door();
            pic.lights.push(((p - focus).length(), [vec4(q.x, p.y + 1.6, q.y, 6.5), vec4(1.5, 0.75, 0.28, 0.0) * night]));
        }
    }
}

/// Palisades with a tower on either side of every gate, and gates that swing.
pub(super) fn walls(pic: &mut View, d: &mut Decor) {
    let (s, eye, dt) = (pic.s, pic.eye, pic.dt);
    for (vi, (v, town)) in s.villages.iter().zip(&s.craft.towns).enumerate() {
        let Some(wall) = &town.wall else { continue };
        let doors = &mut d.doors;
        if !pic.sees(pic.ground(v.c), 75.0) || (pic.ground(v.c) - eye).length() > 1300.0 {
            continue;
        }
        if let Some(g) = wall.segs.iter().find(|g| g.part != Part::Gap && g.built < 1.0).filter(|_| town.guard && town.poles >= 1.0) {
            // Poles that wait to be set.
            let (q, d) = (g.within(3.6), g.dir());
            pic.put(M::Poles, plain(pic.ground(q), d.x.atan2(d.y), Vec3::ONE, 41));
        }
        let realm = rgb(REALM_RGB[v.realm as usize]);
        let n = wall.segs.len();
        let alarm = s.alarm(vi).filter(|_| town.shut());
        // While the bell rings a gate only opens for those who still come running.
        let late: Vec<Vec2> = if alarm.is_none() { vec![] } else {
            v.folk.iter().map(|&p| s.p(p)).filter(|p| !p.inside && p.host.is_none() && p.task.kind != Kind::Guard && !p.path.is_empty()).map(|p| p.pos).collect()
        };
        // And one that opens to nobody shuts when a stranger comes up to it.
        let foreign: Vec<Vec2> = if !s.holds_out(vi) { vec![] } else {
            s.hosts.iter().filter(|h| h.realm != v.realm && h.regular() && (h.pos - v.c).length() < 90.0 && !wall.encloses(h.pos)).map(|h| h.pos).collect()
        };
        let beaten = alarm.and_then(|a| a.gate).filter(|_| s.ticks < town.siege + 60 && town.siege > 0);
        for (i, g) in wall.segs.iter().enumerate() {
            let before = &wall.segs[(i + n - 1) % n];
            let d = g.dir();
            let (yaw, len) = (d.x.atan2(d.y), (g.b - g.a).length());
            let (pa, pb) = (pic.ground(g.a), pic.ground(g.b));
            let up = |k: f32| 0.12 + 0.88 * k;
            // A stout post stands wherever two stretches meet, and hides the step between them.
            let made = g.built.max(before.built);
            if made > 0.0 {
                let gate = g.part == Part::Gate || before.part == Part::Gate;
                let m = if gate { M::Tower } else { M::Pier };
                pic.put(m, plain(pa, yaw, vec3(1.0, up(made), 1.0), 41));
                if g.part == Part::Gate && g.built >= 1.0 {
                    let mut f = plain(pa + Vec3::Y * 4.6, -2.034, Vec3::splat(0.55), 41);
                    f.c2 = realm;
                    pic.put(M::Pole, f);
                }
            }
            if g.part == Part::Gap || g.built <= 0.0 {
                continue;
            }
            let low = (pa.y + pb.y) * 0.5;
            let at = vec3(g.mid().x, low, g.mid().y);
            if g.part == Part::Wall {
                pic.put(M::Wall, plain(at, yaw, vec3(1.0, up(g.built), len), 41));
                continue;
            }
            if g.built >= 1.0 {
                pic.put(M::Gate, plain(at, yaw, vec3(1.0, 1.0, len), 41));
                if wall.gate > 0.0 {
                    let wide = (len * 0.5 - 1.2) / 1.56;
                    let aim = if alarm.is_none() && !foreign.iter().any(|p| (*p - g.mid()).length() < 16.0) || alarm.is_some() && (beaten != Some(i) && late.iter().any(|p| (*p - g.mid()).length() < 7.0)) { 1.0f32 } else { 0.0 };
                    let open = doors.entry((vi, i)).or_insert(aim);
                    *open += (aim - *open).clamp(-dt * 1.4, dt * 1.4);
                    let open = *open;
                    for e in [-1.0f32, 1.0] {
                        let q = g.mid() + d * e * (len * 0.5 - 1.2);
                        let turned = if e < 0.0 { 0.0 } else { std::f32::consts::PI } - e * 1.75 * open;
                        pic.put(M::Leaf, plain(vec3(q.x, low, q.y), yaw + turned, vec3(1.0, 1.0, wide), 41));
                    }
                }
            }
        }
    }
}

/// The fire on the green with its benches, and the graves.
pub(super) fn greens(pic: &mut View) {
    let (s, eye, focus, day, hour) = (pic.s, pic.eye, pic.focus, pic.s.day, pic.s.hour());
    for v in &s.villages {
        let p = pic.ground(v.c);
        if (p - eye).length() > 700.0 || !pic.sees(p, 40.0) {
            continue;
        }
        pic.put(M::Bonfire, plain(p, 0.3, Vec3::splat(0.9), 41));
        for k in 0..5 {
            let a = k as f32 * 1.2566 + v.c.x;
            let q = v.c + Vec2::from_angle(a) * 6.6;
            pic.put(M::Bench, plain(pic.ground(q), -a + 1.5708, Vec3::ONE, 41));
        }
        let feast = v.feast.is_some_and(|f| f.0 == day as u32) && hour > 16.0 && hour < 23.0;
        let evening = (17.5..22.5).contains(&hour);
        if (feast || evening) && s.wet < 0.75 {
            let k = if feast { 1.7 } else { 0.75 };
            pic.fire(p + Vec3::Y * 0.4, k, (p - focus).length());
        }
    }
    // The burial ground may be in view when the green is not.
    for (i, (gp, _)) in s.villages.iter().flat_map(|v| v.graves.iter().enumerate()) {
        let p = pic.ground(*gp);
        if (p - eye).length() < 700.0 && pic.sees(p, 2.0) {
            pic.put(M::Grave, plain(p, 0.1 * ((i * 7 % 5) as f32 - 2.0), vec3(1.0, 0.85 + (i % 3) as f32 * 0.15, 1.0), 41));
        }
    }
}

/// What stands in the fields.
pub(super) fn crops(pic: &mut View) {
    let (s, eye, y) = (pic.s, pic.eye, pic.y);
    // Crops stand in rows and vanish from one end as they are cut.
    let grown = match y {
        y if y < 1.0 => 0.0,
        y if y < 4.0 => sstep(1.0, 3.6, y),
        _ => 1.0,
    };
    for fl in &s.fields {
        let p = pic.ground(fl.p);
        let q = (p - eye).length();
        if q > pic.far(620.0) || !pic.sees(p, 14.0) || fl.sown < 0.02 {
            continue;
        }
        let autumn = (4.0..7.0).contains(&y);
        let left = if autumn { fl.crop } else { 1.0 };
        let (st, wide) = if q < pic.far(170.0) { (0.62, 1.0) } else { (1.25, 2.0) };
        let (nx, nz) = ((fl.half.x * 2.0 / (st * 1.25)) as i32, (fl.half.y * 2.0 / st) as i32);
        let yaw = fl.dir.x.atan2(fl.dir.y);
        for j in 0..nz {
            let fz = j as f32 / nz as f32;
            let cut = fz >= left / (0.65 + 0.35 * fl.tended).max(0.1) * 1.0 && autumn;
            for i in 0..nx {
                let r = hash2(i, j, fl.p.x as u32);
                if r > fl.sown * 1.1 {
                    continue;
                }
                let o = fl.dir.perp() * ((i as f32 + 0.5) / nx as f32 * 2.0 - 1.0) * (fl.half.x - 0.4) + fl.dir * (fz * 2.0 - 0.97) * (fl.half.y - 0.3);
                let q = pic.ground(fl.p + o);
                if cut {
                    if i % 7 == 3 && j % 7 == 2 && wide == 1.0 && y < 6.0 {
                        pic.put(M::Stook, plain(q, r * 6.0, Vec3::splat(0.95), 41));
                    }
                    continue;
                }
                let h = (0.12 + grown * [0.95, 0.75, 0.6][fl.kind as usize]) * (0.85 + r * 0.3);
                pic.put(M::Crop, plain(q, yaw + r * 0.8, vec3(wide * 1.15, h, wide * 1.15), 30));
            }
        }
    }
}
