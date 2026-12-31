//! Veterans of renown, and the captains they follow.
use super::*;

fn soldier(arms: f32, archery: f32) -> Vec<f32> {
    vec![0.0, 0.0, 0.0, 0.0, arms, archery]
}

/// A land, the village of the player, and the host that is there from the start.
fn home() -> (Sim, usize, u32) {
    let s = Sim::new(7, Rivals::None);
    let v = s.villages.iter().position(|v| v.realm == PLAYER).unwrap();
    let h = s.hosts.iter().find(|h| h.realm == PLAYER).unwrap().id;
    (s, v, h)
}

#[test]
fn veterans_sail_with_their_captain() {
    let (mut s, _, h) = home();
    let (cap, m) = (s.host(h).unwrap().captain, s.host(h).unwrap().members.clone());
    let day = s.day;
    s.pm(cap).born = day - 30.0 * YEAR;
    for &x in &m[..4] {
        s.pm(x).born = day - 30.0 * YEAR;
        s.skills.insert(x, soldier(0.74, 0.0));
        s.learn(x, Knack::Arms, 0.2); // that makes them renowned
    }
    assert!(s.followers(cap).len() == 4 && told(&s, "and belongs to the retinue of"));
    // The oldest stays, and so does whoever is only seasoned.
    s.pm(m[0]).born = day - 57.0 * YEAR;
    s.skills.insert(m[4], soldier(0.6, 0.0));
    let go = s.sail_along(cap);
    assert!(go.len() == 3 && !go.contains(&m[0]) && !go.contains(&m[4]));
    let kin = s.household(go[0]);
    // They belong to the retinue after going home, too, and through a save.
    s.disband(h);
    s.saga.waiting.push(cap);
    let s = decode(&encode(&s).unwrap()).unwrap();
    assert!(s.sail_along(cap) == go);
    let mut n = s.set_sail(11, Rivals::None, None);
    let lead = n.hosts.iter().find(|h| h.realm == PLAYER).unwrap().clone();
    assert!(n.p(lead.captain).full() == s.p(cap).full());
    let old = n.followers(lead.captain);
    let names = |s: &Sim, l: &[Pid]| { let mut l: Vec<String> = l.iter().map(|&p| s.p(p).full()).collect(); l.sort(); l };
    assert!(names(&n, &old) == names(&s, &go) && old.iter().all(|&p| n.renowned(p) && lead.members.contains(&p)));
    assert!(kin.iter().all(|&k| n.live.iter().any(|&p| n.p(p).full() == s.p(k).full())));
    // Called up again, they come again. If the captain dies they are free.
    let v = n.p(lead.captain).village as usize;
    n.disband(lead.id);
    n.saga.waiting.push(lead.captain);
    // Nobody else gets them in the meantime.
    let other = n.raise_captain(v, PLAYER).unwrap();
    n.muster(other, v, 60);
    let rest: Vec<Pid> = old.iter().copied().filter(|&p| p != n.host(other).unwrap().captain).collect();
    assert!(rest.iter().all(|p| !n.host(other).unwrap().members.contains(p)));
    let again = n.call_up(lead.captain, v).unwrap();
    assert!(rest.iter().all(|p| n.host(again).unwrap().members.contains(p)));
    n.die(lead.captain, "in their sleep", End::Died);
    assert!(n.followers(lead.captain).is_empty());
}

#[test]
fn veterans_are_first_in_line_to_lead() {
    let (mut s, v, _) = home();
    let day = s.day;
    let who = s.able(v).find(|&p| (22.0..50.0).contains(&s.p(p).age(day)) && s.p(p).is(Trait::Timid)).or(s.able(v).find(|&p| (22.0..50.0).contains(&s.p(p).age(day)))).unwrap();
    (s.pm(who).health, s.pm(who).skill) = (100.0, 0.0);
    s.skills.insert(who, soldier(0.8, 0.0));
    let h = s.raise_captain(v, PLAYER).unwrap();
    assert!(s.host(h).unwrap().captain == who && told(&s, "a renowned soldier, is now a captain"));
    assert!(s.knack(who, Knack::Battle) > 0.3 && s.knack(who, Knack::March) > 0.25 && s.knack(who, Knack::Speech) == 0.0);
    // Somebody green starts with nothing.
    let h = s.raise_captain(v, PLAYER).unwrap();
    assert!(s.knack(s.host(h).unwrap().captain, Knack::Battle) == 0.0);
}

#[test]
fn veterans_get_the_right_weapons_first() {
    let (mut s, v, h) = home();
    let m = s.host(h).unwrap().members.clone();
    for p in [&m[..], &[s.host(h).unwrap().captain]].concat() {
        s.set_gear(p, None);
    }
    let (sword, bow) = (m[m.len() - 1], m[m.len() - 2]);
    s.skills.insert(sword, soldier(0.8, 0.1));
    s.skills.insert(bow, soldier(0.2, 0.6));
    for (k, n) in [(Make::Swords, 2), (Make::Bows, 1)] {
        let has = s.town(v).has(k) as i32;
        s.craft.towns[v].add(k, n - has);
    }
    let captain = s.host(h).unwrap().captain;
    (0..6).for_each(|_| s.arm(h, v));
    assert!(s.gear(captain) == Some(Make::Swords) && s.gear(sword) == Some(Make::Swords) && s.gear(bow) == Some(Make::Bows));
    assert!(m.iter().filter(|&&p| s.gear(p).is_some()).count() == 2);
    // With the wrong one in hand they change it, once.
    for &p in &m {
        s.set_gear(p, Some(Make::Swords));
    }
    s.craft.towns[v].add(Make::Bows, 3);
    (0..6).for_each(|_| s.arm(h, v));
    assert!(s.gear(bow) == Some(Make::Bows) && s.gear(sword) == Some(Make::Swords));
    assert!(s.town(v).has(Make::Bows) == 2 && s.town(v).has(Make::Swords) == 1);
}
