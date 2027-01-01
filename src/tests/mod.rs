//! Tests that play whole lands. What several of them need is here.
mod bands;
mod captains;
mod commands;
mod food;
mod graves;
mod homes;
mod hosts;
mod land;
mod rivals;
mod saves;
mod shops;
mod smiths;
mod spies;
mod voyages;
mod walls;

use super::*;
use rayon::prelude::*;

/// Put a rival host in the player's first village, and let them sort it out.
fn meeting(rivals: Rivals, posture: Posture, ours: usize, theirs: usize) -> (Sim, u32, u32) {
    meeting_in(7, rivals, posture, ours, theirs)
}

fn meeting_in(seed: u32, rivals: Rivals, posture: Posture, ours: usize, theirs: usize) -> (Sim, u32, u32) {
    let mut s = Sim::new(seed, rivals);
    let home = s.villages.iter().position(|v| v.realm == PLAYER).unwrap();
    let c = s.villages[home].c;
    let a = s.hosts.iter().find(|h| h.realm == PLAYER).unwrap().id;
    let (b, from) = s.hosts.iter().find(|h| h.realm != PLAYER).map(|h| (h.id, s.p(h.captain).village as usize)).unwrap();
    for (h, v, n) in [(a, home, ours), (b, from, theirs)] {
        while s.host(h).unwrap().size() > n {
            let m = *s.host(h).unwrap().members.last().unwrap();
            s.leave_host(m);
        }
        let more = n - s.host(h).unwrap().size();
        s.muster(h, v, more);
        assert_eq!(s.host(h).unwrap().size(), n);
    }
    s.host_mut(a).unwrap().posture = posture;
    let h = s.host_mut(b).unwrap();
    (h.pos, h.think, h.path) = (c + vec2(4.0, 2.0), 900.0, vec![]);
    for p in h.members.clone().into_iter().chain([h.captain]) {
        s.pm(p).pos = c + vec2(8.0, 3.0);
    }
    (s, a, b)
}

const SAGA: usize = 4 + 2 + 3 + 2 + 2 + 2 + 1; // bytes of an empty one, of an empty market, of an empty watch, of who plays, of who has to rest of who has lost and of who follows whom

/// How many bytes the workshops and what came from them take, at the end of a save.
fn shops(s: &Sim) -> usize {
    postcard::to_stdvec(&s.shops).unwrap().len()
}

fn run(s: &mut Sim, seconds: usize) {
    for _ in 0..seconds * 20 {
        s.tick();
    }
}

fn told(s: &Sim, w: &str) -> bool {
    s.news(PLAYER).any(|e| e.text.contains(w))
}

fn until(s: &mut Sim, seconds: usize, w: &str) -> bool {
    (0..seconds).any(|_| {
        run(s, 1);
        told(s, w)
    })
}
