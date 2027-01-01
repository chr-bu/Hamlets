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
mod spoils;
mod voyages;
mod walls;

use super::*;
use rayon::prelude::*;

/// A land as it is on the first day. It is made once, and copied for everybody else who asks for the same one.
fn land(seed: u32, rivals: Rivals) -> Sim {
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex, OnceLock};
    type Kept = Arc<OnceLock<Vec<u8>>>;
    static MADE: Mutex<Option<HashMap<(u32, u8), Kept>>> = Mutex::new(None);
    let kept = MADE.lock().unwrap().get_or_insert_default().entry((seed, rivals as u8)).or_default().clone();
    decode(kept.get_or_init(|| encode(&Sim::new(seed, rivals)).unwrap())).unwrap()
}

/// Put a rival host in the player's first village, and let them sort it out.
fn meeting(rivals: Rivals, posture: Posture, ours: usize, theirs: usize) -> (Sim, u32, u32) {
    meeting_in(7, rivals, posture, ours, theirs)
}

fn meeting_in(seed: u32, rivals: Rivals, posture: Posture, ours: usize, theirs: usize) -> (Sim, u32, u32) {
    let mut s = land(seed, rivals);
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

/// How many bytes the workshops, what came from them and what was dropped in battle take, at the end of a save.
fn shops(s: &Sim) -> usize {
    postcard::to_stdvec(&s.shops).unwrap().len() + postcard::to_stdvec(&s.spoils).unwrap().len()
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

#[test]
fn a_copied_land_plays_like_a_new_one() {
    let (mut a, mut b) = (Sim::new(7, Rivals::Contested), land(7, Rivals::Contested));
    (0..600).for_each(|_| a.tick());
    (0..600).for_each(|_| b.tick());
    let same = |f: fn(&Sim) -> Vec<u32>| f(&a) == f(&b);
    assert!(same(|s| s.villages.iter().map(|v| v.food.to_bits()).collect()) && same(|s| s.people.iter().map(|p| p.pos.x.to_bits()).collect()));
}
