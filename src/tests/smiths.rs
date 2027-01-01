//! Who carries what, and what it costs a village to make it.
use super::*;

fn ours(s: &Sim) -> (usize, u32) {
    (s.villages.iter().position(|v| v.realm == PLAYER).unwrap(), s.hosts.iter().find(|h| h.realm == PLAYER).unwrap().id)
}

#[test]
fn no_more_than_half_a_host_carries_bows() {
    let mut s = Sim::new(7, Rivals::None);
    let (v, h) = ours(&s);
    s.craft.towns[v].stock = vec![0, 40, 0, 0];
    (0..40).for_each(|_| s.arm(h, v));
    let (bows, n) = (|s: &Sim| s.armed(s.host(h).unwrap(), Make::Bows), s.host(h).unwrap().size());
    assert!(bows(&s) == n / 2 && s.town(v).has(Make::Bows) as usize == 40 - n / 2);
    // The others take swords when there are any.
    s.craft.towns[v].add(Make::Swords, 40);
    (0..40).for_each(|_| s.arm(h, v));
    assert!(bows(&s) == n / 2 && s.armed(s.host(h).unwrap(), Make::Swords) == n - n / 2);
    // Hosts from before there was a limit: the worst archers hand in their bows, for a sword or for nothing.
    for swords in [0, 40] {
        let all: Vec<Pid> = s.host(h).unwrap().members.iter().copied().chain([s.host(h).unwrap().captain]).collect();
        all.iter().for_each(|&p| s.set_gear(p, Some(Make::Bows)));
        s.skills.insert(all[0], vec![0.0, 0.0, 0.0, 0.0, 0.0, 0.5]);
        s.craft.towns[v].stock = vec![0, 0, swords, 0];
        (0..40).for_each(|_| s.arm(h, v));
        assert!(bows(&s) == n / 2 && s.gear(all[0]) == Some(Make::Bows));
        assert!(s.armed(s.host(h).unwrap(), Make::Swords) == if swords > 0 { n - n / 2 } else { 0 });
    }
}

#[test]
fn people_who_defend_their_home_are_not_all_archers_either() {
    let (mut s, a, _) = meeting(Rivals::Neighbourly, Posture::Fierce, 40, 6);
    let v = s.villages.iter().position(|v| v.realm == 2).unwrap();
    s.craft.towns[v].stock = vec![0, 40, 0, 0];
    s.host_mut(a).unwrap().food = 500.0;
    s.order(a, Order::Village(v as u16, Deed::WinOver));
    let mut most = (0, 0);
    for _ in 0..1200 * 20 {
        s.tick();
        if let Some(h) = s.hosts.iter().find(|h| h.militia == Some(v as u16)) {
            most = (s.armed(h, Make::Bows), h.size());
            break;
        }
    }
    println!("{} of {} with bows", most.0, most.1);
    assert!(most.0 > 0 && most.0 * 2 <= most.1);
}

#[test]
fn the_smith_keeps_the_village_in_tools() {
    let mut s = Sim::new(7, Rivals::None);
    let (v, _) = ours(&s);
    // Two smiths, whoever has gone off with a host.
    for p in s.villages[v].folk.clone() {
        if s.p(p).job == Job::Smith {
            s.set_job(p, Job::Farmer);
        }
    }
    let two: Vec<Pid> = s.villages[v].folk.iter().copied().filter(|&p| s.p(p).job == Job::Farmer && s.p(p).host.is_none() && s.p(p).age(s.day) < 50.0).take(2).collect();
    two.iter().for_each(|&p| s.set_job(p, Job::Smith));
    for m in [Make::Ploughs, Make::Tools] {
        assert!(s.town(v).has(m) == s.needed(v, m) && s.needed(v, m) >= 3);
        let n = s.town(v).has(m) as i32;
        s.craft.towns[v].add(m, -n);
    }
    let (worse, slower) = (s.harvest(v), s.handy(v));
    for _ in 0..10 {
        run(&mut s, 240);
    }
    let share = |s: &Sim, m| s.town(v).has(m) as f32 / s.needed(v, m) as f32;
    println!("after ten days {:.2} of the ploughs, {:.2} of the tools", share(&s, Make::Ploughs), share(&s, Make::Tools));
    assert!(share(&s, Make::Ploughs) > 0.6 && share(&s, Make::Tools) > 0.6);
    assert!(s.harvest(v) > worse + 0.15 && s.handy(v) > slower + 0.12);
}

/// Two years of the same land twice: at peace, and with every smith at bows that are carried off as soon as they are made.
#[test]
fn weapons_cost_a_village_dearly() {
    let years = |arms: bool| {
        let mut s = Sim::new(7, Rivals::None);
        let n = s.villages.len() as f32;
        let was = s.live.len() as f32;
        let (mut sum, mut made) = ([0.0f32; 4], 0);
        for _ in 0..16 {
            for v in 0..s.villages.len() {
                s.craft.towns[v].order = Some(Make::Bows).filter(|_| arms);
            }
            for _ in 0..24 {
                run(&mut s, 10);
                for v in 0..s.villages.len() {
                    let b = s.town(v).has(Make::Bows) as i32;
                    made += b;
                    s.craft.towns[v].add(Make::Bows, -b);
                }
            }
            for (v, l) in s.villages.iter().enumerate() {
                for (a, b) in sum.iter_mut().zip([l.food / l.folk.len() as f32, l.wood, l.wares, s.harvest(v)]) {
                    *a += b / 16.0 / n;
                }
            }
        }
        println!("at arms {arms}: food for {:.2} days, timber {:.0}, wares {:.0}, harvest {:.2}, people x {:.2}, {made} bows", sum[0], sum[1], sum[2], sum[3], s.live.len() as f32 / was);
        sum
    };
    let (peace, arms) = std::thread::scope(|t| {
        let other = t.spawn(|| years(true));
        (years(false), other.join().unwrap())
    });
    assert!(arms[0] < peace[0] * 0.92 && arms[1] < peace[1] * 0.92 && arms[2] < peace[2] * 0.7 && arms[3] < peace[3] - 0.06);
    assert!(arms[0] > 1.5, "they should be poorer, but not starve");
}
