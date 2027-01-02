//! What becomes of the weapons of a beaten host.
use super::*;

fn arm_all(s: &mut Sim, h: u32, bows: usize) {
    for (i, m) in all(s, h).into_iter().enumerate() {
        s.set_gear(m, Some(if i < bows { Make::Bows } else { Make::Swords }));
    }
}
fn all(s: &Sim, h: u32) -> Vec<Pid> {
    let h = s.host(h).unwrap();
    h.members.iter().copied().chain([h.captain]).collect()
}
/// Every bow and sword there is: in hands, in packs, on the ground and at the smithies.
fn weapons(s: &Sim) -> usize {
    let hands = s.live.iter().filter(|&&p| s.gear(p).is_some()).count();
    let packs: usize = s.hosts.iter().map(|h| (s.spare(h.id, Make::Bows) + s.spare(h.id, Make::Swords)) as usize).sum();
    hands + packs + s.spoils.ground.iter().filter(|d| d.gone.is_none()).count() + s.craft.towns.iter().map(|t| t.weapons() as usize).sum::<usize>()
}

#[test]
fn the_winner_takes_the_weapons_of_the_beaten() {
    let (mut s, a, b) = meeting(Rivals::Neighbourly, Posture::Fierce, 30, 10);
    s.craft.towns.iter_mut().for_each(|t| t.stock = vec![40, 0, 0, 40]);
    all(&s, a).iter().for_each(|&m| s.set_gear(m, None));
    arm_all(&mut s, b, 5);
    let (had, losers) = (weapons(&s), all(&s, b));
    assert_eq!(had, 10);
    s.order(a, Order::Attack(b));
    for _ in 0..300 * 20 {
        if s.host(b).is_none() {
            break;
        }
        s.tick();
    }
    assert!(s.host(b).is_none(), "ten against thirty do not last");
    let h = s.host(a).unwrap();
    let (bows, swords) = (s.armed(h, Make::Bows), s.armed(h, Make::Swords));
    println!("{bows} bows and {swords} swords for {} people", h.size());
    assert!(bows == 5 && swords == 5 && weapons(&s) == had);
    assert!(losers.iter().all(|&p| s.gear(p).is_none()), "nobody takes a weapon home");
    assert!(told(&s, "5 bows and 5 swords from the battlefield"));
    // They lie there for a moment yet, and then they are picked up.
    assert!(!s.spoils.ground.is_empty() && s.spoils.ground.iter().all(|d| d.gone.is_some()));
    run(&mut s, 40);
    assert!(s.spoils.ground.is_empty());
}

#[test]
fn what_nobody_can_use_goes_to_the_smithy() {
    let (mut s, a, b) = meeting(Rivals::Neighbourly, Posture::Firm, 12, 12);
    let v = s.villages.iter().position(|v| v.realm == PLAYER).unwrap();
    s.craft.towns.iter_mut().for_each(|t| t.stock = vec![40, 0, 0, 40]);
    // Everybody has something already but for two, and bows are for half of them only.
    arm_all(&mut s, a, 6);
    let m = all(&s, a);
    s.set_gear(m[10], None);
    s.set_gear(m[11], None);
    arm_all(&mut s, b, 9);
    let (had, at) = (weapons(&s), s.host(a).unwrap().pos);
    s.drop_all(b);
    s.disband(b);
    s.claim(a, at, &[PLAYER]);
    let h = s.host(a).unwrap();
    assert!(s.armed(h, Make::Bows) == 6 && s.armed(h, Make::Swords) == 6);
    assert!(s.spare(a, Make::Bows) == 9 && s.spare(a, Make::Swords) == 1 && weapons(&s) == had);
    assert!(told(&s, "10 of them to spare"));
    // It is still there after saving and loading.
    let mut s = decode(&encode(&s).unwrap()).unwrap();
    assert_eq!(s.spare(a, Make::Bows), 9);
    // At home it goes on the rack.
    run(&mut s, 3);
    assert!(s.spare(a, Make::Bows) == 0 && s.town(v).has(Make::Bows) == 9 && s.town(v).has(Make::Swords) == 1);
}

#[test]
fn villagers_keep_what_they_take_and_find_what_is_left() {
    let (mut s, a, b) = meeting(Rivals::Neighbourly, Posture::Firm, 8, 12);
    let v = s.villages.iter().position(|v| v.realm == PLAYER).unwrap();
    s.craft.towns.iter_mut().for_each(|t| t.stock = vec![40, 0, 0, 40]);
    arm_all(&mut s, b, 4);
    let at = s.host(a).unwrap().pos;
    s.drop_all(b);
    s.disband(b);
    s.host_mut(a).unwrap().militia = Some(v as u16);
    s.claim(a, at, &[PLAYER]);
    assert!(s.town(v).has(Make::Bows) == 4 && s.town(v).has(Make::Swords) == 8);
    assert!(told(&s, "gathered 4 bows and 8 swords from the battlefield"));
    // Nobody claimed this one: in the morning it is at the nearest smithy.
    s.spoils.ground = vec![crate::sim::spoils::Dropped { pos: s.villages[v].c, make: Make::Swords, of: b, gone: None }];
    s.spoils_day();
    assert!(s.spoils.ground.is_empty() && s.town(v).has(Make::Swords) == 9);
}

#[test]
fn who_gets_away_keeps_all_weapons() {
    // From a fight with somebody firm, who strikes once more.
    let (mut s, a, b) = meeting(Rivals::Neighbourly, Posture::Gentle, 20, 20);
    s.craft.towns.iter_mut().for_each(|t| t.stock = vec![40, 0, 0, 40]);
    let home = s.villages.iter().position(|v| v.realm == PLAYER).unwrap();
    let to = s.villages[home].near[0];
    arm_all(&mut s, a, 0);
    all(&s, b).iter().for_each(|&m| s.set_gear(m, None));
    s.host_mut(b).unwrap().posture = Posture::Firm;
    s.order(a, Order::Attack(b));
    // Some are wounded, and leave their swords on the field.
    let swords = |s: &Sim| s.armed(s.host(a).unwrap(), Make::Swords) + s.spare(a, Make::Swords) as usize;
    for _ in 0..120 * 20 {
        s.tick();
        if s.spoils.ground.len() >= 2 {
            break;
        }
    }
    assert!(s.host(a).unwrap().fighting() && swords(&s) < 20 && weapons(&s) == 20);
    assert!(s.order(a, Order::Village(to, Deed::Visit)));
    run(&mut s, 2);
    println!("{} people got away with {} swords", s.host(a).unwrap().size(), swords(&s));
    assert!(swords(&s) == 20 && s.host(a).unwrap().size() < 20);
    assert!(all(&s, b).iter().all(|&m| s.gear(m).is_none()) && !told(&s, "from the battlefield"));
}

#[test]
fn a_siege_given_up_costs_no_weapons() {
    let (mut s, v, h) = super::walls::walled(Posture::Fierce, 36);
    s.craft.towns.iter_mut().for_each(|t| t.stock = vec![40, 0, 0, 40]);
    arm_all(&mut s, h, 0);
    let n = s.host(h).unwrap().size();
    assert!(until(&mut s, 900, "beating on"));
    for _ in 0..240 * 20 {
        s.tick();
        if s.spoils.ground.iter().filter(|d| d.of == h).count() > 1 {
            break;
        }
    }
    assert!(s.host(h).unwrap().besieging() && !s.spoils.ground.is_empty(), "nobody was hurt at the gates");
    let from = s.p(s.host(h).unwrap().captain).village;
    s.order(h, Order::Village(from, Deed::Visit));
    run(&mut s, 3);
    let host = s.host(h).unwrap();
    println!("{} of {n} left the siege with {} swords", host.size(), s.armed(host, Make::Swords) + s.spare(h, Make::Swords) as usize);
    assert!(host.size() < n && s.armed(host, Make::Swords) + s.spare(h, Make::Swords) as usize == n);
    assert_eq!(s.town(v).weapons(), 0);
}

#[test]
fn saves_from_before_there_were_spoils_still_open() {
    let s = Sim::new(7, Rivals::Contested);
    let mut old = encode(&s).unwrap();
    old.truncate(old.len() - postcard::to_stdvec(&s.spoils).unwrap().len() - chart(&s));
    old[..8].copy_from_slice(BEFORE_SPOILS);
    let b = decode(&old).unwrap();
    assert!(b.spoils.ground.is_empty() && b.spoils.packs.is_empty() && b.live == s.live);
}

#[test]
fn a_cart_for_every_hundred_food_or_ten_weapons() {
    let (mut s, a, _) = meeting(Rivals::Neighbourly, Posture::Firm, 12, 12);
    for (food, swords, carts) in [(0.0, 0, 0), (20.0, 0, 0), (40.0, 0, 1), (100.0, 0, 1), (101.0, 0, 2), (0.0, 10, 1), (0.0, 11, 2), (50.0, 5, 1), (260.0, 12, 4)] {
        s.host_mut(a).unwrap().food = food;
        s.spoils.packs.insert(a, vec![0, 0, swords, 0]);
        assert_eq!(s.carts(s.host(a).unwrap()), carts, "{food} food and {swords} swords");
    }
}

#[test]
fn a_soldier_leads_every_cart() {
    let (mut s, a, _) = meeting(Rivals::Neighbourly, Posture::Firm, 12, 12);
    let here = s.village_at(s.host(a).unwrap().pos);
    let others: Vec<Vec2> = s.villages.iter().enumerate().filter(|(v, o)| Some(*v) != here && o.realm != 2).map(|(_, o)| o.c).collect();
    s.host_mut(a).unwrap().food = 260.0;
    assert!(others.into_iter().any(|c| s.order(a, Order::Go(c)) && s.host(a).unwrap().path.len() > 1), "somewhere to go");
    // Once the last of them is on the road.
    let mut seen = 0;
    for _ in 0..60 * 20 {
        s.tick();
        let Some(h) = s.host(a).filter(|h| !h.path.is_empty() && !h.fighting() && !h.besieging()) else { break };
        if h.back_along(h.cart_at(2) + 25.0).is_none() {
            continue;
        }
        let led: Vec<(usize, Pid)> = h.members.iter().enumerate().filter_map(|(i, &m)| Some((h.tends(i)?, m))).collect();
        assert_eq!(led.iter().map(|l| l.0).collect::<Vec<_>>(), [0, 1, 2]);
        let near = led.iter().filter(|(k, m)| (s.p(*m).pos - h.back_along(h.cart_at(*k)).unwrap()).length() < 2.0).count();
        seen += (near == 3) as usize;
    }
    println!("all three led in {seen} pictures");
    assert!(seen > 100);
    // What has been eaten leaves an empty cart, which is led as far as the next halt.
    s.host_mut(a).unwrap().food = 150.0;
    s.tick();
    let h = s.host(a).unwrap();
    assert_eq!(h.wagons, if h.path.is_empty() { 2 } else { 3 });
    s.order(a, Order::Hold);
    s.tick();
    assert_eq!(s.host(a).unwrap().wagons, 2);
}
