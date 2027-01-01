//! The campaign: a chart of islands, what they give, and how it is won.
use super::*;
use crate::sim::{Chart, Hold};
use crate::sim::chart::{Boon, ISLES};

/// A land that is won, with three captains more than it began with.
fn won(seed: u32, rivals: Rivals) -> (Sim, Vec<Pid>) {
    let mut s = Sim::new(seed, rivals);
    let v = s.villages.iter().position(|v| v.realm == PLAYER).unwrap();
    for _ in 0..3 {
        s.raise_captain(v, PLAYER).unwrap();
    }
    let caps: Vec<Pid> = s.banners(PLAYER).map(|h| h.captain).collect();
    let day = s.day;
    for (k, &c) in caps.iter().enumerate() {
        s.pm(c).born = day - 30.0 * YEAR;
        s.skills.insert(c, vec![0.2 * k as f32; 6]);
    }
    win(&mut s);
    (s, caps)
}
/// Two villages in three look to the player, and the rest stays as it is.
fn win(s: &mut Sim) {
    for v in 0..s.villages.len() {
        if s.holdings(PLAYER) * 3 < s.villages.len() * 2 {
            s.villages[v].realm = PLAYER;
            s.villages[v].hearts = [0.0, 90.0, 0.0, 0.0, 0.0];
        }
    }
    run(s, 21);
    assert!(s.won);
}

#[test]
fn every_chart_can_be_sailed() {
    for seed in 0..300 {
        for first in [1, 3] {
            let c = Chart::draw(seed, first, &[]);
            assert!(c.isles.len() == ISLES && c.here == 0 && c.isles[0].seed == seed && !c.isles[0].lords.contains(&first));
            let homes: Vec<u8> = c.isles.iter().filter_map(|i| if let Hold::Home(l) = i.hold { Some(l) } else { None }).collect();
            assert!(homes.len() == 3 && !homes.contains(&first) && (0..3).all(|i| !homes[..i].contains(&homes[i])));
            assert!(c.isles[0].near.len() >= 2, "no choice on {seed}");
            assert!(c.isles[0].near.iter().all(|&n| !matches!(c.isles[n as usize].hold, Hold::Home(_))), "a lord is from next door on {seed}");
            for (i, a) in c.isles.iter().enumerate() {
                assert!(a.near.iter().all(|&n| n as usize != i && c.isles[n as usize].near.contains(&(i as u8))));
                assert!(c.isles[..i].iter().all(|b| b.seed != a.seed && b.name != a.name && (b.at - a.at).length() > 0.1));
            }
            // Whatever one wins first, there is always somewhere to go until all of it is won.
            let mut c = c;
            c.isles[0].won = true;
            for k in 1..ISLES {
                let l = c.choices();
                assert!(!l.is_empty() && !c.complete());
                c.isles[l[(seed as usize + k) % l.len()]].won = true;
            }
            assert!(c.complete() && c.choices().is_empty());
        }
    }
}

#[test]
fn lords_who_lose_their_home_are_out_of_it() {
    let mut c = Chart::draw(7, PLAYER, &[]);
    c.isles[0].won = true;
    let h = c.isles.iter().position(|i| i.hold == Hold::Home(2)).unwrap();
    let was = c.might(h);
    let other = (1..ISLES).find(|&i| i != h && c.lords(i).contains(&2)).unwrap();
    assert!(c.stake(2) >= 2 && was >= 3);
    // Taking what else they have makes their home easier.
    let mut less = c.clone();
    (1..ISLES).filter(|&i| i != h).for_each(|i| less.isles[i].won = true);
    assert!(less.stake(2) == 1 && less.might(h) <= was);
    c.isles[h].won = true;
    assert!(c.beaten(2) && c.stake(2) == 0 && !c.lords(other).contains(&2));
}

#[test]
fn an_island_won_sends_what_it_has_and_keeps_a_steward() {
    let (mut s, caps) = won(7, Rivals::Contested);
    assert!(s.chart.isles[0].won && s.chart.held() == 1 && told(&s, "That makes 1 of 8 islands"));
    let free = s.chart.isles.iter().position(|i| i.hold == Hold::Free).unwrap();
    for (boon, skilled) in [(Boon::Swords, true), (Boon::Folk, true), (Boon::Folk, false)] {
        s.chart.isles[0].boon = boon;
        let who = if skilled { caps[3] } else { caps[0] };
        let n = s.sail_to(free, Some(caps[2]), Some(who));
        assert!(n.chart.here as usize == free && n.saga.isles.len() == 1);
        let w = n.chart.isles[0].steward.clone().unwrap();
        assert!(w.name == s.p(who).full() && !n.live.iter().any(|&p| n.p(p).full() == w.name));
        assert!(n.saga.roll.iter().any(|l| l.end == End::Steward && l.name == w.name));
        let h = n.hosts.iter().find(|h| h.realm == PLAYER).unwrap();
        assert!(n.p(h.captain).full() == s.p(caps[2]).full());
        let amount = boon.amount(Some(w.skill));
        assert!(amount > boon.amount(None) && boon.amount(Some(1.0)) >= amount);
        let v = n.villages.iter().position(|v| v.realm == PLAYER).unwrap();
        match boon {
            Boon::Swords => assert!(n.town(v).has(Make::Swords) as usize >= amount, "{} of {amount}", n.town(v).has(Make::Swords)),
            _ => assert_eq!(n.live.iter().filter(|&&p| n.p(p).log.iter().any(|l| l.1.starts_with("Came over from"))).count(), amount),
        }
        assert!(told(&n, "The islands you hold have sent"));
        assert!(n.live.iter().all(|&i| n.buildings[n.p(i).home as usize].folk.contains(&i)));
    }
}

#[test]
fn each_kind_of_island_has_the_lords_it_should() {
    let (s, _) = won(7, Rivals::War);
    for kind in 0..3 {
        let i = s.chart.isles.iter().skip(1).position(|i| match i.hold { Hold::Free => kind == 0, Hold::Contested => kind == 1, Hold::Home(_) => kind == 2 }).unwrap() + 1;
        let mut n = s.sail_to(i, None, None);
        let there: Vec<u8> = (2..5).filter(|&r| n.holdings(r) > 0).collect();
        println!("{:?}: {:?} of {}, hosts {:?}", s.chart.isles[i].hold, (0..5).map(|r| n.holdings(r)).collect::<Vec<_>>(), n.villages.len(), n.hosts.iter().map(|h| (h.realm, h.size())).collect::<Vec<_>>());
        assert!(there == s.chart.lords(i) && n.holdings(PLAYER) == [1, 2, 3][kind] && n.holdings(0) * 4 >= n.villages.len());
        if let Hold::Home(l) = s.chart.isles[i].hold {
            assert!(n.holdings(l) * 2 < n.villages.len() && n.holdings(l) * 4 > n.villages.len());
            assert!((0..n.villages.len()).any(|v| n.villages[v].realm == l && n.town(v).walled()));
            assert!(n.banners(l).count() > 1 && n.banners(l).any(|h| n.renown(h.captain).is_some()));
            // Won, and they are gone for good.
            n.chart.isles.iter_mut().for_each(|i| i.won |= i.hold != Hold::Home(l));
            win(&mut n);
            assert!(n.chart.beaten(l) && told(&n, "out of the campaign") && n.chart.complete() && told(&n, "and with it all"));
        } else {
            assert_eq!(n.holdings(there[0]) > 1, kind == 1);
            run(&mut n, 60);
        }
    }
}

#[test]
fn campaigns_from_before_there_was_a_chart_go_on() {
    let (s, _) = won(7, Rivals::Contested);
    let n = s.set_sail(11, Rivals::Contested, None);
    let old = |s: &Sim| {
        let mut b = encode(s).unwrap();
        b.truncate(b.len() - chart(s));
        b[..8].copy_from_slice(BEFORE_CHART);
        decode(&b).unwrap()
    };
    let o = old(&n);
    // The island that was left is theirs, and they are on the next.
    assert!(o.chart.isles.len() == ISLES && o.chart.here == 1 && o.chart.isles[0].won && !o.chart.isles[1].won);
    assert!(o.chart.isles[0].seed == 7 && o.chart.isles[1].seed == 11 && o.chart.isles[0].name == n.saga.isles[0].home);
    assert!(old(&s).chart.isles[0].won);
    // Nobody has to campaign who plays alone or among neighbours.
    assert!(!old(&Sim::new(7, Rivals::Neighbourly)).chart.on() && !Sim::new(7, Rivals::None).chart.on());
    // However many islands somebody has been to, the lords are still to be beaten.
    for n in 1..14 {
        let many: Vec<voyage::Isle> = (0..n).map(|k| voyage::Isle { seed: 50 + k, home: format!("Home {k}"), years: 1.0 }).collect();
        let mut c = Chart::draw(99, PLAYER, &many);
        assert!(c.here as u32 == n && c.held() as u32 == n && c.isles.iter().filter(|i| matches!(i.hold, Hold::Home(_))).count() == 3);
        c.isles[n as usize].won = true;
        assert!(c.choices().len() >= 2, "no choice after {n}");
    }
}
