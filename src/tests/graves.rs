//! Burial grounds, and the stones that stand there.
use super::*;

fn outside(s: &Sim, v: usize, g: Vec2) -> bool {
    let vil = &s.villages[v];
    let houses = vil.buildings.iter().map(|&b| &s.buildings[b as usize]);
    (g - vil.c).length() > 20.0 && !s.world.is_water(g) && houses.into_iter().all(|b| (b.p - g).length() > b.kind.half().min_element())
}
fn apart(l: &[(Vec2, Pid)]) -> bool {
    l.iter().enumerate().all(|(i, a)| l[..i].iter().all(|b| (a.0 - b.0).length() > 0.5))
}

#[test]
fn the_dead_are_buried_on_the_outskirts() {
    let lands: Vec<(usize, usize, f32)> = (1u32..=16).into_par_iter().map(|seed| {
        let mut s = Sim::new(seed, Rivals::None);
        let (mut own, mut far) = (0, 0.0f32);
        for v in 0..s.villages.len() {
            // Some have finished their wall before anybody dies.
            if v % 2 == 0 {
                s.set_guard(v, true);
                s.finish_wall(v);
            }
            let c = s.villages[v].c;
            own += usize::from(s.villages[v].yard == c);
            for p in s.villages[v].folk.clone().into_iter().take(45) {
                s.die(p, "of a fever", End::Died);
                let g = s.p(p).pos;
                assert!(outside(&s, v, g), "land {seed}: a grave {:.0} m from the green of {}", (g - c).length(), s.villages[v].name);
                assert!(s.world.connected(c, g) && s.world.walkable(g));
                far = far.max((g - c).length());
            }
            assert!(apart(&s.villages[v].graves));
            // A wall raised later leaves the graves alone.
            s.set_guard(v, true);
            s.finish_wall(v);
            let w = s.town(v).wall.as_ref().unwrap();
            let near = s.villages[v].graves.iter().take(35).flat_map(|g| w.segs.iter().filter(|s| s.part != Part::Gap).map(move |s| (s.mid() - g.0).length())).fold(f32::MAX, f32::min);
            assert!(near > 1.5, "land {seed}: the wall of {} is {near:.1} m from a grave", s.villages[v].name);
        }
        (s.villages.len(), own, far)
    }).collect();
    println!("{} villages, {} had to look for a place, the farthest grave is {:.0} m out", lands.iter().map(|l| l.0).sum::<usize>(), lands.iter().map(|l| l.1).sum::<usize>(), lands.iter().map(|l| l.2).fold(0.0, f32::max));
    assert!(lands.iter().any(|l| l.1 > 0));
}

#[test]
fn graves_on_the_green_are_moved_when_an_old_save_is_opened() {
    let mut s = Sim::new(7, Rivals::None);
    let v = s.villages.iter().position(|v| v.yard == v.c).unwrap();
    let c = s.villages[v].c;
    let dead: Vec<Pid> = s.villages[v].folk.iter().copied().take(40).collect();
    for &p in &dead {
        s.die(p, "of a fever", End::Died);
    }
    // As it was: on the green, and the last ones on top of the first.
    s.villages[v].yard = c;
    s.villages[v].graves = dead.iter().enumerate().map(|(n, &p)| (c + vec2((n % 7) as f32 * 1.5 - 4.5, ((n / 7) % 5) as f32 * 1.9 - 3.6), p)).collect();
    let t = decode(&encode(&s).unwrap()).unwrap();
    let g = &t.villages[v].graves;
    assert_eq!(g.iter().map(|g| g.1).collect::<Vec<_>>(), dead);
    assert!(apart(g) && g.iter().all(|&(p, id)| outside(&t, v, p) && t.p(id).pos == p));
    // Once is enough.
    assert_eq!(decode(&encode(&t).unwrap()).unwrap().villages[v].graves, *g);
}

#[test]
fn a_gravestone_tells_who_lies_there() {
    let mut s = Sim::new(7, Rivals::None);
    let v = s.villages.iter().position(|v| v.realm == PLAYER).unwrap();
    let dead: Vec<Pid> = s.villages[v].folk.iter().copied().filter(|&p| s.p(p).host.is_none()).take(9).collect();
    for &p in &dead {
        s.die(p, "of a fever", End::Died);
    }
    // Nobody else about, who could be clicked instead.
    for p in s.live.clone() {
        s.pm(p).inside = true;
    }
    s.wild.animals.clear();
    let mut g = Game::new(s);
    (g.size, g.paused) = (vec2(1920.0, 1080.0), true);
    g.goal.at = g.sim.villages[v].graves[4].0;
    (g.goal.dist, g.goal.tilt) = (22.0, 0.9);
    g.cam = g.goal.clone();
    g.update(0.02);
    for &p in &dead {
        let at = g.project(g.on_ground(g.sim.p(p).pos) + glam::Vec3::Y * 0.3).unwrap();
        assert!(g.pick(at) == Sel::Person(p));
        assert!(g.sim.doing(g.me, p).starts_with("Buried in"));
    }
    let beside = g.project(g.on_ground(g.goal.at + vec2(0.0, 14.0))).unwrap();
    assert!(!dead.iter().any(|&p| g.pick(beside) == Sel::Person(p)));
}

#[test]
fn the_dead_get_a_place_even_if_it_is_among_the_sheep() {
    let mut s = Sim::new(7, Rivals::None);
    let v = s.villages.iter().position(|v| v.realm == PLAYER).unwrap();
    let dead: Vec<Pid> = s.villages[v].folk.iter().copied().take(45).collect();
    s.die(dead[0], "of a fever", End::Died);
    let yard = s.villages[v].yard;
    // The only other open ground is the pasture.
    let p = s.villages[v].pasture;
    for z in 0..crate::world::N {
        for x in 0..crate::world::N {
            let (q, i) = (vec2(x as f32 + 0.5, z as f32 + 0.5), crate::world::idx(x, z));
            if s.world.occ[i] == 0 && (q - p).length() > 13.0 {
                s.world.occ[i] = crate::world::OCC_GREEN;
            }
        }
    }
    for &d in &dead[1..] {
        s.die(d, "of a fever", End::Died);
    }
    assert!((yard - p).length() > 15.0 && (s.villages[v].yard - p).length() < 15.0);
    assert!(apart(&s.villages[v].graves));
}
