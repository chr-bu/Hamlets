//! What captains carry and learn, and what becomes of them.
use super::*;

#[test]
fn a_fierce_captain_puts_the_smith_to_swords_and_the_host_takes_them_up() {
    let mut s = Sim::new(7, Rivals::None);
    assert!(s.craft.towns.iter().filter(|t| t.mine.is_some()).count() >= 2);
    let v = s.villages.iter().position(|v| v.realm == PLAYER).unwrap();
    let h = s.hosts[0].id;
    let bare = s.might(s.host(h).unwrap());
    s.craft.towns[v].iron = 60.0;
    s.villages[v].wood = 100.0;
    s.host_mut(h).unwrap().posture = Posture::Fierce;
    s.order(h, Order::Village(v as u16, Deed::Smithy));
    for _ in 0..4 {
        run(&mut s, 240);
    }
    let host = s.host(h).unwrap();
    println!("{} swords for {} after four days", s.armed(host, Make::Swords), host.size());
    assert!(s.armed(host, Make::Swords) >= 4 && s.might(host) > bare + 1.5);
    assert_eq!(s.gear(host.captain), Some(Make::Swords));
    for e in s.news(PLAYER).filter(|e| e.text.contains("from the smithy")) {
        println!("{}", e.text);
    }
    assert!(told(&s, "took 1 sword from the smithy") && told(&s, "armed now"));
    // They go back on the rack when everybody goes home.
    let n = s.armed(host, Make::Swords) + s.town(v).has(Make::Swords) as usize;
    s.disband(h);
    assert!(s.town(v).has(Make::Swords) as usize + s.craft.towns.iter().enumerate().filter(|t| t.0 != v).map(|t| t.1.has(Make::Swords) as usize).sum::<usize>() >= n.min(40));
}

#[test]
fn a_rack_full_of_weapons_is_handed_out_in_one_entry() {
    let mut s = Sim::new(7, Rivals::None);
    let v = s.villages.iter().position(|v| v.realm == PLAYER).unwrap();
    s.craft.towns[v].stock = vec![0, 3, 2];
    s.tick();
    run(&mut s, 20);
    let l: Vec<&str> = s.news(PLAYER).filter(|e| e.text.contains("from the smithy")).map(|e| e.text.as_str()).collect();
    println!("{l:?}");
    assert!(l.len() == 1 && l[0].contains("took 3 bows and 2 swords from the smithy") && l[0].contains("5 of"));
}

#[test]
fn captains_keep_out_of_reach_in_a_fight() {
    for seed in [3, 7, 23] {
        let (mut s, a, b) = meeting_in(seed, Rivals::Contested, Posture::Fierce, 14, 14);
        s.order(a, Order::Attack(b));
        let (mut n, mut reached, mut led) = (0, 0, 0);
        for _ in 0..120 * 20 {
            s.tick();
            let (Some(h), Some(e)) = (s.host(a), s.host(b)) else { break };
            if !h.fighting() || s.ticks % 20 != 0 || h.members.len() < 3 || e.members.len() < 3 {
                continue;
            }
            for (h, e) in [(h, e), (e, h)] {
                let near = |p: Pid| e.members.iter().map(|&m| (s.p(m).pos - s.p(p).pos).length()).fold(f32::MAX, f32::min);
                n += 1;
                reached += usize::from(near(h.captain) < 2.0);
                led += h.members.iter().filter(|&&m| near(m) < 2.0).count();
            }
        }
        println!("land {seed}: a foe within reach of the captain in {reached} of {n} cases, {:.1} followers on average", led as f32 / n as f32);
        assert!(n > 8 && reached * 8 <= n);
    }
}

#[test]
fn a_wounded_captain_leads_on_and_learns() {
    let mut s = Sim::new(7, Rivals::None);
    let h = s.hosts[0].id;
    let c = s.hosts[0].captain;
    // Most blows that bring a captain down only wound them.
    let mut led_on = 0;
    for _ in 0..12 {
        s.hurt(c, 90.0, false);
        if s.p(c).dead.is_some() {
            break;
        }
        led_on += 1;
        assert!(s.host(h).unwrap().captain == c && s.p(c).captain);
    }
    assert!(led_on > 0);
    let c = s.host(h).unwrap().captain;
    s.pm(c).captain = true;
    for _ in 0..40 {
        s.learn(c, Knack::Speech, 0.1);
    }
    assert!(s.knack(c, Knack::Speech) > 0.9 && s.knack(c, Knack::Speech) <= 1.0 && s.knack(c, Knack::Works) == 0.0);
    assert!(told(&s, "has become a renowned speaker"));
}

#[test]
fn a_renowned_captain_who_falls_gets_a_monument() {
    let fall = |known: f32| {
        let mut s = Sim::new(7, Rivals::None);
        let c = s.hosts[0].captain;
        s.skills.insert(c, vec![0.1, known]);
        while s.p(c).dead.is_none() {
            s.hurt(c, 90.0, true);
        }
        (s, c)
    };
    let count = |s: &Sim| s.buildings.iter().filter(|b| b.kind == BKind::Monument).count();
    let (s, _) = fall(0.6);
    assert!(count(&s) == 0 && !told(&s, "monument"));
    let (mut s, c) = fall(0.8);
    assert!(count(&s) == 1 && told(&s, "the renowned fighter, and will raise a monument"));
    let b = s.buildings.iter().position(|b| b.kind == BKind::Monument).unwrap();
    assert!(s.buildings[b].village == s.p(c).village && s.buildings[b].folk == [c] && s.buildings[b].built < 0.1);
    let days = (0..16).find(|_| {
        run(&mut s, 240);
        s.buildings[b].built >= 1.0
    });
    println!("finished after {days:?} days");
    assert!(days.is_some() && told(&s, "The monument to"));
    // It is nobody's home, and it is kept in a save.
    assert!(s.live.iter().all(|&p| s.p(p).home as usize != b));
    assert!(decode(&encode(&s).unwrap()).unwrap().buildings[b].folk == [c]);
    // Only those who fall in battle are honoured so.
    let c = s.hosts[0].captain;
    s.skills.insert(c, vec![0.9]);
    s.die(c, "in their sleep", End::Died);
    assert!(count(&s) == 1);
}

#[test]
fn experience_makes_captains_better() {
    // The same march, and the same village to win, with and without it.
    let time = |known: Vec<f32>| {
        let mut s = Sim::new(7, Rivals::None);
        let (h, c) = (s.hosts[0].id, s.hosts[0].captain);
        s.skills.insert(c, known);
        s.host_mut(h).unwrap().food = 500.0;
        let home = s.p(c).village as usize;
        let v = s.villages[home].near[0];
        s.order(h, Order::Village(v, Deed::WinOver));
        let mut there = 0;
        for t in 0..2400 {
            run(&mut s, 1);
            if there == 0 && s.host(h).unwrap().path.is_empty() {
                there = t;
            }
            if s.villages[v as usize].realm == PLAYER {
                return (there, t - there, s.knack(c, Knack::Speech), s.knack(c, Knack::March));
            }
        }
        panic!("never won");
    };
    let (new, old) = (time(vec![]), time(vec![0.9, 0.9, 0.9, 0.9]));
    println!("march and winning over: {new:?} without experience, {old:?} with");
    assert!(new.2 > 0.05 && new.3 > 0.0);
    assert!(old.0 * 10 < new.0 * 9 && old.1 * 10 < new.1 * 9);
}
