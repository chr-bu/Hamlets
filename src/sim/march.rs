//! Sending hosts about: what they are busy with, which way they take, and what bars it.
use super::hosts::TOWN;
use super::*;
use serde::{Deserializer, Serializer};

/// What a host is busy with, besides what it was told to do. It can only be one thing at a time.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum State {
    /// At rest, or on the road.
    #[default]
    Free,
    /// Stopped in a village where a rival host rests, on the way to do this.
    Barred(Order),
    /// Eyeing a rival host in the same village for so many seconds, and what to take up again afterwards.
    Facing { foe: u32, secs: f32, then: Option<Order> },
    /// Beating on a village's gates, and how many they were when they began.
    Siege { came: usize },
    Fighting,
    /// Has backed down, and is let past on the way home.
    Yielding,
}

impl State {
    /// What is left of it when a new order comes.
    fn after(self, o: Order) -> State {
        match (self, o) {
            // A fight or a siege goes on as long as there is somebody to attack.
            (State::Fighting | State::Siege { .. }, Order::Attack(_)) => self,
            (State::Facing { foe, secs, .. }, Order::Hold) => State::Facing { foe, secs, then: None },
            // Whoever left a fight is let past.
            (State::Fighting, _) => State::Yielding,
            _ => State::Free,
        }
    }
    /// The order that waits until the way is clear.
    pub fn then(self) -> Option<Order> {
        match self {
            State::Barred(o) => Some(o),
            State::Facing { then, .. } => then,
            _ => None,
        }
    }
    // A save only says whether there is a fight. The rest shows itself within a second.
    pub(super) fn save<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_bool(*self == State::Fighting)
    }
    pub(super) fn load<'a, D: Deserializer<'a>>(d: D) -> Result<State, D::Error> {
        Ok(if bool::deserialize(d)? { State::Fighting } else { State::Free })
    }
}

/// How far a parting blow reaches, in metres.
const REACH: f32 = 3.0;
/// For how many ticks those who let somebody go leave everybody in peace.
const LET_GO: u64 = 1_200;

impl Host {
    pub fn fighting(&self) -> bool {
        self.state == State::Fighting
    }
    pub fn besieging(&self) -> bool {
        matches!(self.state, State::Siege { .. })
    }
    /// The rival host it faces, and for how long it has.
    pub fn facing(&self) -> Option<(u32, f32)> {
        if let State::Facing { foe, secs, .. } = self.state { Some((foe, secs)) } else { None }
    }
}

impl Sim {
    /// Sends a host somewhere. If there is no way, its note says why and the answer is `false`.
    pub fn order(&mut self, id: u32, o: Order) -> bool {
        let to = match o {
            Order::Hold => None,
            Order::Go(p) => Some(p),
            Order::Village(v, _) => {
                let v = &self.villages[v as usize];
                let from = self.host(id).map_or(v.c, |h| h.pos);
                Some(v.c + (from - v.c).normalize_or(Vec2::X) * 4.5)
            }
            Order::Attack(t) => self.host(t).map(|h| h.pos),
        };
        let Some(h) = self.host(id) else { return false };
        let (from, realm) = (h.pos, h.realm);
        let leaving = h.fighting() && !matches!(o, Order::Attack(t) if h.order == Order::Attack(t));
        if leaving && let Err(why) = self.may_leave(id, o) {
            self.host_mut(id).unwrap().note = why;
            return false;
        }
        // Round villages where a rival host rests, if there is a way, but not round the one they are bound for.
        self.search.shun = match to {
            Some(t) => self.villages.iter().map(|v| v.c).filter(|&c| (c - t).length() > TOWN && self.hosts.iter().any(|o| o.realm != realm && o.camped() && o.at(c))).map(|c| (c, TOWN + 4.0)).collect(),
            None => vec![],
        };
        // And never through a village that has shut its gates.
        let closed = self.closed_to(realm, from, o);
        self.search.closed = closed.iter().map(|&v| {
            let (c, w) = (self.villages[v].c, self.town(v).wall.clone().unwrap());
            (c, w.segs.iter().map(|s| (s.a - c).length()).fold(0.0, f32::max) + 1.0, w)
        }).collect();
        let found = to.map(|t| self.world.path(&mut self.search, from, t, false));
        self.search.closed.clear();
        self.search.shun.clear();
        if found == Some(None) && !closed.is_empty() {
            // Is it the gates that are in the way?
            let open = self.world.path(&mut self.search, from, to.unwrap(), false);
            if let Some(v) = open.and_then(|p| self.leads_through(&p, &closed)) {
                let note = format!("There is no way round {}, and its gates are shut.", self.villages[v].name);
                let h = self.host_mut(id).unwrap();
                h.path.clear();
                (h.order, h.note, h.halted) = (Order::Hold, note, 0.0);
                h.state = h.state.after(Order::Hold);
                return false;
            }
        }
        let path = match found {
            Some(found) => match found {
                Some(mut p) => {
                    p.reverse();
                    p
                }
                None => {
                    self.host_mut(id).unwrap().note = "There is no way through by land.".into();
                    return false;
                }
            },
            None => vec![],
        };
        if leaving && !self.break_off(id) {
            return false;
        }
        let h = self.host_mut(id).unwrap();
        h.path = path;
        h.order = o;
        h.note.clear();
        h.halted = 0.0;
        h.state = h.state.after(o);
        true
    }

    /// Everybody who is fighting this host.
    fn foes(&self, id: u32) -> Vec<u32> {
        let own = self.host(id).map(|h| h.order);
        self.hosts.iter().filter(|h| h.id != id && h.fighting() && (h.order == Order::Attack(id) || own == Some(Order::Attack(h.id)))).map(|h| h.id).collect()
    }
    /// The fierce host this one is fighting, which will not let it go.
    pub fn held_by(&self, id: u32) -> Option<&Host> {
        self.foes(id).into_iter().filter_map(|f| self.host(f)).find(|f| f.posture == Posture::Fierce)
    }
    /// Can this host turn its back on a fight? That is up to the other side: the fierce let nobody go.
    fn may_leave(&self, id: u32, o: Order) -> Result<(), String> {
        if !self.host(id).is_some_and(|h| self.plays(h.realm)) {
            return Err(String::new()); // the computer's lords see it through
        }
        if o == Order::Hold {
            return Err("They are in the thick of it. To retreat, send them somewhere.".into());
        }
        match self.held_by(id) {
            Some(f) => Err(format!("{} is fierce, and will not let us go.", self.p(f.captain).name)),
            None => Ok(()),
        }
    }
    /// Turn away from a fight. The firm strike once more at those who are within reach, the gentle let them walk.
    /// Returns whether there is still a host to lead away.
    fn break_off(&mut self, id: u32) -> bool {
        let foes = self.foes(id);
        let Some(h) = self.host(id) else { return false };
        let (realm, cap, at) = (h.realm, h.captain, h.pos);
        let n = self.p(cap).full();
        let (mut struck, mut names, mut to) = (false, vec![], vec![realm]);
        for &f in &foes {
            let Some(e) = self.host(f) else { continue };
            let (ecap, epos, posture, militia) = (e.captain, e.pos, e.posture, e.militia.is_some());
            names.push(self.p(ecap).full());
            to.push(e.realm);
            if posture == Posture::Firm {
                for m in e.members.clone() {
                    let from = self.p(m).pos;
                    let Some(h) = self.host(id) else { break };
                    let Some(&t) = h.members.iter().min_by(|&&a, &&b| (self.p(a).pos - from).length().total_cmp(&(self.p(b).pos - from).length())) else { break };
                    if (self.p(t).pos - from).length() < REACH {
                        struck = true;
                        let harm = self.rng.range(4.0, 17.0) * self.gear(m).map_or(1.0, |g| g.spec().harm);
                        let harm = self.blunted(t, harm);
                        self.hurt(t, harm, false);
                    }
                }
            }
            let sides = [realm, self.host(f).unwrap().realm];
            self.claim(f, epos, &sides);
            if militia {
                self.disband(f); // home again
            } else {
                self.at_ease(f, epos);
                let weary = self.ticks + LET_GO;
                let e = self.host_mut(f).unwrap();
                (e.order, e.weary, e.think) = (Order::Hold, e.weary.max(weary), e.think.max(LET_GO as f32 * DT));
            }
        }
        if self.host(id).is_none() {
            return false;
        }
        self.at_ease(id, at);
        if !names.is_empty() {
            let blows = if struck { ", under blows from behind" } else { "" };
            self.tell(What::Clash, at, Some(cap), &to, format!("{n} has retreated from {}{blows}.", names.join(" and ")));
            let day = self.day;
            self.pm(cap).remember(day, format!("Retreated from {}.", names.join(" and ")));
        }
        true
    }

    /// Gates that were shut while a host was on its way: it looks for a way round, or stops.
    pub(super) fn find_way_round(&mut self, id: u32) {
        let Some(h) = self.host(id).filter(|h| !h.path.is_empty() && !h.fighting()) else { return };
        let (o, realm, cap, pos) = (h.order, h.realm, h.captain, h.pos);
        let l = self.closed_to(realm, pos, o);
        if l.is_empty() {
            return;
        }
        let way: Vec<Vec2> = h.path.iter().rev().copied().collect();
        let Some(v) = self.leads_through(&way, &l) else { return };
        if !self.order(id, o) && self.host(id).is_some_and(|h| h.path.is_empty()) {
            let to = &[self.villages[v].realm, realm];
            let t = format!("{} can go no further: {} has shut its gates, and there is no way round.", self.p(cap).full(), self.villages[v].name);
            self.tell(What::Clash, pos, Some(cap), to, t);
        }
    }

    /// Nobody marches through a village past a rival host that is resting there. They can come to the
    /// village itself, and go back the way they came. 
    pub(super) fn barred(&mut self, hi: usize) {
        let h = &self.hosts[hi];
        if h.path.is_empty() || h.fighting() || h.state == State::Yielding || h.militia.is_some() {
            return;
        }
        let pos = h.pos;
        let Some(v) = self.village_at(pos) else {
            self.hosts[hi].entry = None;
            return;
        };
        let c = self.villages[v].c;
        if !self.hosts.iter().any(|o| o.realm != h.realm && o.camped() && o.at(c)) {
            self.hosts[hi].entry = None;
            return;
        }
        let known = h.entry.filter(|e| e.0 == v).map(|e| e.1);
        let Some(entry) = known.or(Some(pos).filter(|p| (*p - c).length() > TOWN - 4.0)) else { return };
        // Where the way ahead leaves the village, if it does.
        let mut from = pos;
        let mut exit = None;
        for &n in h.path.iter().rev() {
            if (n - c).length() >= TOWN {
                exit = (1..=16).map(|k| from.lerp(n, k as f32 / 16.0)).find(|p| (*p - c).length() >= TOWN);
                break;
            }
            from = n;
        }
        let through = exit.is_some_and(|q| (q - c).normalize_or_zero().dot((entry - c).normalize_or_zero()) < 0.5);
        // At home they come and go as they please, once they have stopped there.
        let home = self.villages[v].realm == h.realm;
        let h = &mut self.hosts[hi];
        h.entry = Some((v, entry)).filter(|_| !home);
        if through {
            h.state = State::Barred(h.order);
            h.order = Order::Hold;
            h.path.clear();
            h.halted = 0.0;
        }
    }

    /// Villages of others that have shut their gates, where this order does not lead and this place is not.
    /// They let nobody through who is only on the way to somewhere else.
    pub(super) fn closed_to(&self, realm: u8, from: Vec2, o: Order) -> Vec<usize> {
        (0..self.villages.len()).filter(|&v| {
            if self.villages[v].realm == realm || !self.town(v).shut() {
                return false;
            }
            let w = self.town(v).wall.as_ref().unwrap();
            let bound = match o {
                Order::Village(o, _) => o as usize == v,
                Order::Go(p) => w.encloses(p),
                Order::Attack(t) => self.host(t).is_some_and(|t| w.encloses(t.pos)),
                Order::Hold => true,
            };
            !bound && !w.encloses(from)
        }).collect()
    }
    /// The first of these villages that a way leads through.
    pub(super) fn leads_through(&self, way: &[Vec2], l: &[usize]) -> Option<usize> {
        way.iter().find_map(|&p| l.iter().copied().find(|&v| (self.villages[v].c - p).length() < 90.0 && self.town(v).wall.as_ref().is_some_and(|w| w.deep(p))))
    }

    /// The village a host is kept out of, if it has come to a gate that is shut against it.
    pub(super) fn gate_ahead(&self, h: &Host) -> Option<usize> {
        let d = (*h.path.last()? - h.pos).normalize_or_zero() * 3.4;
        (0..self.villages.len()).find(|&v| {
            let vil = &self.villages[v];
            if vil.realm == h.realm || (vil.c - h.pos).length() > 75.0 || !self.town(v).shut() {
                return false;
            }
            let w = self.town(v).wall.as_ref().unwrap();
            !w.encloses(h.pos) && w.encloses(h.pos + d) && self.kept_out(h, v)
        })
    }
}
