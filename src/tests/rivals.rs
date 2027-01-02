//! How the other lords make up their minds.
use super::*;

#[test]
fn a_land_is_not_divided_in_a_hurry() {
    // Lands differ, so it is the sum of a few that counts.
    let l: Vec<(usize, usize)> = [11, 7, 3, 2].into_par_iter().map(|seed| {
        let mut s = Sim::new(seed, Rivals::Contested);
        let free = s.holdings(0);
        run(&mut s, 8 * 240);
        println!("land {seed}: free {free}, a year later {}", s.holdings(0));
        (free, s.holdings(0))
    }).collect();
    let (free, left) = l.iter().fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
    assert!(left < free && left * 3 >= free, "{left} of {free}");
}

#[test]
fn lords_join_forces_and_spare_the_last_village() {
    // The player looks on in a land that is all divided, and keeps a village whatever happens.
    let mut s = Sim::new(7, Rivals::Contested);
    for v in (0..s.villages.len()).filter(|&v| s.villages[v].realm == 0).collect::<Vec<_>>() {
        // Each to the lord who lives nearest.
        let near = (0..s.villages.len()).filter(|&o| s.villages[o].realm > 1 && s.villages[o].hearts[0] <= 10.0).min_by(|&a, &b| (s.villages[a].c - s.villages[v].c).length().total_cmp(&(s.villages[b].c - s.villages[v].c).length())).unwrap();
        let r = s.villages[near].realm;
        s.villages[v].realm = r;
        s.villages[v].hearts = [12.0; REALMS];
        s.villages[v].hearts[r as usize] = 75.0;
    }
    let (mut together, mut started) = (0, 0);
    for _ in 0..12 * 240 {
        run(&mut s, 1);
        assert!(s.holdings(PLAYER) >= 1);
        for c in s.lords.iter().flat_map(|l| &l.plans) {
            started += 1;
            together = together.max(c.hosts.len());
            assert!(c.hosts.iter().all(|&h| s.host(h).is_none_or(|h| h.realm != PLAYER)));
        }
    }
    println!("up to {together} hosts together, land {:?}", (0..5).map(|r| s.holdings(r)).collect::<Vec<_>>());
    assert!(started > 0 && together >= 2);
    assert!((2..5).all(|r| s.holdings(r) >= 1));
    // Plans are not saved, but soon made again.
    let mut b = decode(&encode(&s).unwrap()).unwrap();
    assert!(b.lords.is_empty());
    run(&mut b, 120);
    assert!(b.lords.iter().any(|l| l.foe > 0));
}

#[test]
fn a_lord_comes_to_the_aid_of_a_village() {
    let mut s = Sim::new(7, Rivals::Contested);
    let v = s.villages.iter().position(|v| v.realm == 2).unwrap();
    let (c, a) = (s.villages[v].c, s.hosts.iter().find(|h| h.realm == PLAYER).unwrap().id);
    let theirs = s.hosts.iter().find(|h| h.realm == 2).unwrap().id;
    // Macbeth's captain is out in the fields when ours walks in.
    s.order(theirs, Order::Go(c + vec2(0.0, 60.0)));
    run(&mut s, 40);
    s.host_mut(a).unwrap().pos = c + vec2(5.0, 0.0);
    s.host_mut(a).unwrap().posture = Posture::Gentle;
    for p in s.host(a).unwrap().members.clone() {
        s.pm(p).pos = c + vec2(6.0, 0.0);
    }
    s.order(a, Order::Village(v as u16, Deed::WinOver));
    let came = (0..60).any(|_| {
        run(&mut s, 1);
        s.lords[2].plans.iter().any(|p| p.aim == lords::Aim::Relieve(v) && p.hosts.contains(&theirs))
    });
    assert!(came);
    assert!((0..60).any(|_| {
        run(&mut s, 1);
        s.host(theirs).is_some_and(|h| (h.pos - c).length() < 30.0)
    }));
}

#[test]
fn neighbourly_lords_make_no_war_plans() {
    let mut s = Sim::new(7, Rivals::Neighbourly);
    run(&mut s, 480);
    assert!(s.lords.is_empty() && !told(&s, "lost patience") && !told(&s, "Travellers"));
}

#[test]
fn a_lord_lays_siege_when_that_is_what_it_takes() {
    // Too few to overawe a walled village, but enough to take it once they are inside.
    // Lands differ, and one lord may think better of it, but most should go through with it.
    let sieges = [7, 11, 23, 42, 5, 13, 2, 3].into_par_iter().filter(|&seed| {
    let mut s = Sim::new(seed, Rivals::Contested);
    let v = s.villages.iter().position(|v| v.realm == PLAYER).unwrap();
    let other = s.villages.iter().position(|v| v.realm == 0).unwrap();
    s.villages[other].realm = PLAYER; // so that this is not the last one
    s.set_guard(v, true);
    s.finish_wall(v);
    let ours = s.hosts.iter().find(|h| h.realm == PLAYER).unwrap().id;
    s.host_mut(ours).unwrap().pos = s.villages[other].c;
    let h = s.hosts.iter().find(|h| h.realm == 2).map(|h| h.id).unwrap();
    s.host_mut(h).unwrap().food = 900.0;
    let their = s.p(s.host(h).unwrap().captain).village as usize;
    let more = ((s.storm(v) * 1.15) as usize).saturating_sub(s.host(h).unwrap().size());
    s.muster(h, their, more);
    // They set out from the next village.
    let from = s.villages[s.villages[v].near[0] as usize].c + vec2(5.0, 0.0);
    s.host_mut(h).unwrap().pos = from;
    for p in s.host(h).unwrap().members.clone() {
        s.pm(p).pos = from;
    }
    s.tick();
    let rally = s.p(s.host(h).unwrap().captain).village as usize;
    s.lords[2].plans = vec![lords::Campaign { aim: lords::Aim::Win(v), hosts: vec![h], rally, stage: lords::Stage::March, time: 0.0, quiet: 0.0 }];
    let far = (from - s.villages[v].c).length();
    let on = until(&mut s, 200, "beating on");
    // Nobody thinks the danger over because the gates are down.
    let broke = until(&mut s, 150, "have given way");
    if broke && s.host(h).is_some() {
        run(&mut s, 12);
        assert!(!told(&s, "The danger is over") || s.villages[v].realm != PLAYER || s.host(h).is_none(), "land {seed}");
    }
    println!("land {seed}: {on}, broken {broke}, {far:.0} m, strength {:.0} against {:.0}, plans {:?}, {}", s.strength(&[h]), s.guard_might(v), s.lords[2].plans.len(), s.host(h).map_or(String::new(), |h| h.describe(&s)));
    on
    }).count();
    assert!(sieges >= 3, "{sieges} of 8");
}

#[test]
fn a_lord_without_villages_gives_up() {
    let mut s = Sim::new(7, Rivals::Neighbourly);
    for _ in 0..100 {
        s.tick();
    }
    let realm = s.hosts.iter().find(|h| h.realm != PLAYER).unwrap().realm;
    for v in s.villages.iter_mut().filter(|v| v.realm == realm) {
        v.realm = PLAYER;
    }
    // One on the march may still finish what it set out to do.
    for h in s.hosts.iter_mut().filter(|h| h.realm == realm) {
        (h.path, h.order) = (vec![], Order::Hold);
    }
    for _ in 0..60 {
        s.tick();
    }
    assert!(s.hosts.iter().all(|h| h.realm != realm));
    assert!(s.hosts.iter().any(|h| h.realm == PLAYER));
    assert!(s.events.iter().any(|e| e.text.contains("has no village left")));
}

#[test]
fn hosts_without_a_task_stay_at_their_posts() {
    // Two sullen villages, and as many hosts: one for each, and no running to and fro.
    [7u32, 11, 23, 42].into_par_iter().for_each(|seed| {
        let mut s = Sim::new(seed, Rivals::Contested);
        let a = s.villages.iter().position(|v| v.realm == 4).unwrap();
        let b = (0..s.villages.len()).filter(|&v| s.villages[v].realm == 0 && s.world.connected(s.villages[v].c, s.villages[a].c)).min_by(|&x, &y| (s.villages[x].c - s.villages[a].c).length().total_cmp(&(s.villages[y].c - s.villages[a].c).length())).unwrap();
        s.villages[b].realm = 4;
        // Nobody else about, and no campaigns.
        for h in s.hosts.iter().filter(|h| h.realm != 4 && h.realm != PLAYER).map(|h| h.id).collect::<Vec<_>>() {
            s.disband(h);
        }
        s.raise_captain(a, 4).unwrap();
        for h in s.hosts.iter().filter(|h| h.realm == 4).map(|h| h.id).collect::<Vec<_>>() {
            let more = 22usize.saturating_sub(s.host(h).unwrap().size());
            s.muster(h, a, more);
        }
        s.lords.resize(REALMS, Default::default());
        let mut turns = 0;
        let mut last: Vec<(u32, Order)> = vec![];
        for second in 0..240 {
            s.lords[4].rest = s.ticks + 9_000;
            for v in [a, b] {
                s.villages[v].hearts = [0.0; REALMS];
                s.villages[v].hearts[4] = 20.0;
            }
            for h in s.hosts.iter_mut().filter(|h| h.realm == 4) {
                h.food = 200.0;
            }
            run(&mut s, 1);
            let now: Vec<_> = s.hosts.iter().filter(|h| h.realm == 4 && h.regular()).map(|h| (h.id, h.order)).collect();
            if second > 120 {
                turns += now.iter().filter(|n| matches!(n.1, Order::Village(..)) && !last.contains(n)).count();
            }
            last = now;
        }
        let there = |v: usize| s.hosts.iter().filter(|h| h.realm == 4 && h.path.is_empty() && (h.pos - s.villages[v].c).length() < 24.0).count();
        println!("land {seed}: {turns} turns, {} hosts, {} and {} at their posts", last.len(), there(a), there(b));
        assert!(turns <= 1, "land {seed}: {turns}");
    });
}

#[test]
fn a_lord_cannot_replace_a_beaten_captain_at_once() {
    let mut s = Sim::new(7, Rivals::Contested);
    let v = s.villages.iter().position(|v| v.realm == 2).unwrap();
    // With one village there is room for so many captains, and all of them have just been beaten.
    let all: Vec<u32> = s.hosts.iter().filter(|h| h.realm == 2).map(|h| h.id).collect();
    for h in all {
        s.disband(h);
    }
    let room = s.captain_limit(2).min(5);
    let day = s.day;
    let tired: Vec<Pid> = s.villages[v].folk.iter().copied().filter(|&p| s.p(p).host.is_none()).take(room).collect();
    s.toil.beaten = tired.iter().map(|&p| (p, day)).collect();
    let named = |s: &mut Sim| (0..90).any(|_| {
        run(s, 1);
        s.captains(2) > 0
    });
    assert!(!named(&mut s));
    // Rested, they or others can lead again.
    s.toil.beaten.values_mut().for_each(|d| *d -= 2.0);
    assert!(named(&mut s));
}

/// The player's only village falls to Macbeth.
fn bereft(rivals: Rivals) -> (Sim, usize) {
    let mut s = Sim::new(7, rivals);
    let home = s.villages.iter().position(|v| v.realm == PLAYER).unwrap();
    s.villages[home].realm = 2;
    s.villages[home].hearts = [0.0, 0.0, 80.0, 0.0, 0.0];
    let h = s.host_mut(s.hosts.iter().find(|h| h.realm == PLAYER).unwrap().id).unwrap();
    // Out of everybody's way, with enough to eat.
    (h.food, h.posture) = (900.0, Posture::Gentle);
    (s, home)
}

#[test]
fn a_war_can_be_lost_and_nothing_else_can() {
    // With a host in the field there are two days left.
    let (mut s, home) = bereft(Rivals::War);
    run(&mut s, 2);
    assert!(!s.lost(PLAYER) && s.reprieve(PLAYER).is_some_and(|d| d > 1.9) && told(&s, "You have no hamlet left"));
    let mut kept = decode(&encode(&s).unwrap()).unwrap();
    assert_eq!(kept.reprieve(PLAYER), s.reprieve(PLAYER));
    // Winning one in time is enough.
    kept.villages[home].realm = PLAYER;
    run(&mut kept, 2);
    assert!(!kept.lost(PLAYER) && kept.reprieve(PLAYER).is_none() && told(&kept, "You have a home again"));
    // Otherwise it is over, for good.
    run(&mut s, 485);
    assert!(s.lost(PLAYER) && s.captains(PLAYER) == 0 && told(&s, "All is lost"));
    run(&mut s, 60);
    assert!(s.captains(PLAYER) == 0 && decode(&encode(&s).unwrap()).unwrap().lost(PLAYER));
    // Without a host it is over at once.
    let (mut s, _) = bereft(Rivals::War);
    let h = s.hosts.iter().find(|h| h.realm == PLAYER).unwrap().id;
    s.disband(h);
    run(&mut s, 2);
    assert!(s.lost(PLAYER));
    // Among rivals friends always gather again.
    let (mut s, _) = bereft(Rivals::Contested);
    let h = s.hosts.iter().find(|h| h.realm == PLAYER).unwrap().id;
    s.disband(h);
    run(&mut s, 30);
    assert!(!s.lost(PLAYER) && s.reprieve(PLAYER).is_none() && s.captains(PLAYER) > 0);
}

/// Whoever sits still in a war is overrun.
#[test]
fn the_other_lords_come_for_the_last_hamlet() {
    // Each land after the first only if they did not manage it before. Now and then one holds out for three years.
    let lost = [7, 23, 11, 42].into_iter().any(|seed| {
        let mut s = Sim::new(seed, Rivals::War);
        while s.day < 3.0 * YEAR && !s.lost(PLAYER) {
            s.tick();
        }
        println!("land {seed}: lost {} after {:.1} years", s.lost(PLAYER), s.day / YEAR);
        s.lost(PLAYER) && s.day > YEAR
    });
    assert!(lost);
}

/// Macbeth gets this many villages, the player two, and nobody has the rest.
fn sway(rivals: Rivals, theirs: usize) -> Sim {
    let mut s = Sim::new(7, rivals);
    let home = s.villages.iter().position(|v| v.realm == PLAYER).unwrap();
    let mut left = theirs;
    let second = (home + 1) % s.villages.len();
    for v in (0..s.villages.len()).filter(|&v| v != home) {
        let realm = if v == second { PLAYER } else if left > 0 { left -= 1; 2 } else { 0 };
        s.villages[v].realm = realm;
        s.villages[v].hearts = [20.0; REALMS];
        s.villages[v].hearts[realm as usize] = 80.0;
    }
    s
}

#[test]
fn another_lord_can_win_a_war() {
    let n = Sim::new(7, Rivals::War).villages.len();
    let need = (n * 2).div_ceil(3);
    let mut s = sway(Rivals::War, need);
    run(&mut s, 2);
    assert!(s.victor() == Some(2) && s.lost(PLAYER) && s.holdings(PLAYER) == 0 && s.captains(PLAYER) == 0);
    assert!(told(&s, "All is lost. Most of the land looks to Macbeth"));
    // One short of it is not enough, and among rivals it does not count.
    for (rivals, k) in [(Rivals::War, need - 1), (Rivals::Contested, need)] {
        let mut s = sway(rivals, k);
        run(&mut s, 2);
        assert!(!s.lost(PLAYER) && s.holdings(PLAYER) == 2);
    }
}
