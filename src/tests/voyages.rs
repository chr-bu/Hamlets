//! From one island to the next.
use super::*;

#[test]
fn the_retinue_sails_on() {
    let mut s = Sim::new(7, Rivals::Contested);
    let v = s.villages.iter().position(|v| v.realm == PLAYER).unwrap();
    for _ in 0..3 {
        let h = s.raise_captain(v, PLAYER).unwrap();
        s.muster(h, v, 3);
    }
    let caps: Vec<Pid> = s.hosts.iter().filter(|h| h.realm == PLAYER).map(|h| h.captain).collect();
    for (k, &c) in caps.iter().enumerate() {
        s.skills.insert(c, vec![0.1, 0.2 * k as f32, 0.3]);
    }
    run(&mut s, 60);
    // One grows old, one falls, and the others sail.
    let day = s.day;
    s.pm(caps[0]).born = day - 58.0 * YEAR;
    for &c in &caps[1..] {
        s.pm(c).born = day - 35.0 * YEAR;
    }
    while s.p(caps[1]).dead.is_none() {
        s.hurt(caps[1], 90.0, true);
    }
    // Wounded with nobody left to lead: home to recover, but not forgotten.
    let h = s.p(caps[3]).host.unwrap();
    for m in s.host(h).unwrap().members.clone() {
        s.leave_host(m);
    }
    while s.p(caps[3]).host.is_some() {
        // Seven in a hundred die of a wound like this. Not this one.
        s.rng = (1..).map(Rng::new).find(|r| !r.clone().chance(0.07)).unwrap();
        let was = s.p(caps[3]).health;
        s.pm(caps[3]).health = was.max(30.0);
        s.hurt(caps[3], 10.0, false);
        assert!(s.p(caps[3]).dead.is_none());
    }
    assert!(s.saga.waiting == [caps[3]] && s.call_up(caps[3], v).is_none());
    assert!(s.saga.roll.len() == 1 && s.saga.roll[0].end == End::Fell && s.saga.roll[0].name == s.p(caps[1]).full());
    let (go, stay) = s.retinue();
    assert!(go.contains(&caps[2]) && go.contains(&caps[3]) && stay.contains(&caps[0]));
    let old = s.p(caps[2]).clone();
    let kin = s.household(caps[2]);
    let seed = s.course(0);
    println!("next land {seed}");
    assert!(crate::isle::Shape::of(seed) != crate::isle::Shape::of(7));
    let mut n = s.set_sail(seed, Rivals::Contested, Some(caps[2]));
    // The leader stands there with a host, and is the same person.
    let h = n.hosts.iter().find(|h| h.realm == PLAYER).unwrap();
    let (id, l) = (h.id, h.captain);
    let p = n.p(l);
    assert!(p.full() == old.full() && p.traits == old.traits && (p.age(n.day) - 35.0).abs() < 0.1 && p.captain && h.size() == 11);
    assert!(n.skills[&l] == s.skills[&caps[2]] && p.log.len() >= old.log.len());
    assert!(p.spouse.is_some() == old.spouse.is_some_and(|x| kin.contains(&x)));
    if let Some(m) = p.spouse {
        assert!(n.p(m).spouse == Some(l) && n.p(m).home == p.home);
    }
    assert_eq!(n.household(l).len(), kin.len());
    // The other waits, is left alone by those who look for followers, and comes when called.
    assert!(n.saga.waiting.len() == go.len() - 1 && n.captains(PLAYER) == 1);
    let w = n.saga.waiting[0];
    let v = n.villages.iter().position(|v| v.realm == PLAYER).unwrap();
    n.muster(id, v, 500);
    assert!(n.p(w).host.is_none());
    assert!(decode(&encode(&n).unwrap()).unwrap().saga.waiting == n.saga.waiting);
    let c = n.call_up(w, v).unwrap();
    assert!(n.host(c).unwrap().captain == w && !n.saga.waiting.contains(&w));
    assert!(n.saga.isles.len() == 1 && n.saga.roll.iter().any(|l| l.end == End::Settled && l.name == s.p(caps[0]).full()));
    // The lords have had a head start, but a third of the land is free.
    assert!((2..5).any(|r| n.holdings(r) > 1) && n.holdings(0) * 3 >= n.villages.len());
    assert!(n.hosts.iter().filter(|h| h.realm > PLAYER).all(|h| n.skills.contains_key(&h.captain)));
    // Everybody lives where it says.
    run(&mut n, 300);
    assert!(n.live.iter().all(|&i| n.buildings[n.p(i).home as usize].folk.contains(&i)));
}

#[test]
fn one_voyage_after_another() {
    let mut g = Game::new(Sim::new(7, Rivals::Neighbourly));
    for k in 1..=4 {
        let mine = g.sim.villages.iter().position(|v| v.realm == PLAYER).unwrap();
        let h = g.sim.raise_captain(mine, PLAYER).unwrap();
        g.active = Some(h);
        let lead = g.sim.p(g.sim.host(h).unwrap().captain).full();
        run(&mut g.sim, 250);
        let now = crate::isle::Shape::of(g.sim.world.seed);
        g.sim.won = true;
        g.plan_voyage();
        // Everybody who can sail is counted, and no more than there is room for.
        let (go, stay) = g.sim.retinue();
        assert!(!go.is_empty() && go.len() <= voyage::BERTHS && stay.iter().all(|c| !go.contains(c)));
        let leads = g.voyage.unwrap().lead.map(|l| g.sim.p(l).full()).unwrap();
        assert!(leads == lead || g.sim.saga.roll.iter().any(|l| l.name == lead) || !go.iter().any(|&c| g.sim.p(c).full() == lead));
        g.sail();
        let s = &g.sim;
        println!("voyage {k}: {:?}, {leads} leads {} captains, roll {}, lords hold {:?}", crate::isle::Shape::of(s.world.seed), go.len(), s.saga.roll.len(), (2..5).map(|r| s.holdings(r)).collect::<Vec<_>>());
        assert!(s.saga.isles.len() == k && crate::isle::Shape::of(s.world.seed) != now && !s.won && g.voyage.is_none() && !g.won_seen);
        assert!(s.p(s.hosts.iter().find(|h| h.realm == PLAYER).unwrap().captain).full() == leads);
        assert!(s.saga.waiting.len() == go.len() - 1 && s.holdings(PLAYER) == 1 && s.holdings(0) * 3 >= s.villages.len());
    }
}

#[test]
fn peace_after_a_victory_holds() {
    let mut s = Sim::new(11, Rivals::Contested);
    run(&mut s, 240);
    let n = s.villages.len();
    for v in 0..n {
        if s.villages[v].realm == 0 || (s.villages[v].realm > PLAYER && s.holdings(PLAYER) * 3 < n * 2 && s.holdings(s.villages[v].realm) > 1) {
            s.villages[v].realm = PLAYER;
            s.villages[v].hearts = [0.0, 80.0, 0.0, 0.0, 0.0];
        }
    }
    assert!(!s.won);
    run(&mut s, 25);
    assert!(s.won && s.temper() == Rivals::Contested);
    s.make_peace();
    assert!(s.temper() == Rivals::Neighbourly && told(&s, "have made peace"));
    let mine: Vec<usize> = (0..n).filter(|&v| s.villages[v].realm == PLAYER).collect();
    run(&mut s, 5 * 240);
    assert!(mine.iter().all(|&v| s.villages[v].realm == PLAYER));
    assert!(s.lords.iter().all(|l| l.plans.is_empty()) && !told(&s, "means to march"));
}

#[test]
fn a_beaten_captain_stays_in_the_retinue() {
    let mut seen = 0;
    for seed in [3, 7, 11, 23] {
        let (mut s, a, b) = meeting_in(seed, Rivals::Neighbourly, Posture::Fierce, 9, 24);
        let cap = s.host(a).unwrap().captain;
        let v = s.p(cap).village as usize;
        s.order(a, Order::Attack(b));
        if !(0..200).any(|_| { run(&mut s, 1); s.host(a).is_none() }) || s.p(cap).dead.is_some() {
            continue;
        }
        seen += 1;
        assert_eq!(s.saga.waiting.iter().filter(|&&w| w == cap).count(), 1);
        s.pm(cap).health = 100.0;
        assert!(!s.fit_to_lead(cap) && s.ailment(cap).unwrap().contains("lost battle") && s.call_up(cap, v).is_none());
        let (go, stay) = s.retinue();
        assert!(go.contains(&cap) || stay.contains(&cap));
        // A save from when they were forgotten finds them again, and only them.
        s.saga.waiting.clear();
        let mut s = decode(&encode(&s).unwrap()).unwrap();
        assert_eq!(s.saga.waiting, [cap]);
        s.toil.beaten.values_mut().for_each(|d| *d -= 2.1);
        // Not before their wounds have healed as well.
        s.pm(cap).health = 30.0;
        run(&mut s, 21);
        assert!(!told(&s, "ready to lead again") && s.ailment(cap).unwrap().contains("wounds"));
        s.pm(cap).health = 100.0;
        run(&mut s, 21);
        assert!(told(&s, "ready to lead again") && s.ailment(cap).is_none());
    }
    assert!(seen > 0, "no captain lived to tell of it");
}

/// The map in the corner belongs to the land that is left, and is thrown away in the frame that still shows it.
/// Needs a graphics card, or a program that stands in for one.
#[test]
fn sailing_on_can_be_drawn() {
    let inst = crate::gfx::wgpu_instance();
    if inst.enumerate_adapters(wgpu::Backends::all()).is_empty() {
        return println!("no graphics card, nothing drawn");
    }
    let (mut gpu, _) = crate::gfx::Gpu::new(&inst, None);
    let mut g = Game::new(Sim::new(7, Rivals::Contested));
    g.sim.chart.isles[0].won = true;
    (g.size, g.mode, g.paused) = (vec2(1200.0, 800.0), Mode::Play, true);
    let ctx = egui::Context::default();
    crate::ui::setup(&ctx);
    for k in 0..8 {
        g.update(0.02);
        crate::app::prepare(&mut g, &mut gpu, 0.02);
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 800.0))), ..Default::default() };
        let out = ctx.run(input, |c| {
            crate::ui::draw(c, &mut g);
            match k {
                2 => g.plan_voyage(),
                // As the button does, but without touching the player's saves.
                5 => g.sail(),
                _ => {}
            }
        });
        let jobs = ctx.tessellate(out.shapes, 1.0);
        crate::app::prepare(&mut g, &mut gpu, 0.0);
        let sc = crate::app::picture(&mut g, (600, 400), 0.02);
        gpu.save_png(&sc, (1200, 800), Some((jobs, out.textures_delta, 1.0)), "");
    }
    assert!(g.sim.saga.isles.len() == 1 && g.voyage.is_none());
}
