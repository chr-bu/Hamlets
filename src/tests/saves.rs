//! Saves and settings, old and new.
use super::*;

#[test]
fn save_round_trip_continues_identically() {
    let mut a = Sim::new(11, Rivals::Contested);
    for _ in 0..3000 {
        a.tick();
    }
    // A loaded land starts with an empty neighbour grid, which refills at once.
    let mut b = decode(&encode(&a).unwrap()).unwrap();
    assert_eq!(a.ticks, b.ticks);
    assert_eq!(a.live, b.live);
    assert_eq!(a.world.trees.len(), b.world.trees.len());
    for _ in 0..200 {
        b.tick();
    }
    assert!(b.live.iter().all(|&p| b.p(p).pos.is_finite()));
}

#[test]
fn saves_from_before_the_wildlife_still_open() {
    let mut a = Sim::new(11, Rivals::None);
    (a.wild, a.craft, a.market) = (Wild::default(), Craft::default(), Market::default());
    a.deer = (0..40).map(|k| { let p = a.villages[0].c + vec2(k as f32, 60.0); Beast { pos: p, prev: p, yaw: 0.0, goal: p, t: 0.0, owner: 0, shade: 0 } }).collect();
    let mut old = encode(&a).unwrap();
    old.truncate(old.len() - shops(&a) - postcard::to_stdvec(&Wild::default()).unwrap().len() - postcard::to_stdvec(&Craft::default()).unwrap().len() - 1 - SAGA);
    old[..8].copy_from_slice(BEFORE_WILDLIFE);
    let mut b = decode(&old).unwrap();
    assert_eq!(a.live, b.live);
    assert!(b.deer.is_empty() && b.wild.count(Sp::Deer) >= 40 && b.wild.count(Sp::Wolf) > 0);
    for _ in 0..200 {
        b.tick();
    }
    // Real saves, when there are some to try: HAMLETS_SAVES="a.save b.save"
    for f in std::env::var("HAMLETS_SAVES").unwrap_or_default().split_whitespace() {
        let mut s = decode(&std::fs::read(f).unwrap()).unwrap();
        let folk = s.live.len();
        for _ in 0..4800 {
            s.tick();
        }
        println!("{f}: {folk} people, {} animals, {}", s.wild.animals.len(), s.date(s.day));
        assert!(decode(&encode(&s).unwrap()).is_ok());
    }
}

#[test]
fn broken_saves_are_refused() {
    assert!(decode(b"nonsense").is_err());
    assert!(decode(b"WARLRD01xx").is_err());
    assert!(decode(b"WARLRD02xx").is_err());
    assert!(decode(b"WARLRD03xx").is_err());
    assert!(decode(b"WARLRD04xx").is_err());
}

#[test]
fn settings_survive_and_bad_ones_are_ignored() {
    let mut g = Game::new(Sim::new(7, Rivals::None));
    (g.music, g.scale, g.sharp, g.ease, g.light, g.log) = (false, 1.3, 0.6, true, true, 512.0);
    let kept = g.settings();
    let mut h = Game::new(Sim::new(7, Rivals::None));
    h.use_settings(&kept);
    assert_eq!(h.settings(), kept);
    h.use_settings("sharpness NaN\ntext lots\nmusic\nnonsense 4\nlight maybe\n");
    assert_eq!(h.settings(), kept);
    h.use_settings("sharpness 9\n");
    assert_eq!(h.sharp, 1.0);
}

#[test]
fn saves_from_before_captains_learned_still_open() {
    let mut a = Sim::new(11, Rivals::Contested);
    run(&mut a, 20);
    a.skills.clear();
    a.market = Market::default();
    let mut old = encode(&a).unwrap();
    old.truncate(old.len() - shops(&a) - 1 - SAGA);
    old[..8].copy_from_slice(BEFORE_SKILLS);
    let b = decode(&old).unwrap();
    assert!(b.live == a.live && b.craft.towns.len() == a.craft.towns.len() && b.skills.is_empty());
    // And what they know now is kept.
    a.skills.insert(5, vec![0.5, 0.25]);
    assert_eq!(decode(&encode(&a).unwrap()).unwrap().skills, a.skills);
}

#[test]
fn a_fight_goes_on_after_loading() {
    let (mut s, a, b) = meeting(Rivals::Contested, Posture::Fierce, 20, 20);
    assert!((0..60).any(|_| {
        run(&mut s, 1);
        s.host(a).is_some_and(|h| h.fighting())
    }));
    let mut t = decode(&encode(&s).unwrap()).unwrap();
    assert!([a, b].iter().all(|&h| t.host(h).unwrap().state == State::Fighting && s.host(h).unwrap().state == State::Fighting));
    // Whoever only faces a rival when the land is saved does so again at once.
    let (mut f, a, _) = meeting(Rivals::Contested, Posture::Gentle, 20, 20);
    run(&mut f, 5);
    assert!(f.host(a).unwrap().facing().is_some());
    let mut f = decode(&encode(&f).unwrap()).unwrap();
    assert!(f.host(a).unwrap().state == State::Free);
    run(&mut f, 2);
    run(&mut t, 2);
    assert!(f.host(a).unwrap().facing().is_some());
}

#[test]
fn saves_from_before_forced_marches_still_open() {
    let s = Sim::new(7, Rivals::Contested);
    let mut old = encode(&s).unwrap();
    old.truncate(old.len() - shops(&s) - 5);
    old[..8].copy_from_slice(BEFORE_HASTE);
    let b = decode(&old).unwrap();
    assert!(b.played == s.played && b.live == s.live && b.toil.forced.is_empty() && b.toil.beaten.is_empty());
}

#[test]
fn saves_from_before_there_was_war_still_open() {
    let s = Sim::new(7, Rivals::Contested);
    let mut old = encode(&s).unwrap();
    old.truncate(old.len() - shops(&s) - 3);
    old[..8].copy_from_slice(BEFORE_WAR);
    let b = decode(&old).unwrap();
    assert!(b.live == s.live && b.fate.homeless.is_empty() && b.fate.lost.is_empty());
}

#[test]
fn saves_from_before_there_were_bands_still_open() {
    let mut s = Sim::new(7, Rivals::Contested);
    let h = s.hosts.iter().find(|h| h.realm == PLAYER).unwrap();
    let (cap, m) = (h.captain, h.members[0]);
    s.skills.insert(m, vec![0.0, 0.0, 0.0, 0.0, 0.9]);
    let mut old = encode(&s).unwrap();
    old.truncate(old.len() - shops(&s) - 1);
    old[..8].copy_from_slice(BEFORE_BANDS);
    // Whoever is renowned already joins at once.
    assert!(decode(&old).unwrap().followers(cap) == [m]);
}

#[test]
fn saves_from_before_there_were_workshops_still_open() {
    let s = Sim::new(7, Rivals::Contested);
    let mut old = encode(&s).unwrap();
    old.truncate(old.len() - shops(&s));
    old[..8].copy_from_slice(BEFORE_SHOPS);
    // The same carpenters, and those who are in a host have what they would have been given.
    let b = decode(&old).unwrap();
    assert!(!b.shops.kit.is_empty() && b.shops.carpenters == s.shops.carpenters && b.shops.kit == s.shops.kit);
}

/// The game was called Warlords before: its lands come along once, and the old ones stay.
#[test]
fn lands_come_along_to_the_new_name() {
    let at = std::env::temp_dir().join(format!("hamlets-test-{}", std::process::id()));
    let (old, new) = (at.join("warlords"), at.join("hamlets"));
    std::fs::create_dir_all(&old).unwrap();
    std::fs::write(old.join("land.save"), "one").unwrap();
    std::fs::write(old.join("settings.txt"), "two").unwrap();
    crate::save::bring_over(&old, &new).unwrap();
    let read = |p: &std::path::Path| std::fs::read_to_string(p.join("land.save")).unwrap();
    assert!(read(&new) == "one" && read(&old) == "one" && new.join("settings.txt").exists() && !new.join("land.previous").exists());
    std::fs::write(old.join("land.save"), "older").unwrap();
    crate::save::bring_over(&old, &new).unwrap();
    assert!(read(&new) == "one", "a land played under the new name must not be replaced");
    std::fs::remove_dir_all(&at).unwrap();
}
