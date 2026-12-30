//! The land itself: islands, trade, dogs and names.
use super::*;

#[test]
fn miners_dig_and_traders_spread_the_iron() {
    let mut s = Sim::new(7, Rivals::None);
    for t in &mut s.craft.towns {
        t.iron = 0.0;
    }
    for _ in 0..6 {
        run(&mut s, 240);
    }
    let of = |mine: bool| s.craft.towns.iter().filter(|t| t.mine.is_some() == mine).map(|t| t.iron).collect::<Vec<_>>();
    println!("iron with a mine {:.0?}, without {:.0?}", of(true), of(false));
    // One of them may just have sold what it had.
    let dug = of(true);
    assert!(dug.iter().filter(|&&i| i > 1.0).count() * 2 > dug.len());
    assert!(of(false).iter().any(|&i| i > 1.0));
}

#[test]
fn every_kind_of_island_can_be_lived_in() {
    use crate::isle::Shape;
    for shape in Shape::ALL {
        // Two lands of every kind: enough villages, and a way between all of them.
        for seed in (100..).filter(|&k| Shape::of(k) == shape).take(2) {
            let s = Sim::new(seed, Rivals::Contested);
            let n = s.villages.len();
            println!("{shape:?} {seed}: {n} villages");
            assert!(n >= 10 && n <= shape.villages().1, "{shape:?} {seed} has {n}");
            assert!(s.villages.iter().all(|v| s.world.connected(s.villages[0].c, v.c) && !v.near.is_empty()), "{shape:?} {seed}");
            assert!((1..5).all(|r| s.holdings(r) == 1));
            // Nothing but sea at the rim.
            assert!((0..1024).step_by(8).all(|k| [vec2(k as f32, 3.0), vec2(k as f32, 1020.0), vec2(3.0, k as f32), vec2(1020.0, k as f32)].into_iter().all(|p| s.world.h(p) < 0.0)));
        }
    }
}

#[test]
fn villages_trade_and_nobody_is_cheated() {
    let mut s = Sim::new(7, Rivals::None);
    let n = s.villages.len();
    // Neighbours are not all known for the same thing.
    let mut kinds: Vec<Good> = s.market.stalls.iter().map(|m| m.craft).collect();
    kinds.sort_by_key(|&g| g as usize);
    kinds.dedup();
    assert!(kinds.len() >= 6 && kinds.iter().all(|g| g.special()));
    // Loading, dealing and unloading only move things about.
    let all = |s: &Sim| Good::ALL.map(|g| (0..n).map(|v| s.store(v, g)).sum::<f32>() + s.market.carts.values().flat_map(|l| &l.goods).filter(|l| l.0 == g).map(|l| l.1).sum::<f32>());
    let silver = |s: &Sim| s.market.stalls.iter().map(|m| m.silver).sum::<f32>();
    let (was, purse) = (all(&s), silver(&s));
    let mut trips = 0;
    for v in 0..n {
        for id in s.villages[v].folk.clone().into_iter().filter(|&p| s.p(p).job == Job::Trader).collect::<Vec<_>>() {
            if let Some(to) = s.set_out(id, v) {
                s.trade(id, v, to);
                s.unload(id);
                trips += 1;
            }
        }
    }
    assert!(trips > n / 2 && s.market.carts.is_empty());
    assert!(all(&s).iter().zip(was).all(|(a, b)| (a - b).abs() < 0.1 + b * 0.001) && (silver(&s) - purse).abs() < 1.0);
    // Scarce is dear.
    let dear = s.worth(0, Good::Iron);
    s.craft.towns[0].iron += 60.0;
    assert!(s.worth(0, Good::Iron) < dear);
    // After a while most villages have things from elsewhere, and nobody goes hungry for it.
    run(&mut s, 6 * 240);
    let abroad = (0..n).filter(|&v| Good::ALL.into_iter().any(|g| g.special() && g != s.market.stalls[v].craft && s.store(v, g) >= 1.0)).count();
    println!("{abroad} of {n} have goods from elsewhere; silver {:.0?}", s.market.stalls.iter().map(|m| m.silver).collect::<Vec<_>>());
    assert!(abroad * 4 >= n * 3);
    assert!(s.villages.iter().all(|v| v.food > 0.0));
    // Even a village without a coin has sound prices.
    s.market.stalls[1].silver = -0.00001;
    assert!((0..n).all(|v| Good::ALL.into_iter().all(|g| s.worth(v, g).is_finite() && s.worth(v, g) > 0.0 && s.store(v, g) >= 0.0)));
    s.market.stalls[1].silver = 0.0;
    run(&mut s, 2 * 240);
    assert!(s.market.stalls.iter().all(|m| m.silver.is_finite() && m.silver >= 0.0));
    let b = decode(&encode(&s).unwrap()).unwrap();
    assert!(b.market.stalls.len() == n && b.market.carts.len() == s.market.carts.len());
}

#[test]
fn villages_with_the_same_lord_rather_trade_with_each_other() {
    // The same land twice: once all free, once divided between two lords. How much stays within a half?
    let within = |lords: bool, seed: u32| {
        let mut s = Sim::new(seed, Rivals::None);
        s.hosts.clear();
        for p in &mut s.people {
            (p.host, p.captain) = (None, false);
        }
        let half = |v: usize| if v % 2 == 0 { 2u8 } else { 3 };
        let (mut own, mut other) = (0.0, 0.0);
        for _ in 0..6 {
            for v in 0..s.villages.len() {
                s.villages[v].realm = if lords { half(v) } else { 0 };
                s.villages[v].hearts = [70.0; REALMS];
            }
            run(&mut s, 240);
            s.hosts.clear();
        }
        for v in 0..s.villages.len() {
            for (o, k) in s.partners(v) {
                if half(v) == half(o) { own += k } else { other += k }
            }
        }
        (own, other)
    };
    let sum = |lords: bool| {
        let l: Vec<(f32, f32)> = [7, 3, 11, 2].into_par_iter().map(|k| within(lords, k)).collect();
        let (a, b) = l.iter().fold((0.0, 0.0), |s, l| (s.0 + l.0, s.1 + l.1));
        a / (a + b)
    };
    let (free, led) = (sum(false), sum(true));
    println!("within the same half: {:.0} % when free, {:.0} % under lords", free * 100.0, led * 100.0);
    assert!(led > free + 0.08 && led < 0.9);
}

#[test]
fn dogs_find_their_way_over_bridges() {
    // The shepherd stands on one bank, a little way from the bridge, and the dog on the other.
    let tries: Vec<(bool, bool)> = [7, 11, 3].into_par_iter().flat_map_iter(|seed| {
        let mut s = Sim::new(seed, Rivals::None);
        let dog = s.wild.animals.iter().find(|a| a.sp == Sp::Dog).unwrap().id;
        let who = s.wild.get(dog).unwrap().owner.unwrap();
        let mut out = vec![];
        for b in s.world.bridges.clone() {
            let side = |k: f32| b.p + b.dir * k * (b.len * 0.5 + 5.0) + b.dir.perp() * 14.0;
            let (from, to) = (side(-1.0), side(1.0));
            let wet = (0..=20).any(|k| s.world.is_water(from.lerp(to, k as f32 / 20.0)));
            if !s.world.walkable(from) || !s.world.walkable(to) || !s.world.connected(from, to) || !wet {
                continue;
            }
            let a = s.wild.animals.iter_mut().find(|a| a.id == dog).unwrap();
            (a.pos, a.prev, a.goal, a.act) = (from, from, from, Act::Follow);
            let (mut there, mut deck) = (false, false);
            for _ in 0..40 * 20 {
                let p = s.pm(who);
                (p.pos, p.prev, p.inside, p.afloat) = (to, to, false, false);
                p.path.clear();
                s.tick();
                let a = s.wild.get(dog).unwrap();
                deck |= (a.pos - b.p).length() < 2.5;
                there |= (a.pos - to).length() < 5.0;
            }
            if !there {
                let a = s.wild.get(dog).unwrap();
                let way = s.world.path(&mut s.search, from, to, false).map(|p| p.windows(2).map(|w| (w[1] - w[0]).length()).sum::<f32>());
                println!("land {seed}: {:?}, still {:.0} m off, moved {:.0} m, path of {way:?} m, bridge {:.0} m long", a.act, (a.pos - to).length(), (a.pos - from).length(), b.len);
            }
            out.push((there, deck));
        }
        out
    }).collect();
    let (n, there, deck) = (tries.len(), tries.iter().filter(|t| t.0).count(), tries.iter().filter(|t| t.1).count());
    println!("{there} of {n} came across, {deck} by the bridge");
    assert!(n >= 5 && there == n && deck * 2 > n);
}

#[test]
fn village_names_can_be_clicked() {
    let mut g = Game::new(Sim::new(7, Rivals::None));
    g.names = vec![(vec2(100.0, 50.0), vec2(220.0, 80.0), Sel::Village(4))];
    assert!(g.pick(vec2(150.0, 60.0)) == Sel::Village(4) && g.name_at(vec2(150.0, 90.0)).is_none());
    // With the right button it asks what the captain should do there.
    g.active = Some(g.sim.hosts[0].id);
    g.right_click(vec2(150.0, 60.0));
    assert!(g.ask.is_some_and(|a| a.0 == 4));
}

/// Families in one village have names of their own, however many there are on the land, or their children could not marry.
#[test]
fn neighbours_are_not_taken_for_kin() {
    for seed in [3, 7, 23] {
        let s = Sim::new(seed, Rivals::Contested);
        let mut all = std::collections::HashSet::new();
        let mut families = 0;
        for v in &s.villages {
            // A couple and everybody in their house share a name; no other house in the village has it.
            let mut of: std::collections::HashMap<&str, u32> = Default::default();
            for &i in &v.folk {
                let p = s.p(i);
                assert!(*of.entry(&p.sur).or_insert(p.home) == p.home, "two families called {} in {}", p.sur, v.name);
                all.insert(p.sur.clone());
            }
            families += of.len();
        }
        println!("land {seed}: {families} families, {} names, {} villages", all.len(), s.villages.len());
    }
}

/// Rivers run downhill, fall where they must, and none of them ends in mid-air.
#[test]
fn rivers_fall_into_one_another() {
    let (mut falls, mut joins) = (0, 0);
    for seed in [3, 7, 11, 23, 42, 612] {
        let mut w = crate::world::World::generate(seed);
        for (i, r) in w.rivers.iter().enumerate() {
            for s in r.windows(2) {
                assert!(s[1].y <= s[0].y + 0.001, "land {seed}: river {i} runs uphill at {:.0}", s[0].p);
            }
            let end = r.last().unwrap();
            let near = w.rivers[..i].iter().flatten().map(|q| ((q.p - end.p).length(), q.y)).min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((_, y)) = near.filter(|n| n.0 < 0.5) {
                joins += 1;
                assert!((end.y - y).abs() < 0.3, "land {seed}: river {i} ends {:.1} m above the other at {:.0}", end.y - y, end.p);
            }
        }
        for f in w.falls() {
            falls += 1;
            let foot = f.lip + f.dir * f.out(f.drop());
            assert!(w.is_water(foot) || w.h(foot) < f.low + 0.6, "land {seed}: a fall of {:.1} m lands on dry ground at {foot:.0}", f.drop());
        }
        // Once is enough.
        let (h, n) = (w.height.clone(), w.rivers.iter().map(|r| r.len()).sum::<usize>());
        assert!(!w.make_falls() && w.height == h && w.rivers.iter().map(|r| r.len()).sum::<usize>() == n);
    }
    println!("{falls} falls, {joins} rivers meet");
    assert!(falls > 10 && joins > 5);
}
