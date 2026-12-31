//! Walls, gates, the bell and sieges.
use super::*;

/// The player's first village, with walls all round and a host of Macbeth's sent against it.
pub fn walled(posture: Posture, size: usize) -> (Sim, usize, u32) {
    let mut s = Sim::new(7, Rivals::Neighbourly);
    let v = s.villages.iter().position(|v| v.realm == PLAYER).unwrap();
    s.set_guard(v, true);
    s.finish_wall(v);
    let (h, from) = s.hosts.iter().find(|h| h.realm == 2).map(|h| (h.id, s.p(h.captain).village as usize)).unwrap();
    let more = size - s.host(h).unwrap().size();
    s.muster(h, from, more);
    s.host_mut(h).unwrap().food = 900.0;
    s.host_mut(h).unwrap().posture = posture;
    s.order(h, Order::Village(v as u16, Deed::WinOver));
    // They have come most of the way already, but are not in sight yet. Much can change during a march across the land,
    // and how long that is differs from one kind of computer to another.
    let q = s.host_mut(h).unwrap();
    let mut left = 0.0;
    let k = (1..q.path.len()).find(|&k| { left += (q.path[k] - q.path[k - 1]).length(); left > 190.0 }).unwrap_or(q.path.len() - 1);
    q.path.truncate(k + 1);
    q.pos = q.path[k];
    q.trail.clear();
    let (at, all) = (q.pos, q.members.iter().copied().chain([q.captain]).collect::<Vec<_>>());
    for p in all {
        s.pm(p).pos = at;
    }
    (s, v, h)
}

#[test]
fn walls_leave_every_road_open() {
    for seed in [7, 23] {
        let mut s = Sim::new(seed, Rivals::None);
        for v in 0..s.villages.len() {
            let c = s.villages[v].c;
            s.set_guard(v, true);
            s.finish_wall(v);
            let w = s.town(v).wall.clone().unwrap();
            assert!(w.encloses(c) && w.whole());
            assert!(w.gates().count() >= 1, "no gate in {}", s.villages[v].name);
            let gaps = w.segs.iter().filter(|s| s.part == Part::Gap).count();
            assert!(gaps * 3 < w.segs.len() * 2, "{gaps} gaps in {}", s.villages[v].name);
            println!("{seed} {}: {} stretches, {} gates, {gaps} gaps", s.villages[v].name, w.segs.len(), w.gates().count());
            for &o in &s.villages[v].near.clone() {
                let to = s.villages[o as usize].c;
                let path = s.world.path(&mut s.search, c, to, false).expect("shut in");
                // And the way out is not through the stone.
                assert!(path.iter().all(|p| w.segs.iter().all(|g| g.part != Part::Wall || (g.mid() - *p).length() > 0.6)));
            }
        }
    }
}

#[test]
fn a_village_raises_its_own_walls() {
    let mut s = Sim::new(7, Rivals::None);
    let v = s.villages.iter().position(|v| v.realm == PLAYER).unwrap();
    s.set_guard(v, true);
    let mut days = 0;
    while !told(&s, "are finished") && days < 24 {
        run(&mut s, 240);
        days += 1;
    }
    println!("walls took {days} days; food {:.0}, wood {:.0}", s.villages[v].food, s.villages[v].wood);
    assert!((3..24).contains(&days));
    // The rest of life goes on, and the watch goes up.
    assert!(s.villages[v].food > 0.0);
    assert!((0..240).any(|_| {
        run(&mut s, 1);
        s.live.iter().any(|&p| s.p(p).task.kind == Kind::Guard)
    }));
    assert!(decode(&encode(&s).unwrap()).unwrap().town(v).shut());
    // There is no standing down any more, and a save where they had done so puts them back on watch.
    s.set_guard(v, false);
    assert!(s.town(v).guard);
    s.craft.towns[v].guard = false;
    let mut s = decode(&encode(&s).unwrap()).unwrap();
    run(&mut s, 1);
    assert!(s.town(v).guard && s.town(v).shut());
    // The walls serve whoever holds the village, and those without a lord too.
    for realm in [2, 0] {
        s.villages[v].realm = realm;
        s.villages[v].hearts[realm as usize] = 60.0;
        assert_eq!((s.town(v).shut(), s.holds_out(v)), (true, realm == 2));
    }
}

#[test]
fn walls_turn_away_everybody_but_the_fierce() {
    // However strong they are, as long as the village stands by its lord.
    for (posture, size) in [(Posture::Firm, 12), (Posture::Firm, 45), (Posture::Gentle, 14)] {
        let (mut s, v, h) = walled(posture, size);
        assert!(s.holds_out(v));
        assert_eq!(s.might(s.host(h).unwrap()) > s.guard_might(v), size == 45);
        assert!(until(&mut s, 900, "turned away"), "{posture:?} {size}");
        assert!(!s.town(v).wall.as_ref().unwrap().encloses(s.host(h).unwrap().pos));
        assert_eq!(told(&s, "The bell is ringing"), posture == Posture::Firm);
        assert!(!told(&s, "opens its gates") && !told(&s, "beating on"));
    }
    // A sullen one lets the gentle in.
    let (mut s, v, h) = walled(Posture::Gentle, 14);
    s.villages[v].hearts[PLAYER as usize] = 25.0;
    assert!((0..900).any(|_| {
        run(&mut s, 1);
        s.town(v).wall.as_ref().unwrap().encloses(s.host(h).unwrap().pos)
    }));
    assert!(!told(&s, "beating on"));
}

/// A village whose gates are shut, and a host of ours that wants to go from one side of it to the other.
fn gates_between(seed: u32, posture: Posture, shut: bool) -> (Sim, usize, u32, glam::Vec2) {
    let mut s = Sim::new(seed, Rivals::None);
    let h = s.hosts[0].id;
    let home = s.villages.iter().position(|v| v.realm == PLAYER).unwrap();
    for v in (0..s.villages.len()).filter(|&v| v != home) {
        let (near, c) = (s.villages[v].near.clone(), s.villages[v].c);
        for &a in &near {
            for &b in near.iter().filter(|b| **b != a) {
                let (a, b) = (s.villages[a as usize].c, s.villages[b as usize].c);
                let way = s.world.path(&mut s.search, a, b, false).unwrap();
                if way.iter().any(|p| (*p - c).length() < 8.0) {
                    s.villages[v].realm = 2;
                    s.set_guard(v, true);
                    if shut {
                        s.finish_wall(v);
                    }
                    // Where the way comes near the village, and where it is well past.
                    let i = way.iter().position(|p| (*p - c).length() < 80.0).unwrap();
                    let to = *way.iter().rev().find(|p| (**p - c).length() < 80.0).unwrap();
                    let host = s.host_mut(h).unwrap();
                    (host.pos, host.food, host.posture) = (way[i], 900.0, posture);
                    for p in s.host(h).unwrap().members.clone().into_iter().chain([s.host(h).unwrap().captain]) {
                        s.pm(p).pos = way[i];
                    }
                    return (s, v, h, to);
                }
            }
        }
    }
    panic!("no way through any village");
}

/// Marches them there. Whether the captain was ever inside the walls, and whether they got there.
fn march(s: &mut Sim, v: usize, h: u32, to: glam::Vec2) -> (bool, bool) {
    let mut inside = false;
    for _ in 0..400 {
        run(s, 1);
        let Some(x) = s.host(h) else { break };
        inside |= s.town(v).wall.as_ref().unwrap().deep(x.pos);
        if (x.pos - to).length() < 3.0 || x.path.is_empty() {
            break;
        }
    }
    (inside, s.host(h).is_some_and(|x| (x.pos - to).length() < 3.0))
}

#[test]
fn nobody_marches_through_shut_gates() {
    [7u32, 11, 23, 42].into_par_iter().for_each(|seed| {
        for posture in [Posture::Gentle, Posture::Firm, Posture::Fierce] {
            let (mut s, v, h, to) = gates_between(seed, posture, true);
            assert!(s.town(v).shut());
            s.order(h, Order::Go(to));
            assert_eq!(march(&mut s, v, h, to), (false, true), "land {seed}, {posture:?}");
            assert!(!told(&s, "beating on"));
        }
        // With the wall unfinished, and at home, the way goes straight through.
        let (mut s, v, h, to) = gates_between(seed, Posture::Firm, true);
        let wall = s.town(v).wall.as_ref().unwrap().segs.len() / 2;
        s.craft.towns[v].wall.as_mut().unwrap().segs[wall].built = 0.5;
        s.order(h, Order::Go(to));
        assert_eq!(march(&mut s, v, h, to), (true, true), "land {seed}");
        let (mut s, v, h, to) = gates_between(seed, Posture::Firm, true);
        s.villages[v].realm = PLAYER;
        s.order(h, Order::Go(to));
        assert_eq!(march(&mut s, v, h, to), (true, true), "land {seed}");
        // The walls are finished when they are already on the way.
        let (mut s, v, h, to) = gates_between(seed, Posture::Firm, false);
        s.order(h, Order::Go(to));
        run(&mut s, 3);
        s.finish_wall(v);
        assert_eq!(march(&mut s, v, h, to), (false, true), "land {seed}");
    });
}

#[test]
fn a_host_stops_where_there_is_no_way_round_shut_gates() {
    // A wall far too wide to walk round stands in for a village between the sea and the hills.
    let (mut s, v, h, to) = gates_between(7, Posture::Firm, true);
    let from = s.host(h).unwrap().pos;
    s.order(h, Order::Go(to));
    let c = s.villages[v].c;
    assert!(!s.host(h).unwrap().path.is_empty());
    let across = (to - from).normalize().perp();
    for g in &mut s.craft.towns[v].wall.as_mut().unwrap().segs {
        for p in [&mut g.a, &mut g.b] {
            *p += across * (*p - c).dot(across).signum() * 1500.0;
        }
    }
    run(&mut s, 2);
    let x = s.host(h).unwrap();
    assert!(x.path.is_empty() && x.order == Order::Hold && x.note.starts_with("There is no way round"), "{}", x.note);
    assert!(told(&s, "can go no further"));
    // Asked again, the answer is the same; and it is still possible to go against the village itself.
    assert!(!s.order(h, Order::Go(to)) && s.host(h).unwrap().path.is_empty());
    assert!(s.order(h, Order::Village(v as u16, Deed::WinOver)));
    assert!(!s.host(h).unwrap().path.is_empty());
}

#[test]
fn the_bell_brings_everybody_in_before_the_first_blow() {
    [7u32, 11, 23, 42].into_par_iter().for_each(|seed| {
        let mut s = Sim::new(seed, Rivals::Neighbourly);
        let v = s.villages.iter().position(|v| v.realm == PLAYER).unwrap();
        // In the middle of a working day, with people out in the fields.
        run(&mut s, 60);
        s.set_guard(v, true);
        s.finish_wall(v);
        let h = s.hosts.iter().find(|h| h.realm == 2).map(|h| h.id).unwrap();
        let (c, near) = (s.villages[v].c, s.villages[v].near[0] as usize);
        let way = s.world.path(&mut s.search, c, s.villages[near].c, false).unwrap();
        let at = *way.iter().find(|p| (**p - c).length() > 118.0).unwrap_or(way.last().unwrap());
        for p in s.host(h).unwrap().members.clone().into_iter().chain([s.host(h).unwrap().captain]) {
            s.pm(p).pos = at;
        }
        let x = s.host_mut(h).unwrap();
        (x.pos, x.food) = (at, 900.0);
        // Nobody minds a gentle one.
        x.posture = Posture::Gentle;
        s.order(h, Order::Village(v as u16, Deed::WinOver));
        run(&mut s, 2);
        assert!(s.alarm(v).is_none());
        s.host_mut(h).unwrap().posture = Posture::Fierce;
        run(&mut s, 2);
        assert!(s.alarm(v).is_some() && told(&s, "The bell is ringing"), "land {seed}");
        let out = |s: &Sim| {
            let w = s.town(v).wall.as_ref().unwrap();
            s.villages[v].folk.iter().filter(|&&p| { let p = s.p(p); !p.inside && p.host.is_none() && !p.afloat && p.carry != Item::Cart && !w.encloses(p.pos) }).count()
        };
        let was = out(&s);
        assert!(until(&mut s, 200, "beating on"), "land {seed}");
        let up = s.villages[v].folk.iter().filter(|&&p| s.p(p).task.kind == Kind::Guard && s.p(p).task.doing).count();
        println!("land {seed}: {was} outside when the bell rang, {} at the first blow, {up} on the gate", out(&s));
        assert!(out(&s) * 4 <= was.max(4) && up >= 5, "land {seed}");
        // The small are indoors, and within the wall.
        let w = s.town(v).wall.clone().unwrap();
        let kids: Vec<_> = s.villages[v].folk.iter().copied().filter(|&p| s.p(p).age(s.day) < 14.0 && s.p(p).host.is_none()).collect();
        let safe = kids.iter().filter(|&&p| s.p(p).inside && w.encloses(s.p(p).pos)).count();
        assert!(safe * 10 >= kids.len() * 8, "land {seed}: {safe} of {}", kids.len());
        // The host is gone: back to work.
        s.host_mut(h).unwrap().posture = Posture::Gentle;
        s.order(h, Order::Hold);
        run(&mut s, 25);
        assert!(s.alarm(v).is_none() && told(&s, "The danger is over"));
        assert!(!s.villages[v].folk.iter().any(|&p| matches!(s.p(p).task.kind, Kind::Shelter | Kind::Ready) && s.p(p).task.doing), "land {seed}");
    });
}

#[test]
fn a_host_too_small_for_the_walls_gives_up() {
    let (mut s, v, h) = walled(Posture::Fierce, 16);
    assert!(s.storm(v) > 16.0);
    assert!(until(&mut s, 900, "beating on"));
    assert!(until(&mut s, 240, "given up the attack"));
    let left = s.host(h).unwrap();
    assert!(left.size() >= 5 && !left.besieging() && s.villages[v].realm == PLAYER);
    assert!(s.town(v).wall.as_ref().unwrap().gate > 0.0);
    // They go home, and do not come straight back.
    run(&mut s, 60);
    assert!(s.alarm(v).is_none());
}

#[test]
fn the_fierce_must_break_the_gates_under_fire() {
    let (mut s, v, h) = walled(Posture::Fierce, 30);
    assert!(until(&mut s, 900, "beating on"));
    let was = s.host(h).unwrap().size();
    let mut flew = 0;
    for _ in 0..240 * 20 {
        s.tick();
        flew = flew.max(s.craft.shots.len());
        if told(&s, "given way") {
            break;
        }
    }
    println!("{was} came, {} left when the gates gave way", s.host(h).map_or(0, |h| h.size()));
    assert!(flew > 0 && told(&s, "given way"));
    assert!(until(&mut s, 60, "taken up arms"));
    assert!(s.town(v).wall.as_ref().unwrap().gate <= 0.0);
}

#[test]
fn walls_rise_faster_under_a_captain() {
    let days = |stay: bool, works: f32| {
        // Over a few lands, since it also matters what else people have to do.
        let each: Vec<(f32, f32)> = [3, 7, 11, 23, 42].into_par_iter().map(|seed| {
        let mut s = Sim::new(seed, Rivals::None);
        let v = s.villages.iter().position(|v| v.realm == PLAYER).unwrap();
        let (h, c) = (s.hosts[0].id, s.hosts[0].captain);
        s.skills.insert(c, vec![0.0, 0.0, 0.0, works]);
        s.host_mut(h).unwrap().food = 500.0;
        if !stay {
            // In the next village, so that the same people are at home.
            let away = s.villages[s.villages[v].near[0] as usize].c;
            s.host_mut(h).unwrap().pos = away;
            for p in s.host(h).unwrap().members.clone().into_iter().chain([c]) {
                s.pm(p).pos = away;
            }
        }
        s.set_guard(v, true);
        let faster = s.oversight(v);
        assert!((faster - if stay { 1.25 + 0.75 * works } else { 1.0 }).abs() < 0.01, "{faster}");
        run(&mut s, 3 * 240);
        println!("captain {stay}, skill {works}: {:.0} % after three days, learned {:.2}", s.town(v).walls() * 100.0, s.knack(c, Knack::Works));
        (s.town(v).wall.as_ref().unwrap().share(), s.knack(c, Knack::Works))
        }).collect();
        each.into_iter().fold((0.0, 0.0), |a, b| (a.0 + b.0 / 5.0, a.1 + b.1 / 5.0))
    };
    let (none, new, old) = (days(false, 0.0), days(true, 0.0), days(true, 0.9));
    println!("walls after three days: {:.2} alone, {:.2} with a beginner, {:.2} with a builder", none.0, new.0, old.0);
    // A beginner's help is easily lost among everything else that goes on in three days.
    assert!(old.0 > none.0 * 1.1 && old.0 > new.0 && new.1 > 0.1);
}

#[test]
fn gates_open_to_a_firm_host_that_is_plainly_stronger() {
    let (mut s, v, h) = walled(Posture::Firm, 20);
    for p in s.host(h).unwrap().members.clone() {
        s.set_gear(p, Some(Make::Swords));
    }
    // Most of the village is away.
    for p in s.villages[v].folk.clone().into_iter().skip(12) {
        s.pm(p).born = s.day - 5.0 * YEAR;
    }
    s.villages[v].hearts[PLAYER as usize] = 25.0;
    assert!(s.might(s.host(h).unwrap()) > s.guard_might(v));
    assert!((0..900).any(|_| {
        run(&mut s, 1);
        s.host(h).is_some_and(|h| s.town(v).wall.as_ref().unwrap().encloses(h.pos))
    }));
    assert!(!told(&s, "turned away") && !told(&s, "beating on"));
    // No false alarm: they are told who is let in, once.
    assert!(!told(&s, "The bell is ringing") && !told(&s, "The danger is over"));
    assert_eq!(s.events.iter().filter(|e| e.text.contains("opens its gates")).count(), 1);
}

#[test]
fn a_walled_village_puts_up_with_gentle_guests_only() {
    for posture in [Posture::Gentle, Posture::Firm] {
        // They were resting on the green when the wall was finished.
        let (mut s, v, h) = walled(posture, 12);
        let c = s.villages[v].c;
        // The village's own host is elsewhere, or this would be a matter between the two.
        let away = s.villages[(0..s.villages.len()).max_by(|&a, &b| (s.villages[a].c - c).length().total_cmp(&(s.villages[b].c - c).length())).unwrap()].c;
        for o in s.hosts.iter_mut().filter(|o| o.realm == PLAYER) {
            (o.pos, o.food) = (away, 900.0);
        }
        s.host_mut(h).unwrap().path.clear();
        s.host_mut(h).unwrap().order = Order::Hold;
        s.host_mut(h).unwrap().think = 900.0;
        s.host_mut(h).unwrap().pos = c + vec2(4.5, 0.0);
        for p in s.host(h).unwrap().members.clone().into_iter().chain([s.host(h).unwrap().captain]) {
            s.pm(p).pos = c + vec2(5.0, 1.0);
        }
        let armed = |s: &Sim| s.hosts.iter().any(|m| m.militia == Some(v as u16));
        run(&mut s, 50);
        let firm = posture == Posture::Firm;
        assert_eq!(told(&s, "to leave."), firm);
        assert!(!armed(&s) && s.host(h).unwrap().note.contains("wants us gone") == firm);
        if !firm {
            run(&mut s, 50);
            assert!(!armed(&s));
            continue;
        }
        // Laying the threats aside is enough, and starts the clock anew.
        s.obey(2, Command::Bearing(h, Posture::Gentle));
        run(&mut s, 20);
        assert!(s.host(h).unwrap().note.is_empty());
        s.obey(2, Command::Bearing(h, Posture::Firm));
        run(&mut s, 50);
        assert!(!armed(&s));
        // Pressing them gets an answer, but no more time.
        s.order(h, Order::Village(v as u16, Deed::WinOver));
        assert!((0..30).any(|_| {
            run(&mut s, 1);
            armed(&s)
        }), "nobody took up arms");
        assert!(told(&s, "have taken up arms"));
    }
}

/// How long it takes to wall a village in, with everybody else at their usual work.
#[test]
fn days_to_wall_in() {
    let l: Vec<(usize, f32, usize)> = [(7u32, 0usize), (7, 5), (23, 3), (42, 2)].into_par_iter().map(|(seed, v)| {
        let mut s = Sim::new(seed, Rivals::None);
        let from = s.day;
        s.set_guard(v, true);
        while !s.town(v).walled() && s.day < from + 14.0 {
            run(&mut s, 5);
        }
        (s.town(v).wall.as_ref().unwrap().segs.len(), s.day - from, s.world.trees.iter().filter(|t| t.stump && t.t < 1e9 && (t.p - s.villages[v].c).length() < 115.0).count())
    }).collect();
    println!("stretches, days and stumps: {l:?}");
    assert!(l.iter().all(|l| l.1 < 10.0), "{l:?}");
}

/// Woodcutters are seen at work whether the village needs timber or not, and poles come from trees.
#[test]
fn people_are_seen_chopping_wood() {
    let mut s = Sim::new(7, Rivals::None);
    let v = 0;
    s.set_guard(v, true);
    let (mut chop, mut split, mut fell, mut hauled) = (0, 0, 0, 0);
    for k in 0..400 {
        // First with an empty store, then with a full one.
        s.villages[v].wood = if k < 200 { 20.0 } else { 190.0 };
        run(&mut s, 1);
        let at = |kind: Kind| s.villages[v].folk.iter().filter(|&&p| s.p(p).task.kind == kind && s.p(p).task.doing).count();
        chop += at(Kind::Chop);
        split += at(Kind::Split);
        fell += at(Kind::Fell);
        hauled += s.villages[v].folk.iter().filter(|&&p| s.p(p).carry == Item::Poles).count();
        for &p in s.villages[v].folk.iter().filter(|&&p| s.p(p).task.kind == Kind::Fell && s.p(p).task.doing) {
            let t = &s.world.trees[s.p(p).task.r as usize];
            assert!((t.p - s.p(p).pos).length() < 4.0, "nowhere near the tree");
        }
    }
    println!("seconds spent felling {chop}, splitting {split}, felling for poles {fell}, carrying poles {hauled}");
    assert!(chop > 20 && split > 20 && fell > 20 && hauled > 20);
    // A save from the middle of it opens again.
    assert!(decode(&encode(&s).unwrap()).is_ok());
}
