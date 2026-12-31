//! What the villages give their soldiers, and what it is worth.
use super::*;

fn known_for(s: &mut Sim, v: usize, g: Good) {
    s.market.stalls[v].craft = g;
}

#[test]
fn soldiers_bring_what_their_village_makes() {
    for seed in [7, 11, 23] {
        let mut s = Sim::new(seed, Rivals::Contested);
        let of = |s: &Sim, k: Shop| (0..s.villages.len()).filter(|&v| s.shops(v).contains(&k)).count();
        println!("land {seed}: of {} villages {:?}", s.villages.len(), Shop::ALL.map(|k| (k.spec().gives, of(&s, k))));
        assert!(of(&s, Shop::Shields) >= 2 && of(&s, Shop::Mail) >= 1);
        let v = s.villages.iter().position(|v| v.realm == PLAYER).unwrap();
        known_for(&mut s, v, Good::Furs);
        s.craft.towns[v].mine = None;
        s.shops.carpenters = vec![v as u16];
        let h = s.hosts.iter().find(|h| h.realm == PLAYER).unwrap().id;
        let had = s.host(h).unwrap().members.clone();
        assert!(s.muster(h, v, 3) > 0);
        for m in s.host(h).unwrap().members.clone().into_iter().filter(|m| !had.contains(m)) {
            assert!(s.armour(m) == Some(Shop::Leather) && s.shielded_by_hand(m));
            // An archer has no hand free, and who is seasoned wears mail.
            s.set_gear(m, Some(Make::Bows));
            assert!(!s.shielded_by_hand(m) && s.brings(m, Shop::Shields));
            s.skills.insert(m, vec![0.0, 0.0, 0.0, 0.0, 0.7]);
            assert!(s.armour(m) == Some(Shop::Mail));
        }
        // They keep it on the way to a new island.
        let cap = s.host(h).unwrap().captain;
        let day = s.day;
        s.pm(cap).born = day - 30.0 * YEAR;
        s.shops.kit.insert(cap, vec![Shop::Padding, Shop::Salve]);
        let n = s.set_sail(s.course(0), Rivals::None, Some(cap));
        let c = n.hosts.iter().find(|h| h.realm == PLAYER).unwrap().captain;
        assert!(n.p(c).name == s.p(cap).name && n.armour(c) == Some(Shop::Padding) && n.brings(c, Shop::Salve));
    }
}

#[test]
fn armour_and_shields_keep_people_from_harm() {
    let mut s = Sim::new(7, Rivals::None);
    let m = s.hosts[0].members[0];
    s.set_gear(m, None);
    let mut harm = |kit: &[Shop]| {
        s.shops.kit.insert(m, kit.to_vec());
        let shots = (0..3000).map(|_| s.fended(m, 10.0)).sum::<f32>() / 3000.0;
        (s.blunted(m, 10.0), shots)
    };
    let near = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).abs() < 0.01 && (a.1 - b.1).abs() < 0.4;
    assert!(near(harm(&[]), (10.0, 10.0)));
    assert!(near(harm(&[Shop::Leather]), (9.0, 9.0)));
    assert!(near(harm(&[Shop::Mail]), (8.0, 8.0)));
    assert!(near(harm(&[Shop::Padding]), (9.5, 8.0)));
    assert!(near(harm(&[Shop::Shields]), (10.0, 6.67)));
}

#[test]
fn salve_heals_the_wounded_on_the_way() {
    let after = |with: usize| {
        let mut s = Sim::new(7, Rivals::None);
        let h = s.hosts.iter().find(|h| h.realm == PLAYER).unwrap().clone();
        for (k, &m) in h.members.iter().enumerate() {
            s.shops.kit.insert(m, if k < with { vec![Shop::Salve] } else { vec![] });
            s.pm(m).health = 50.0;
        }
        s.shops.kit.insert(h.captain, vec![]);
        s.host_mut(h.id).unwrap().food = 200.0;
        run(&mut s, 120);
        s.p(h.members[4]).health
    };
    let (none, one, three, four) = (after(0), after(1), after(3), after(4));
    println!("health after half a day: {none:.1} without, {one:.1} with one, {three:.1} with three, {four:.1} with four");
    assert!(none == 50.0 && (one - 54.0).abs() < 0.5 && (three - 60.0).abs() < 0.5 && (four - three).abs() < 0.01);
}

/// The same host before the same gate, with stones or with fire pots flying from the walls.
#[test]
fn fire_pots_cost_the_besiegers_more() {
    let lost = |g: Good| {
        let (mut s, v, h) = walls::walled(Posture::Fierce, 40);
        known_for(&mut s, v, g);
        s.craft.towns[v].stock.clear();
        let all = s.host(h).unwrap().members.clone();
        assert!(until(&mut s, 900, "beating on"));
        let mut most = 0;
        for _ in 0..60 * 20 {
            s.tick();
            most = most.max(s.craft.shots.iter().filter(|q| q.kind == Missile::Pot).count());
        }
        let hurt = all.iter().map(|&m| if s.p(m).dead.is_some() { 100.0 } else { 100.0 - s.p(m).health }).sum::<f32>();
        println!("{}: {hurt:.0} health lost in a minute, {} of {} left", g.spec().name, s.host(h).map_or(0, |h| h.size()), all.len() + 1);
        assert!((most > 0) == (g == Good::Pots));
        hurt
    };
    let (stones, pots) = (lost(Good::Ale), lost(Good::Pots));
    assert!(pots > stones * 1.15 && pots < stones * 2.5, "{stones} and {pots}");
}
