//! The fog, and those who see through it.
use super::*;

/// A host of Macbeth far from anybody of ours, and a village of theirs.
fn stranger(s: &Sim) -> (u32, usize) {
    let h = s.hosts.iter().find(|h| h.realm == 2).unwrap();
    (h.id, s.villages.iter().position(|v| v.realm == 2).unwrap())
}

#[test]
fn hosts_are_only_seen_where_we_have_people() {
    let mut s = Sim::new(7, Rivals::Contested);
    let (h, _) = stranger(&s);
    let (home, ours) = (s.villages.iter().find(|v| v.realm == PLAYER).unwrap().c, s.hosts.iter().find(|h| h.realm == PLAYER).unwrap().id);
    let cap = s.host(h).unwrap().captain;
    assert!(s.unseen(PLAYER).contains(&h) && !s.unseen(PLAYER).contains(&ours) && s.out_of_sight(PLAYER, cap));
    assert!(s.doing(PLAYER, cap).contains("Nobody here knows"));
    // In our own land they are seen, but not where they are going.
    s.host_mut(h).unwrap().pos = home + vec2(40.0, 0.0);
    s.host_mut(h).unwrap().path = vec![home, home + vec2(30.0, 0.0)];
    run(&mut s, 1);
    assert!(!s.unseen(PLAYER).contains(&h) && s.watch.seen.iter().any(|g| g.host == h) && s.doing(PLAYER, cap).contains("who knows where"));
    // A host of ours sees them as well, anywhere.
    let far = (0..s.villages.len()).max_by(|&a, &b| (s.villages[a].c - home).length().total_cmp(&(s.villages[b].c - home).length())).unwrap();
    let far = s.villages[far].c;
    s.host_mut(h).unwrap().path.clear();
    s.host_mut(h).unwrap().pos = far;
    assert!(s.unseen(PLAYER).contains(&h));
    let was = s.host(ours).unwrap().pos;
    s.host_mut(ours).unwrap().pos = far + vec2(50.0, 0.0);
    assert!(!s.unseen(PLAYER).contains(&h));
    s.host_mut(ours).unwrap().pos = was;
    // It is remembered where they were last, though that is in our own land.
    run(&mut s, 10);
    let last = |s: &Sim| s.watch.seen.iter().find(|g| g.host == h).map(|g| g.pos);
    let p = last(&s).unwrap();
    assert!(s.unseen(PLAYER).contains(&h) && s.in_sight(PLAYER, p));
    // Until somebody goes there to look, or a day has gone by.
    let mut t = decode(&encode(&s).unwrap()).unwrap();
    t.host_mut(ours).unwrap().pos = p + vec2(5.0, 0.0);
    run(&mut t, 2);
    assert!(last(&t).is_none());
    s.host_mut(ours).unwrap().pos = p + vec2(60.0, 0.0);
    s.host_mut(ours).unwrap().path.clear();
    s.watch.seen.iter_mut().for_each(|g| g.day -= 1.1);
    run(&mut s, 2);
    assert!(last(&s).is_none());
    // Fights among others are not heard of.
    s.tell(What::Clash, far, None, &[2, 3], "Far away.".into());
    let told = |s: &Sim, r: u8| s.news(r).any(|e| e.text == "Far away.");
    assert!(!told(&s, PLAYER) && told(&s, 2) && told(&s, 3), "the wrong people heard of a fight");
    // No fog in peace, nor where the others are only neighbours.
    s.make_peace();
    assert!(s.unseen(PLAYER).is_empty() && Sim::new(7, Rivals::Neighbourly).unseen(PLAYER).is_empty());
}

#[test]
fn a_chase_ends_where_they_were_last_seen() {
    let mut s = Sim::new(7, Rivals::Contested);
    let (h, _) = stranger(&s);
    let ours = s.hosts.iter().find(|h| h.realm == PLAYER).unwrap().id;
    s.order(ours, Order::Attack(h));
    run(&mut s, 2);
    assert!(!matches!(s.host(ours).unwrap().order, Order::Attack(_)) && s.host(ours).unwrap().note.contains("Lost sight"));
}

#[test]
fn a_spy_walks_there_joins_a_host_and_comes_home() {
    let mut s = Sim::new(7, Rivals::Contested);
    let home = s.villages.iter().position(|v| v.realm == PLAYER).unwrap();
    let (h, v) = stranger(&s);
    s.villages[home].wares = 10.0;
    assert!(s.spymaster(v).is_err() && s.send_spy(v).is_none());
    s.villages[home].wares = 90.0;
    let id = s.send_spy(v).unwrap();
    assert!(s.villages[home].wares == 50.0 && s.spy(id).is_some() && s.doing(PLAYER, id).starts_with("On the road"));
    s.watch.spies[0].craft = 1.6; // better than anybody can be, and never found out: this is about the walking
    let there = (0..480).find(|_| {
        run(&mut s, 1);
        s.watch.spies[0].there
    });
    println!("there after {there:?} seconds");
    assert!(there.is_some_and(|t| t > 30) && told(&s, "has reached"));
    // Whoever is in that village is now in plain view.
    let c = s.villages[v].c;
    s.host_mut(h).unwrap().pos = c + vec2(8.0, 0.0);
    s.host_mut(h).unwrap().path.clear();
    assert!(!s.unseen(PLAYER).contains(&h) && s.within_reach(id).contains(&h) && !s.overheard(PLAYER, h));
    assert!(decode(&encode(&s).unwrap()).unwrap().watch.spies.len() == 1);
    // Along with the host, wherever it goes.
    s.post_spy(id, Post::Host(h));
    run(&mut s, 20);
    assert!(s.overheard(PLAYER, h) && told(&s, "has slipped in"));
    let to = s.villages[s.villages[v].near[0] as usize].c;
    s.host_mut(h).unwrap().food = 500.0;
    s.order(h, Order::Go(to));
    let mut lost = 0;
    for _ in 0..50 {
        run(&mut s, 1);
        lost += s.unseen(PLAYER).contains(&h) as u32;
    }
    assert!(lost == 0 && s.spy(id).is_some(), "out of sight for {lost} s");
    // A follower of nobody, and never named captain.
    s.muster(s.hosts.iter().find(|h| h.realm == PLAYER).unwrap().id, home, 500);
    assert!(s.p(id).host.is_none());
    s.post_spy(id, Post::Home);
    assert!((0..960).any(|_| {
        run(&mut s, 1);
        s.spy(id).is_none()
    }));
    assert!(s.p(id).dead.is_none() && told(&s, "safely home") && s.watch.veterans[&id] > 0.9);
}

#[test]
fn spies_are_found_out_sooner_or_later() {
    let mut s = Sim::new(7, Rivals::Contested);
    let home = s.villages.iter().position(|v| v.realm == PLAYER).unwrap();
    let (h, v) = stranger(&s);
    s.villages[home].wares = 100.0;
    let (a, b) = (s.send_spy(v).unwrap(), s.send_spy(v).unwrap());
    assert!(a != b && s.send_spy(v).is_none(), "only two at a time");
    // Nothing happens on the road.
    (0..50).for_each(|_| s.watch_day());
    assert!(s.watch.spies.len() == 2);
    let mut days = vec![];
    for post in [Post::Village(v as u16), Post::Host(h)] {
        let mut sum = 0;
        for _ in 0..200 {
            s.watch.spies = vec![watch::Spy { id: a, post, there: true, craft: 0.2 }];
            while s.watch.spies.len() == 1 && sum < 100_000 {
                s.watch_day();
                sum += 1;
            }
            s.pm(a).dead = None;
        }
        days.push(sum as f32 / 200.0);
    }
    println!("found out after {:.0} days in a village, {:.0} with a host", days[0], days[1]);
    assert!(days[0] > days[1] * 1.3 && days[1] > 10.0);
    // Peace brings them home.
    let mut s = Sim::new(7, Rivals::Contested);
    s.villages[home].wares = 100.0;
    s.send_spy(v).unwrap();
    s.make_peace();
    run(&mut s, 2);
    assert!(s.watch.spies.iter().all(|x| x.post == Post::Home));
}
