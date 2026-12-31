use super::*;

#[test]
fn nobody_commands_what_is_not_theirs() {
    let mut s = Sim::new(7, Rivals::Contested);
    let theirs = s.banners(2).next().map(|h| (h.id, h.order, h.posture)).expect("Macbeth has a host");
    let v = s.villages.iter().position(|v| v.realm == 2).unwrap();
    let ours = s.villages.iter().position(|v| v.realm == PLAYER).unwrap();
    for c in [Command::March(theirs.0, Order::Go(s.villages[ours].c)), Command::Bearing(theirs.0, Posture::Fierce), Command::Wall(v as u16, true), Command::RestSmith(v as u16), Command::Captain(v as u16, None), Command::SendSpy(ours as u16), Command::Peace, Command::Wall(9999, true), Command::March(9999, Order::Hold)] {
        assert_eq!(s.obey(PLAYER, c), Answer::No, "{c:?}");
    }
    let h = s.host(theirs.0).unwrap();
    assert!((h.id, h.order, h.posture) == theirs && !s.town(v).guard, "they obeyed a stranger");
    // The same orders from their own lord are followed.
    assert_eq!(s.obey(2, Command::Bearing(theirs.0, Posture::Fierce)), Answer::Done);
    assert_eq!(s.obey(2, Command::Wall(v as u16, true)), Answer::Done);
    assert!(s.host(theirs.0).unwrap().posture == Posture::Fierce && s.town(v).guard);
}

/// Portia is played, and the computer leads the realm that is usually the player's.
#[test]
fn the_rules_do_not_care_which_lord_is_played() {
    let land = || Sim::led_by(3, 7, Rivals::Contested);
    let (g, mut s) = (Game::new(land()), land());
    assert!(g.me == 3 && g.sim.host(g.active.unwrap()).unwrap().realm == 3);
    let (h, order) = s.banners(3).next().map(|h| (h.id, h.order)).unwrap();
    let home = s.banners(3).next().unwrap().pos;
    assert!(s.in_sight(3, home) && !s.in_sight(PLAYER, home) && !s.unseen(3).contains(&h));
    assert_eq!(s.obey(PLAYER, Command::Bearing(h, Posture::Fierce)), Answer::No);
    let mut led = false;
    for _ in 0..240 {
        run(&mut s, 1);
        led |= s.banners(PLAYER).any(|h| h.order != Order::Hold);
    }
    assert!(led, "nobody leads the first realm");
    assert!(s.host(h).is_some_and(|h| h.order == order), "the computer gave orders to a host that is played");
    assert!(s.lords[3].plans.is_empty() && s.lord_name(3) == "you" && s.lord_name(1) == "Hamlet");
    assert_ne!(s.obey(3, Command::Bearing(h, Posture::Gentle)), Answer::No);
}

#[test]
fn every_lord_can_be_played() {
    for me in 1..REALMS as u8 {
        for rivals in [Rivals::None, Rivals::Contested] {
            let s = Sim::led_by(me, 7, rivals);
            let usual = Sim::new(7, rivals);
            let home = |s: &Sim, r: u8| s.villages.iter().position(|v| v.realm == r);
            assert_eq!(home(&s, me), home(&usual, PLAYER), "the player starts in the best place");
            for r in (1..REALMS as u8).filter(|&r| r != me) {
                assert_eq!(s.holdings(r), usize::from(rivals != Rivals::None));
            }
            assert!(s.news(me).any(|e| e.heard.concerns(me) && e.text.contains("look to you")));
            // Saved, loaded and sailed on, it is still the same lord.
            let b = decode(&encode(&s).unwrap()).unwrap();
            assert!(Game::new(b).me == me && s.realm_name(me) == "Your realm");
            if rivals == Rivals::Contested {
                let mut n = s.set_sail(8, rivals, None);
                assert!(n.played == [me] && n.captains(me) == 1 && n.saga.isles.len() == 1);
                run(&mut n, 30);
                assert!(n.captains(me) >= 1);
            }
        }
    }
}

#[test]
fn saves_from_before_there_was_a_choice_still_open() {
    let s = Sim::new(7, Rivals::Contested);
    let mut old = encode(&s).unwrap();
    old.truncate(old.len() - shops(&s) - 7);
    old[..8].copy_from_slice(BEFORE_LORDS);
    let b = decode(&old).unwrap();
    assert!(b.played == [PLAYER] && b.live == s.live && b.watch.spies.len() == s.watch.spies.len());
    // One that names nobody is refused.
    let mut bad = encode(&s).unwrap();
    let who = bad.len() - shops(&s) - 6;
    bad[who] = 0;
    assert!(decode(&bad).is_err());
}
