//! People, their rams and their camps.
use super::*;

/// Rams, and those who swing them: who they are, and how far they have drawn back.
pub(super) fn rams(pic: &mut View, d: &Decor) -> Vec<(u32, Vec2)> {
    let s = pic.s;
    let mut crew: Vec<(u32, Vec2)> = vec![];
    for h in s.hosts.iter().filter(|h| h.besieging()) {
        let Some((gate, out)) = s.before_gate(h) else { continue };
        let six: Vec<u32> = h.members.iter().take(crate::sim::alarm::RAM).copied().collect();
        if six.iter().filter(|&&m| (s.p(m).pos - gate).length() < 6.0).count() < 2 || !s.sees_host(pic.x.me, h) {
            continue;
        }
        let back = out * drawn_back(d.time);
        crew.extend(six.into_iter().filter(|&m| (s.p(m).pos - gate).length() < 6.0).map(|m| (m, back)));
        let p = pic.ground(gate + out * 3.45 + back);
        if pic.sees(p, 4.0) {
            pic.put(M::Ram, plain(p, (-out.x).atan2(-out.y), Vec3::ONE, 41));
        }
    }
    crew
}

/// What somebody in a host wears over their clothes.
fn coat(s: &Sim, id: u32) -> M {
    match s.armour(id) {
        Some(Shop::Mail) => M::Mail,
        Some(Shop::Leather) => M::Jerkin,
        Some(Shop::Padding) => M::Padded,
        _ => M::Tabard,
    }
}

fn from_the_shed(s: &Sim, id: u32) -> M {
    match s.makeshift(id) {
        Makeshift::Fork => M::Fork,
        Makeshift::Axe => M::WarAxe,
        Makeshift::Spear => M::Spear,
    }
}

/// Everybody who is out of doors.
pub(super) fn people(pic: &mut View, d: &mut Decor, crew: &[(u32, Vec2)]) {
    let (s, x, eye, t, dt, day, hour) = (pic.s, pic.x, pic.eye, pic.t, pic.dt, pic.s.day, pic.s.hour());
    d.walk.resize(s.people.len(), 0.0);
    d.pace.resize(s.people.len(), -1.0);
    let unseen = s.unseen(pic.x.me);
    for &id in &s.live {
        let p = s.p(id);
        if p.inside || p.host.is_some_and(|h| unseen.contains(&h)) {
            continue;
        }
        let pos = p.prev.lerp(p.pos, x.alpha);
        let v = (p.pos - p.prev).length() / DT;
        // Somebody who keeps pace with a column takes a step now and then a moment late. Their legs do not show it.
        let v = steady(&mut d.pace[id as usize], v, dt);
        d.walk[id as usize] += v * dt * 4.6;
        let ram = crew.iter().find(|c| c.0 == id).map(|c| c.1);
        let pos = pos + ram.unwrap_or_default();
        let mut at = vec3(pos.x, s.world.stand(pos), pos.y);
        if p.task.kind == Kind::Guard && p.task.doing && p.host.is_none() {
            // Up on the towers beside the gate.
            if let Some(g) = s.town(p.village as usize).wall.as_ref().and_then(|w| w.segs.get(p.task.r as usize)) {
                let q = if id % 2 == 0 { g.b } else { g.a } + Vec2::from_angle(id as f32 * 2.4) * 0.65;
                at = vec3(q.x, pic.ground(if id % 2 == 0 { g.b } else { g.a }).y + 5.0, q.y);
            }
        }
        let q = (at - eye).length();
        if q > pic.far(620.0) || !pic.sees(at, 1.5) {
            continue;
        }
        let age = p.age(day);
        let size = if age < 16.0 { lerp(0.42, 0.98, (age / 16.0).powf(0.8)) } else { 0.97 + (id % 9) as f32 * 0.012 };
        // People are drawn a little larger from far away so that they can still be seen.
        let size = size * lerp(1.0, 1.75, sstep(90.0, 420.0, q));
        let host = p.host.and_then(|h| s.host(h));
        let walking = v > 0.15;
        let mounted = p.captain;
        let an = pose(s, p, host, walking, ram.is_some());
        let cloth = CLOTH[p.cloth as usize % 14];
        let old = age > 58.0;
        let mut c1 = rgb(cloth);
        c1[3] = if old { 6 } else { p.hair };
        let realm = rgb(REALM_RGB[host.map_or(s.villages[p.village as usize].realm, |h| h.realm) as usize]);
        let under = if p.female { rgb(CLOTH[(p.cloth as usize / 14 + 3) % 14]) } else { rgb(TROUSER[p.cloth as usize / 20 % 5]) };
        let mut i = Inst {
            p: at,
            yaw: p.yaw,
            s: Vec3::splat(size),
            ph: if walking && an != 11 { d.walk[id as usize] } else { id as f32 * 1.37 % 40.0 },
            c1,
            c2: under,
            c3: rgb(SKINS[p.skin as usize]),
            an,
        };
        if p.afloat {
            let bob = (t * 1.1 + id as f32).sin() * 0.05;
            let mut bt = plain(vec3(at.x, bob + 0.04, at.z), p.yaw, Vec3::ONE, 41);
            bt.ph = 0.0;
            pic.put(M::Boat, bt);
            at.y = bob + 0.04;
            i.p.y = at.y + if an == 6 { 0.12 } else { 0.14 };
        }
        if mounted && an == 13 {
            let mut h = plain(at, p.yaw, Vec3::splat(size), if walking { 21 } else { 20 });
            h.ph = d.walk[id as usize] * 0.8;
            h.c1 = [[122, 82, 54, 255], [206, 196, 180, 255], [74, 56, 46, 255], [158, 116, 74, 255]][id as usize % 4];
            h.c2 = realm;
            pic.put(M::Horse, h);
            i.p.y += 0.70 * size;
        }
        if q > pic.far(260.0) {
            pic.put(if p.female { M::Woman } else { M::Man }, i);
            if p.captain {
                let mut j = i;
                j.c2 = realm;
                pic.put(M::Banner, j);
            } else if host.is_some() {
                let mut j = i;
                j.c2 = realm;
                pic.put(coat(s, id), j);
            }
            continue;
        }
        pic.put(if p.female { M::Woman } else { M::Man }, i);
        let mut add = |m: M, c2: [u8; 4]| {
            let mut j = i;
            j.c2 = c2;
            pic.put(m, j);
        };
        if !p.female && age > 24.0 && id % 5 < 3 {
            add(M::Beard, under);
        }
        if host.is_some() {
            // A helmet is for seasoned soldiers, and shows how far they have come.
            let old = s.standing(id) >= 2;
            add(coat(s, id), realm);
            if old {
                add(M::Helm, realm);
            }
            if p.captain {
                add(M::Cape, realm);
                if !old {
                    add(M::Helmet, realm);
                }
                add(M::Banner, realm);
                if s.gear(id) == Some(Make::Swords) {
                    add(M::Sword, realm);
                }
            } else {
                match s.gear(id) {
                    _ if ram.is_some() => {}
                    Some(Make::Bows) => add(M::Bow, realm),
                    Some(_) => add(M::Sword, realm),
                    None => add(from_the_shed(s, id), realm),
                }
            }
            if s.shielded_by_hand(id) && ram.is_none() {
                add(M::Shield, realm);
            }
            continue;
        }
        let cold = s.snow > 0.4 || s.wet > 0.6;
        if cold && age > 3.0 {
            add(M::Hood, rgb(CLOTH[(p.cloth as usize / 9) % 14]));
        } else if matches!(p.job, Job::Farmer | Job::Fisher | Job::Shepherd) && id % 4 != 0 && (6.0..19.0).contains(&hour) {
            add(M::StrawHat, under);
        } else if p.job == Job::Keeper || p.job == Job::Healer {
            add(M::Hood, if p.job == Job::Keeper { [90, 84, 110, 255] } else { [104, 128, 96, 255] });
        }
        match p.task.kind {
            Kind::Sow if p.task.doing && id % 9 < s.town(p.village as usize).has(Make::Ploughs) as u32 => add(M::Plough, under),
            Kind::Sow | Kind::Tend | Kind::Harvest => add(M::Hoe, under),
            Kind::Dig => add(M::Pick, under),
            Kind::Guard => add(if s.town(p.village as usize).has(Make::Bows) > 0 { M::Bow } else { M::Spear }, under),
            Kind::Ready => add(from_the_shed(s, id), under),
            Kind::Chop | Kind::Fell | Kind::Split => add(M::Axe, under),
            Kind::Fish | Kind::Angle => add(M::Rod, under),
            Kind::Herd => add(M::Crook, under),
            Kind::Hunt | Kind::Fetch => add(M::Bow, under),
            Kind::Smith | Kind::Build | Kind::Raise | Kind::Mend if p.job != Job::Child => add(M::Hammer, under),
            _ => {}
        }
        match p.carry {
            Item::Sheaf => add(M::Sheaf, under),
            Item::Log | Item::Poles => add(M::LogLoad, under),
            Item::FishBasket => add(M::Basket, under),
            Item::Sack | Item::Game | Item::SmallGame | Item::Boar | Item::Pelt | Item::Ore => add(M::Sack, under),
            Item::Cart => {
                let mut j = i;
                j.an = 0;
                j.c2 = realm;
                pic.put(M::Cart, j);
            }
            _ => {}
        }
    }
}

/// How fast something moves, without the jerks.
fn steady(pace: &mut f32, v: f32, dt: f32) -> f32 {
    *pace = if *pace < 0.0 { v } else { *pace + (v - *pace) * (dt * 8.0).min(1.0) };
    *pace
}

/// A cart with its horse, somewhere behind a host.
pub struct Wagon {
    horse: Vec2,
    axle: Vec2,
    pace: f32,
    gait: f32,
}
/// From the horse to the axle, and from one horse to the next, in metres.
const SHAFT: f32 = 2.35;
const APART: f32 = 5.2;

/// The point so many metres back along a trail, if it is that long.
fn back_along(trail: &std::collections::VecDeque<Vec2>, mut m: f32) -> Option<Vec2> {
    for (&a, &b) in trail.iter().zip(trail.iter().skip(1)) {
        let l = (b - a).length();
        if m <= l {
            return Some(a.lerp(b, (m / l.max(1e-4)).max(0.0)));
        }
        m -= l;
    }
    None
}
/// Out of the way, for the carts of a host that has not come from anywhere yet.
fn parked(s: &Sim, h: &Host, k: usize) -> (Vec2, Vec2) {
    let at = |j: usize| {
        let a = h.id as f32 * 2.1 + (k * 5 + j) as f32 * 0.12;
        let out = Vec2::from_angle(a);
        let horse = h.pos + out * (11.0 + (j / 12) as f32 * 2.0);
        (horse, horse - out.perp() * SHAFT)
    };
    let free = |p: Vec2| s.world.walkable(p) && s.world.occ_at(p) == 0;
    (0..60).map(at).find(|w| free(w.0) && free(w.1)).unwrap_or(at(0))
}

/// What a host has with it comes along behind on carts. They stop where they are on the road when the host does.
pub(super) fn trains(pic: &mut View, d: &mut Decor) {
    let (s, eye, dt) = (pic.s, pic.eye, pic.dt);
    d.trains.retain(|&h, _| s.host(h).is_some());
    let unseen = s.unseen(pic.x.me);
    for h in s.hosts.iter().filter(|h| h.regular()) {
        let (food, arms) = s.baggage(h);
        let marching = !h.path.is_empty();
        let train = d.trains.entry(h.id).or_default();
        // A cart that has been emptied rolls along until the next halt.
        let n = if marching { s.carts(h).max(train.len()) } else { s.carts(h) };
        train.truncate(n);
        // How far the host is past the newest point of its trail, at the moment the picture shows.
        let cap = s.p(h.captain);
        let ahead = h.trail.front().map_or(0.0, |t| (h.pos - *t).length()) - if marching { (1.0 - pic.x.alpha) * (cap.pos - cap.prev).length() } else { 0.0 };
        for k in 0..n {
            let m = h.column() + 3.5 + k as f32 * APART - ahead;
            let spot = back_along(&h.trail, m);
            if train.get(k).is_none_or(|w| spot.is_some_and(|p| (p - w.horse).length() > 45.0)) {
                let (horse, axle) = spot.zip(back_along(&h.trail, m + SHAFT)).unwrap_or_else(|| parked(s, h, k));
                let w = Wagon { horse, axle, pace: -1.0, gait: (h.id as usize * 3 + k) as f32 * 1.9 };
                if k < train.len() { train[k] = w } else { train.push(w) }
            }
            let w = &mut train[k];
            // Until the trail is long enough they wait for the column to pass.
            let way = spot.unwrap_or(w.horse) - w.horse;
            let step = way.length().min(4.5 * dt);
            w.horse += way.normalize_or_zero() * step;
            let dir = (w.horse - w.axle).normalize_or(Vec2::Y);
            w.axle = w.horse - dir * SHAFT;
            let now = if dt > 0.0 { step / dt } else { w.pace.max(0.0) };
            let v = steady(&mut w.pace, now, dt);
            w.gait += v * dt;
            let at = |p: Vec2| vec3(p.x, s.world.stand(p), p.y);
            let p = at(w.horse);
            let q = (p - eye).length();
            if unseen.contains(&h.id) || q > pic.far(520.0) || !pic.sees(p, 4.0) {
                continue;
            }
            // Larger from far away, like the people.
            let size = lerp(1.0, 1.5, sstep(90.0, 420.0, q));
            let yaw = dir.x.atan2(dir.y);
            let mut horse = plain(p, yaw, Vec3::splat(size), if v > 0.15 { 21 } else { 20 });
            horse.ph = w.gait * 3.7;
            horse.c1 = [[104, 74, 54, 255], [150, 116, 82, 255], [86, 72, 64, 255]][(h.id as usize + k) % 3];
            horse.c2 = rgb(REALM_RGB[h.realm as usize]);
            pic.put(M::Horse, horse);
            let a = at(w.horse - dir * SHAFT * size);
            let mut cart = plain(a, yaw, Vec3::splat(size), 38);
            cart.ph = w.gait / (0.45 * size) % 6.2832;
            // Uphill or down: the shader reads the slope from here.
            let pitch = ((p.y - a.y) / (SHAFT * size)).atan().clamp(-0.9, 0.9);
            cart.c3[0] = ((pitch * 0.5 + 0.5) * 255.0).round() as u8;
            pic.put(M::Wagon, cart);
            // The food is on the first carts, and the weapons come after it.
            let on = |from: f32, to: f32| (to.min(k as f32 + 1.0) - from.max(k as f32)).max(0.0);
            let (f, a) = (on(0.0, food), on(food, food + arms));
            if f > 0.05 {
                pic.put(M::WagonFood, cart);
            }
            if f > 0.5 && a < 0.05 {
                pic.put(M::WagonMore, cart);
            }
            if a >= 0.05 {
                pic.put(M::WagonArms, cart);
            }
        }
    }
}

/// Camps of halted hosts away from any village.
pub(super) fn camps(pic: &mut View) {
    let (s, focus) = (pic.s, pic.focus);
    let unseen = s.unseen(pic.x.me);
    for h in &s.hosts {
        let p = pic.ground(h.pos);
        if unseen.contains(&h.id) || !h.path.is_empty() || h.fighting() || h.halted < 3.0 || s.villages.iter().any(|v| (v.c - h.pos).length() < 16.0) || !pic.sees(p, 10.0) {
            continue;
        }
        pic.put(M::Bonfire, plain(p, 0.0, Vec3::splat(0.6), 41));
        pic.fire(p + Vec3::Y * 0.25, 0.55, (p - focus).length());
        for k in 0..(2 + h.size() / 5).min(8) {
            let a = k as f32 * 0.9 + 0.4;
            let q = h.pos + Vec2::from_angle(a) * (6.6 + (k % 2) as f32 * 1.4);
            let mut i = plain(pic.ground(q), -a + 1.5708, Vec3::ONE * 1.15, 41);
            i.c1 = [226, 214, 188, 255];
            i.c2 = rgb(REALM_RGB[h.realm as usize]);
            pic.put(M::Tent, i);
        }
    }
}

/// Which way of moving suits what somebody is doing. The numbers are those of the shader.
fn pose(s: &Sim, p: &Person, host: Option<&Host>, walking: bool, at_ram: bool) -> u32 {
    if p.afloat {
        if walking { 11 } else { 6 }
    } else if p.captain && host.is_some_and(|h| !h.fighting()) {
        13
    } else if walking && p.task.kind != Kind::Feast {
        match p.carry {
            Item::Log | Item::Poles | Item::Sheaf => 10,
            Item::Cart => 12,
            _ => 2,
        }
    } else {
        match p.task.kind {
            _ if at_ram => 12,
            _ if host.is_some_and(|h| h.besieging()) => 1,
            Kind::Guard if s.ticks < s.town(p.village as usize).siege + 100 && s.town(p.village as usize).siege > 0 => 14,
            Kind::Sow | Kind::Tend | Kind::Harvest | Kind::Herbs => 3,
            Kind::Chop | Kind::Split | Kind::Smith | Kind::Build | Kind::Dig | Kind::Fell | Kind::Raise => 4,
            Kind::Mend if p.job != Job::Child => 4,
            Kind::Fish | Kind::Angle => 6,
            Kind::Hunt => 14,
            Kind::Fetch => 3,
            Kind::Feed => 9,
            Kind::Watch => if p.id % 2 == 0 { 5 } else { 1 },
            Kind::Feast if p.task.r == 1 => 7,
            Kind::Feast => if p.id % 2 == 0 { 9 } else { 5 },
            Kind::Fight => 8,
            Kind::Talk if p.task.r > 0 => 9,
            Kind::Tale if p.task.r == 1 => 9,
            Kind::Tale | Kind::Sit => 5,
            Kind::Trade | Kind::Keep | Kind::Spy => 9,
            Kind::March if host.is_some_and(|h| h.facing().is_some()) => 1,
            Kind::March if host.is_some_and(|h| h.path.is_empty()) => if p.id % 3 == 0 { 9 } else { 5 },
            Kind::Play => 7,
            _ => 1,
        }
    }
}
