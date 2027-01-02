//! Hosts on the march, face to face, and in the villages they come to.
use super::*;

#[test]
fn a_weaker_visitor_backs_down_from_a_gentle_host() {
    let (mut s, a, b) = meeting(Rivals::Neighbourly, Posture::Gentle, 20, 9);
    run(&mut s, 12);
    assert_eq!(s.host(a).unwrap().facing().map(|f| f.0), Some(b));
    assert!(s.host(a).unwrap().describe(&s).starts_with("Facing"));
    run(&mut s, 15);
    assert!(told(&s, "drawn up") && told(&s, "backed down") && !told(&s, "lost patience"));
    assert!(!s.host(b).unwrap().path.is_empty());
    // Loading a save in the middle of one simply starts it over.
    assert!(decode(&encode(&s).unwrap()).unwrap().hosts.len() == s.hosts.len());
}

/// A host is sent from one side of a village to the other. Did it go through the middle, and did it arrive?
/// The rival host inside is either known of when they set out, or settles in behind their backs.
fn passing(ours: usize, theirs: usize, seconds: usize, stop: bool, known: bool) -> (Sim, bool, bool) {
    let (mut s, a, b) = meeting(Rivals::Neighbourly, Posture::Gentle, ours, theirs);
    let v = s.villages.iter().position(|v| v.realm == PLAYER).unwrap();
    s.villages[v].realm = 3; // it belongs to those who rest in it, and is fond of them
    s.villages[v].hearts.swap(PLAYER as usize, 3);
    let other = s.villages[v].near[0] as usize;
    s.villages[other].realm = PLAYER; // somewhere to go home to
    s.host_mut(b).unwrap().realm = 3;
    s.host_mut(b).unwrap().pos = s.villages[v].c + vec2(4.0, 2.0);
    let c = s.villages[v].c;
    s.host_mut(a).unwrap().food = 500.0;
    // The two sides of the village furthest apart that have a road through it.
    let w = &s.world;
    let ring: Vec<_> = (0..24).map(|k| c + glam::Vec2::from_angle(k as f32 * 0.2618) * 45.0).filter(|&p| w.walkable(p) && w.connected(c, p)).collect();
    let mut best = None;
    let mut search = crate::world::Search::default();
    for &p in &ring {
        for &q in ring.iter().filter(|q| (**q - p).length() > 80.0) {
            let Some(l) = s.world.path(&mut search, p, q, false) else { continue };
            let near = l.iter().map(|n| (*n - c).length()).fold(f32::MAX, f32::min);
            // Nobody goes round when that is a very long way, so choose places where it is not.
            search.shun = vec![(c, 28.0)];
            let past = s.world.path(&mut search, p, q, false).is_some_and(|l| l.iter().all(|n| (*n - c).length() > 25.0));
            search.shun.clear();
            if past && best.is_none_or(|b: (f32, _, _)| near < b.0) {
                best = Some((near, p, q));
            }
        }
    }
    let (near, from, to) = best.unwrap();
    assert!(near < 18.0, "no road through: {near}");
    s.host_mut(a).unwrap().pos = from;
    for p in s.host(a).unwrap().members.clone().into_iter().chain([s.host(a).unwrap().captain]) {
        s.pm(p).pos = from;
    }
    if stop {
        s.order(a, Order::Village(v as u16, Deed::Visit));
        assert!((0..200).any(|_| {
            run(&mut s, 1);
            s.host(a).unwrap().path.is_empty()
        }));
        run(&mut s, 3);
    }
    let rest = s.host(b).unwrap().pos;
    if !known {
        s.host_mut(b).unwrap().pos = rest + vec2(200.0, 0.0);
    }
    s.order(a, Order::Go(to));
    s.host_mut(b).unwrap().pos = rest;
    let across = (to - c).normalize();
    let mut through = false;
    for _ in 0..seconds {
        run(&mut s, 1);
        let Some(h) = s.host(a) else { break };
        through |= (h.pos - c).length() < 18.0 && (h.pos - c).dot(across) > 8.0;
        if (h.pos - to).length() < 3.0 || h.state == State::Yielding {
            break;
        }
    }
    let there = s.host(a).is_some_and(|h| (h.pos - to).length() < 3.0);
    (s, through, there)
}

#[test]
fn nobody_marches_past_a_rival_host_in_a_village() {
    // The village is taken while they are on their way: they are stopped, and an even host turns back.
    let (s, through, there) = passing(11, 11, 200, false, false);
    assert!(!through && !there && told(&s, "bars the way through") && told(&s, "backed down"));
    // They know of it: they go round.
    let (_, through, there) = passing(11, 11, 1200, false, true);
    assert!(!through && there);
    // Stopping there first does not help.
    let (s, through, there) = passing(11, 11, 35, true, true);
    assert!(!through && !there && told(&s, "drawn up"));
}

#[test]
fn the_march_goes_on_when_the_way_is_clear() {
    // Outnumbered, the others give way, and the road is open.
    let (s, _, there) = passing(24, 9, 400, false, false);
    assert!(there && told(&s, "bars the way through") && told(&s, "backed down"));
}

#[test]
fn even_visitors_leave_a_gentle_host_and_fight_a_firm_one() {
    let (mut s, _, b) = meeting(Rivals::Neighbourly, Posture::Gentle, 11, 11);
    run(&mut s, 30);
    assert!(s.host(b).unwrap().path.is_empty());
    run(&mut s, 15);
    assert!(told(&s, "backed down") && !told(&s, "lost patience"));
    let (mut s, a, b) = meeting(Rivals::Neighbourly, Posture::Firm, 11, 11);
    // Who these people are differs from one kind of computer to another, so make them equals.
    for h in [a, b] {
        let h = s.host(h).unwrap();
        for p in h.members.clone().into_iter().chain([h.captain]) {
            s.skills.remove(&p);
            s.set_gear(p, None);
            s.shops.kit.remove(&p);
            let p = s.pm(p);
            (p.skill, p.health, p.born) = (1.0, 100.0, -30.0 * YEAR);
            p.traits = [Trait::Kind; 2];
        }
    }
    assert!(until(&mut s, 90, "lost patience"));
}

#[test]
fn a_fierce_captain_attacks_and_a_much_weaker_host_flees_a_firm_one() {
    let (mut s, a, _) = meeting(Rivals::Neighbourly, Posture::Fierce, 12, 11);
    run(&mut s, 6);
    assert!(told(&s, "lost patience") && s.host(a).unwrap().fighting());
    let (mut s, _, _) = meeting(Rivals::Neighbourly, Posture::Firm, 20, 9);
    run(&mut s, 7);
    assert!(told(&s, "backed down") && !told(&s, "lost patience"));
}

#[test]
fn rivals_attack_only_in_contested_lands_and_only_when_stronger() {
    for (land, ours, theirs, fight) in [(Rivals::Contested, 8, 16, true), (Rivals::Contested, 12, 14, false), (Rivals::Neighbourly, 8, 16, false)] {
        let (mut s, _, _) = meeting(land, Posture::Gentle, ours, theirs);
        run(&mut s, 60);
        assert_eq!(told(&s, "lost patience"), fight, "{land:?} {ours} {theirs}");
    }
}

#[test]
fn a_sullen_village_rises_unless_a_captain_stays() {
    let start = |hearts: f32| {
        let mut s = Sim::new(7, Rivals::None);
        let home = s.villages.iter().position(|v| v.realm == PLAYER).unwrap();
        let v = s.villages[home].near[0] as usize;
        s.villages[v].realm = PLAYER;
        s.villages[v].hearts = [30.0, hearts, 0.0, 0.0, 0.0];
        (s, home, v)
    };
    // Left alone with a grudge. The chance is there every day, so ask many times over.
    let rose = |hearts: f32, stay: bool| {
        let (mut s, _, v) = start(hearts);
        if stay {
            let c = s.villages[v].c;
            s.hosts[0].pos = c;
            s.hosts[0].path.clear();
        }
        (0..60).any(|_| {
            s.villages[v].hearts[1] = hearts;
            s.loyalty_day(v);
            s.villages[v].realm == 0
        })
    };
    assert!(rose(18.0, false) && !rose(18.0, true) && !rose(45.0, false));
    // A captain who stays brings them round, and the last village never leaves.
    let (mut s, home, v) = start(18.0);
    s.hosts[0].pos = s.villages[v].c;
    s.hosts[0].path.clear();
    let days = (1..60).find(|_| {
        s.loyalty_day(v);
        s.loyal(v)
    });
    assert!(days.is_some_and(|d| d > 4));
    s.villages[v].realm = 0;
    s.villages[home].hearts[1] = 5.0;
    s.hosts[0].pos = s.villages[v].c;
    (0..60).for_each(|_| s.loyalty_day(home));
    assert!(s.villages[home].realm == PLAYER);
    // No followers and no new captains from people who are not loyal yet.
    let h = s.hosts[0].id;
    s.villages[home].hearts[1] = 40.0;
    let (c, had) = (s.villages[home].c, s.hosts[0].size());
    s.hosts[0].pos = c;
    s.order(h, Order::Village(home as u16, Deed::Muster));
    assert!((0..30).any(|_| { run(&mut s, 1); s.host(h).unwrap().note.contains("would follow you yet") }), "{:?}", s.host(h).unwrap().describe(&s));
    assert!(s.host(h).unwrap().size() <= had);
}

#[test]
fn a_captain_can_win_a_village_gently() {
    let mut s = Sim::new(7, Rivals::None);
    let home = s.villages.iter().position(|v| v.realm == PLAYER).unwrap();
    let to = s.villages[home].near[0];
    let h = s.hosts[0].id;
    s.order(h, Order::Village(to, Deed::WinOver));
    let mut t = 0;
    while s.villages[to as usize].realm != PLAYER && t < 20 * 240 * 4 {
        s.tick();
        t += 1;
    }
    assert_eq!(s.villages[to as usize].realm, PLAYER, "not won after four days");
    // It takes days, not minutes, and they still need time before anybody follows the captain.
    assert!(t > 20 * 240 * 3 / 2 && !s.loyal(to as usize));
    println!("won after {:.0} seconds", t as f32 * DT);
}

#[test]
fn a_fierce_attack_resolves() {
    let mut s = Sim::new(7, Rivals::None);
    let home = s.villages.iter().position(|v| v.realm == PLAYER).unwrap();
    let to = s.villages[home].near[0];
    let h = s.hosts[0].id;
    s.muster(h, home, 25);
    s.host_mut(h).unwrap().posture = Posture::Fierce;
    s.order(h, Order::Village(to, Deed::WinOver));
    for _ in 0..20 * 60 * 6 {
        s.tick();
    }
    assert!(s.hosts.iter().all(|h| !h.fighting() && h.regular()), "still fighting");
    assert!(s.events.iter().any(|e| e.what == What::Clash));
    for e in s.events.iter().filter(|e| matches!(e.what, What::Clash | What::Rule | What::Death)) {
        println!("{}", e.text);
    }
}

#[test]
fn large_hosts_march_as_fast_as_small_ones_but_wait_for_stragglers() {
    // How long the same road takes, with so many people, some of whom may start far behind.
    let march = |n: usize, behind: bool| {
        let mut s = Sim::new(11, Rivals::None);
        let id = s.hosts[0].id;
        let cap = s.host(id).unwrap().captain;
        let home = s.p(cap).village as usize;
        let c = s.villages[home].c;
        while s.host(id).unwrap().size() > n {
            let m = *s.host(id).unwrap().members.last().unwrap();
            s.leave_host(m);
        }
        for v in 0..s.villages.len() {
            let more = n - s.host(id).unwrap().size();
            s.muster(id, v, more);
        }
        assert_eq!(s.host(id).unwrap().size(), n);
        let to = s.villages.iter().map(|v| v.c).filter(|v| (150.0..420.0).contains(&(*v - c).length())).max_by(|a, b| (*a - c).length().total_cmp(&(*b - c).length())).unwrap();
        let way = s.world.path(&mut s.search, c, to, false).unwrap();
        let back = *way.iter().rev().find(|p| (**p - c).length() > 70.0).unwrap_or(&way[0]);
        let from = if behind { back } else { c };
        for p in s.host(id).unwrap().members.clone().into_iter().chain([cap]) {
            let at = if p == cap { c } else { from };
            let q = s.pm(p);
            (q.pos, q.prev, q.inside) = (at, at, false);
            q.path.clear();
        }
        let h = s.host_mut(id).unwrap();
        (h.pos, h.food) = (c, 9000.0);
        if !behind {
            run(&mut s, 20);
        }
        s.order(id, Order::Go(if behind { way[way.len() / 2] } else { to }));
        let from = s.host(id).unwrap().pos;
        if behind {
            // How far the captain gets in the first seconds.
            run(&mut s, 5);
            return (s.host(id).unwrap().pos - from).length();
        }
        (0..900).find(|_| {
            run(&mut s, 1);
            s.host(id).unwrap().path.is_empty()
        }).unwrap() as f32
    };
    let l: Vec<f32> = [(10, false), (60, false), (100, false), (10, true), (60, true)].into_par_iter().map(|(n, b)| march(n, b)).collect();
    println!("{l:?}");
    assert!((l[1] / l[0] - 1.0).abs() < 0.05 && (l[2] / l[0] - 1.0).abs() < 0.05);
    assert!(l[3] < 7.0 && l[4] < 7.0);
}

/// One of ours pursues a rival who is on the way to a far village, well ahead on the same road.
fn chase(haste: bool, food: f32) -> (Sim, u32, u32) {
    let mut s = Sim::new(11, Rivals::Neighbourly);
    let (a, b) = (s.hosts.iter().find(|h| h.realm == PLAYER).unwrap().id, s.hosts.iter().find(|h| h.realm != PLAYER).unwrap().id);
    let c = s.villages.iter().find(|v| v.realm == PLAYER).unwrap().c;
    let to = s.villages.iter().map(|v| v.c).filter(|v| (250.0..500.0).contains(&(*v - c).length())).max_by(|a, b| (*a - c).length().total_cmp(&(*b - c).length())).unwrap();
    let way = s.world.path(&mut s.search, c, to, false).unwrap();
    let ahead = *way.iter().rev().find(|p| (**p - c).length() > 90.0).unwrap();
    for (h, at) in [(a, c), (b, ahead)] {
        for p in s.host(h).unwrap().members.clone().into_iter().chain([s.host(h).unwrap().captain]) {
            let q = s.pm(p);
            (q.pos, q.prev, q.inside) = (at, at, false);
            q.path.clear();
        }
        let h = s.host_mut(h).unwrap();
        (h.pos, h.food, h.posture, h.think) = (at, food, Posture::Firm, 9999.0);
        h.trail.clear();
        h.path.clear();
    }
    assert_eq!(s.obey(PLAYER, Command::Force(a, haste)), Answer::Done);
    assert_eq!(s.obey(PLAYER, Command::Force(b, true)), Answer::No, "not ours to command");
    s.order(b, Order::Go(to));
    s.order(a, Order::Attack(b));
    (s, a, b)
}

#[test]
fn a_forced_march_catches_up_and_makes_hungry() {
    let l: Vec<(f32, f32)> = [false, true].into_iter().map(|haste| {
        let (mut s, a, b) = chase(haste, 500.0);
        run(&mut s, 5);
        let gap = |s: &Sim| (s.host(a).unwrap().pos - s.host(b).unwrap().pos).length();
        let (was, food) = (gap(&s), s.host(a).unwrap().food);
        // Whoever is pursued cannot do the same.
        s.toil.forced.insert(b);
        assert!(s.hurries(s.host(a).unwrap()) == haste && !s.hurries(s.host(b).unwrap()));
        assert_eq!(s.host(a).unwrap().describe(&s).contains("forced march"), haste);
        run(&mut s, 45);
        (was - gap(&s), food - s.host(a).unwrap().food)
    }).collect();
    println!("closer by {:.0} m and {:.0} m, ate {:.1} and {:.1}", l[0].0, l[1].0, l[0].1, l[1].1);
    assert!(l[1].0 > l[0].0 + 25.0);
    // Meals are counted by the second.
    assert!((2.6..3.5).contains(&(l[1].1 / l[0].1)));
    // Not on the last of the food, and it is still set after loading.
    let (mut s, a, _) = chase(true, 9.0);
    run(&mut s, 5);
    assert!(!s.hurries(s.host(a).unwrap()) && s.host(a).unwrap().describe(&s).contains("Too little food"));
    assert!(decode(&encode(&s).unwrap()).unwrap().toil.forced.contains(&a));
    s.disband(a);
    assert!(!s.toil.forced.contains(&a));
}

#[test]
fn a_beaten_captain_rests_before_leading_again() {
    let mut seen = 0;
    for seed in [3, 7, 11, 23] {
        let (mut s, a, b) = meeting_in(seed, Rivals::Neighbourly, Posture::Fierce, 20, 7);
        let (cap, v) = (s.host(b).unwrap().captain, s.p(s.host(b).unwrap().captain).village as usize);
        s.order(a, Order::Attack(b));
        if !(0..200).any(|_| { run(&mut s, 1); s.host(b).is_none() }) || s.p(cap).dead.is_some() {
            continue;
        }
        seen += 1;
        assert!(s.resting(cap).is_some_and(|d| d > 1.9));
        let mut s = decode(&encode(&s).unwrap()).unwrap();
        // The best there is, and in good health, but not yet.
        s.skills.insert(cap, vec![1.0; 4]);
        let named = |s: &mut Sim| {
            let p = s.pm(cap);
            (p.health, p.skill, p.host) = (100.0, 1.0, None);
            s.raise_captain(v, 2).map(|h| s.host(h).unwrap().captain)
        };
        assert!(named(&mut s).is_some_and(|c| c != cap));
        s.day += 2.1;
        assert!(s.resting(cap).is_none() && (s.p(cap).age(s.day) >= 52.0 || named(&mut s) == Some(cap)));
    }
    assert!(seen > 0, "no captain lived to tell of it");
}

/// Whether a host gets away from a fight is up to the other side.
#[test]
fn the_enemy_decides_whether_there_is_a_retreat() {
    let mut hurt = vec![];
    for posture in [Posture::Gentle, Posture::Firm, Posture::Fierce] {
        let (mut s, a, b) = meeting_in(7, Rivals::Neighbourly, Posture::Fierce, 12, 12);
        s.host_mut(b).unwrap().posture = posture;
        s.order(a, Order::Attack(b));
        assert!((0..60).any(|_| { run(&mut s, 1); s.host(a).unwrap().fighting() }));
        let health = |s: &Sim| s.host(a).map_or(0.0, |h| h.members.iter().map(|&m| s.p(m).health).sum::<f32>());
        // Until the lines have met.
        let fresh = health(&s);
        assert!((0..30).any(|_| { run(&mut s, 1); health(&s) < fresh - 5.0 }));
        let (at, cap) = (s.host(a).unwrap().pos, s.host(a).unwrap().captain);
        let to = s.villages.iter().map(|v| v.c).filter(|c| (*c - at).length() > 60.0).min_by(|p, q| (*p - at).length().total_cmp(&(*q - at).length())).unwrap();
        assert!(!s.order(a, Order::Hold) && s.host(a).unwrap().fighting(), "standing still is no retreat");
        let (before, began) = (health(&s), s.host(a).unwrap().strength0);
        let went = s.order(a, Order::Go(to));
        hurt.push(before - health(&s));
        if posture == Posture::Fierce {
            let h = s.host(a).unwrap();
            assert!(!went && h.fighting() && h.strength0 == began && h.describe(&s).contains("fierce"));
            continue;
        }
        assert!(went && told(&s, "has retreated from"));
        run(&mut s, 30);
        let (h, e) = (s.host(a).unwrap(), s.host(b).unwrap());
        assert!(!h.fighting() && !e.fighting() && (h.pos - at).length() > 15.0, "{posture:?}: {:?} {:.0}", h.state, (h.pos - at).length());
        assert!(s.resting(cap).is_none() && h.captain == cap);
    }
    println!("health lost on leaving: {hurt:?}");
    assert!(hurt[0] == 0.0 && hurt[1] > 0.0 && hurt[2] == 0.0);
}

#[test]
fn a_captain_rides_without_stopping_at_every_step() {
    let (mut s, a, _) = meeting(Rivals::Neighbourly, Posture::Firm, 12, 12);
    let here = s.village_at(s.host(a).unwrap().pos);
    let others: Vec<Vec2> = s.villages.iter().enumerate().filter(|(v, o)| Some(*v) != here && o.realm != 2).map(|(_, o)| o.c).collect();
    assert!(others.into_iter().any(|c| s.order(a, Order::Go(c)) && !s.host(a).unwrap().path.is_empty()), "somewhere to go");
    run(&mut s, 3);
    let cap = s.host(a).unwrap().captain;
    let (mut on, mut still) = (0, 0);
    for _ in 0..400 {
        s.tick();
        if s.host(a).is_none_or(|h| h.path.is_empty() || h.fighting() || h.besieging()) {
            break;
        }
        on += 1;
        still += ((s.p(cap).pos - s.p(cap).prev).length() < 0.01) as usize;
    }
    println!("{on} ticks on the road, {still} of them standing");
    assert!(on > 50 && still * 20 < on);
}

/// The player's host beside the fire of a free village, and a rival host that keeps to itself.
fn camped(posture: Posture, ours: usize, theirs: usize) -> (Sim, u32, u32, usize) {
    let (mut s, a, b) = meeting(Rivals::Neighbourly, posture, ours, theirs);
    let v = s.villages.iter().position(|v| v.realm == 0).unwrap();
    let c = s.villages[v].c;
    place(&mut s, a, c + vec2(4.0, 0.0));
    (s, a, b, v)
}
fn place(s: &mut Sim, h: u32, at: Vec2) {
    let h = s.host_mut(h).unwrap();
    (h.pos, h.path, h.order, h.think) = (at, vec![], Order::Hold, 9000.0);
    h.trail.clear();
    h.trail.push_front(at);
    for m in h.members.clone().into_iter().chain([h.captain]) {
        s.pm(m).pos = at;
    }
}

#[test]
fn a_camped_host_wins_the_village_over_unasked() {
    for posture in [Posture::Gentle, Posture::Firm, Posture::Fierce] {
        let (mut s, a, _, v) = camped(posture, 12, 2);
        let was = s.villages[v].hearts[PLAYER as usize];
        run(&mut s, 30);
        let h = s.host(a).unwrap();
        println!("{posture:?}: {was:.2} to {:.2}, {}", s.villages[v].hearts[PLAYER as usize], h.describe(&s));
        assert!(s.villages[v].hearts[PLAYER as usize] > was + 0.3 && s.courts(h) == Some(v));
        assert!(h.describe(&s).starts_with("Winning over"));
        assert!(s.hosts.iter().all(|h| h.militia.is_none()), "nobody has to take up arms");
    }
    // It ends with the village on their side. The lords of the computer still have to mean it.
    let (mut s, a, b, v) = camped(Posture::Gentle, 12, 2);
    s.villages[v].hearts[PLAYER as usize] = 80.0;
    run(&mut s, 3);
    assert!(s.villages[v].realm == PLAYER && s.courts(s.host(a).unwrap()).is_none());
    let other = s.villages.iter().position(|o| o.realm == 0).unwrap();
    let c = s.villages[other].c;
    place(&mut s, b, c);
    assert!(s.courts(s.host(b).unwrap()).is_none());
}

#[test]
fn a_host_goes_back_to_the_village_after_a_fight() {
    // Attacked in the village; told to drive somebody off outside it; and turned fierce for the fight.
    for (away, posture) in [(3.0, Posture::Gentle), (40.0, Posture::Gentle), (40.0, Posture::Fierce)] {
        let (mut s, a, b, v) = camped(Posture::Gentle, 30, 3);
        s.order(a, Order::Village(v as u16, Deed::WinOver));
        run(&mut s, 5);
        let c = s.villages[v].c;
        let at = (0..32).map(|k| c + Vec2::from_angle(k as f32 * 0.2) * away).find(|&p| s.world.walkable(p)).unwrap();
        place(&mut s, b, at);
        if away < 10.0 {
            s.order(b, Order::Attack(a));
        } else {
            s.obey(PLAYER, Command::Bearing(a, posture));
            assert_eq!(s.obey(PLAYER, Command::March(a, Order::Attack(b))), Answer::Done);
        }
        let mut fought = false;
        for _ in 0..240 * 20 {
            s.tick();
            fought |= s.host(a).unwrap().fighting();
            if s.host(b).is_none() && s.courts(s.host(a).unwrap()) == Some(v) {
                break;
            }
        }
        assert!(fought && s.host(b).is_none(), "three against thirty do not last");
        let was = s.villages[v].hearts[PLAYER as usize];
        run(&mut s, 10);
        let h = s.host(a).unwrap();
        println!("{away} m away, {posture:?}: {}", h.describe(&s));
        assert!(s.courts(h) == Some(v) && s.villages[v].hearts[PLAYER as usize] > was);
        assert!(s.hosts.iter().all(|h| h.militia.is_none()), "the village has nothing to fear");
    }
    // Sent somewhere else, they do not come back.
    let (mut s, a, _, v) = camped(Posture::Gentle, 12, 2);
    let home = s.villages.iter().position(|o| o.realm == PLAYER).unwrap();
    s.host_mut(a).unwrap().resume = Some((v as u16, false));
    s.obey(PLAYER, Command::March(a, Order::Village(home as u16, Deed::Visit)));
    assert!(s.host(a).unwrap().resume.is_none());
}
