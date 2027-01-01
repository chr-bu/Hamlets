//! What a village eats, and where its food and its iron come from.
use super::*;

fn home(s: &Sim) -> (usize, u32) {
    (s.villages.iter().position(|v| v.realm == PLAYER).unwrap(), s.hosts.iter().find(|h| h.realm == PLAYER).unwrap().id)
}

#[test]
fn soldiers_do_not_eat_at_home_as_well() {
    let mut s = Sim::new(7, Rivals::None);
    let (v, h) = home(&s);
    let all = s.villages[v].folk.len();
    let out = |s: &Sim| s.villages[v].folk.iter().filter(|&&p| s.p(p).host.is_some()).count();
    assert!(out(&s) > 5 && s.mouths(v) == all - out(&s));
    // Who takes up arms to defend the village still eats there.
    s.host_mut(h).unwrap().militia = Some(v as u16);
    assert_eq!(s.mouths(v), all);
}

#[test]
fn a_hungry_village_clears_more_fields() {
    let mut s = Sim::new(7, Rivals::None);
    let (v, _) = home(&s);
    // All but two of its fields go back to grass, but everybody is still a farmer.
    for f in s.villages[v].fields.split_off(2) {
        let (p, d, h) = (s.fields[f as usize].p, s.fields[f as usize].dir, s.fields[f as usize].half);
        s.world.stamp(p, d, h + 0.5, 0);
    }
    s.villages[v].food = 1e4;
    s.look_for_land(v);
    assert_eq!(s.villages[v].fields.len(), 2, "nobody clears land on a full stomach");
    for p in s.villages[v].folk.clone().into_iter().filter(|&p| s.p(p).job != Job::Child && s.p(p).host.is_none()).collect::<Vec<_>>() {
        s.set_job(p, Job::Farmer);
    }
    for _ in 0..30 {
        s.villages[v].food = 0.0;
        s.look_for_land(v);
    }
    let n = s.villages[v].fields.len();
    assert!(n >= 6 && n <= 12, "{n} fields");
    for &f in &s.villages[v].fields[2..] {
        let f = &s.fields[f as usize];
        assert!(s.world.occ_at(f.p) == crate::world::OCC_FIELD && !s.world.is_water(f.p) && s.world.connected(s.villages[v].c, f.p));
        // Level enough to work, also on a hillside.
        let h = |k: f32| s.world.h(f.p + f.dir.perp() * f.half.x * 0.7 * k);
        assert!((h(1.0) - h(-1.0)).abs() < 1.2, "a bank of {:.1} across a field", (h(1.0) - h(-1.0)).abs());
    }
    assert!(s.events.iter().any(|e| e.text.contains("has cleared land")));
}

#[test]
fn farmers_without_land_take_up_herding() {
    let mut s = Sim::new(7, Rivals::None);
    let (v, _) = home(&s);
    let count = |s: &Sim, j: Job| s.villages[v].folk.iter().filter(|&&p| s.p(p).job == j).count();
    s.villages[v].fields.clear();
    // No land anywhere.
    for o in s.world.occ.iter_mut().filter(|o| **o == 0) {
        *o = crate::world::OCC_GREEN;
    }
    let (farmers, shepherds) = (count(&s, Job::Farmer), count(&s, Job::Shepherd));
    for _ in 0..3 {
        s.villages[v].food = 0.0;
        s.look_for_land(v);
    }
    assert!(s.villages[v].fields.is_empty() && count(&s, Job::Shepherd) > shepherds && count(&s, Job::Farmer) < farmers);
}

#[test]
fn iron_goes_to_the_smith_who_waits_for_it() {
    let mut s = Sim::new(7, Rivals::None);
    let (v, _) = home(&s);
    let o = s.villages[v].near[0] as usize;
    (0..s.villages.len()).for_each(|k| s.craft.towns[k].iron = 0.0);
    s.craft.towns[o].iron = 5.0;
    s.villages[v].realm = PLAYER;
    s.craft.towns[v].order = Some(Make::Swords);
    assert!(s.forge_wants(v) == Some("iron"));
    assert!(s.worth(v, Good::Iron) > s.worth(o, Good::Iron) * 2.0);
    let id = s.villages[v].folk.iter().copied().find(|&p| s.p(p).job == Job::Trader).unwrap();
    s.trade(id, v, o);
    s.unload(id);
    assert!(s.town(v).iron >= 2.0 && s.town(o).iron < 3.0, "{:.1} here and {:.1} left there", s.town(v).iron, s.town(o).iron);
    // Somebody we know of who has iron is listed, and nobody else.
    s.craft.towns[v].iron = 0.0;
    s.villages[o].realm = PLAYER;
    s.craft.towns[o].iron = 5.0;
    assert_eq!(s.iron_about(PLAYER, v), vec![(o, 5.0)]);
}

#[test]
fn nobody_walks_round_a_mountain_to_the_sheep() {
    // Land 612 is so steep that two villages had their pasture a kilometre and a half away on foot.
    for seed in [7, 612] {
        let mut s = Sim::new(seed, Rivals::None);
        for v in 0..s.villages.len() {
            let (c, p) = (s.villages[v].c, s.villages[v].pasture);
            let walk: f32 = s.world.path(&mut s.search, c, p, false).unwrap().windows(2).map(|w| (w[1] - w[0]).length()).sum();
            assert!(walk <= (p - c).length() * 2.0 + 20.0, "{walk:.0} m on foot in {}", s.villages[v].name);
        }
    }
}
