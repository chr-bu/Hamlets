//! Captains and their followers: who is in a host, what it does on arrival, and what it sees to every second.
use super::ranks::PRINT;
use super::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Posture { Gentle, Firm, Fierce }

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Deed { Visit, WinOver, Muster, Provision, Gift, Settle, Smithy }

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Order {
    Hold,
    Go(Vec2),
    Village(u16, Deed),
    Attack(u32),
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Host {
    pub id: u32,
    pub realm: u8,
    pub captain: Pid,
    pub members: Vec<Pid>,
    pub food: f32,
    pub posture: Posture,
    pub order: Order,
    pub pos: Vec2,
    pub yaw: f32,
    pub path: Vec<Vec2>,
    pub trail: VecDeque<Vec2>,
    #[serde(serialize_with = "State::save", deserialize_with = "State::load")]
    pub state: State,
    pub strength0: usize,
    /// Villagers defending their home; they go back to it afterwards.
    pub militia: Option<u16>,
    pub think: f32,
    pub note: String,
    pub halted: f32,
    /// Where this host came into a village that a rival host is resting in.
    #[serde(skip)]
    pub entry: Option<(usize, Vec2)>,
    /// Of no use to its lord until this tick: it has just backed down.
    #[serde(skip)]
    pub weary: u64,
    /// For how many seconds it has been asked to leave a walled village.
    #[serde(skip)]
    pub asked: f32,
    /// Weapons just taken from the rack, and in which village, until the Chronicle has told of them.
    #[serde(skip)]
    pub handed: Vec<(usize, Pid, Make)>,
    /// How many carts follow it. One that has been emptied comes along until the next halt.
    #[serde(skip)]
    pub wagons: usize,
    /// The village it was winning over when a fight got in the way, and whether it was taking it by force.
    #[serde(skip)]
    pub resume: Option<(u16, bool)>,
}

/// How far from the middle of a village a host still counts as being there.
pub(super) const TOWN: f32 = 24.0;

/// What a forced march is worth, and what it costs in food.
const HASTE: f32 = 1.4;
const HUNGER: f32 = 3.0;
/// With less food than this for each of them, nobody marches hard.
const LEAN: f32 = 1.0;
/// For how many days a beaten captain is in no state to lead.
const REST: f32 = 2.0;

#[derive(Default, Serialize, Deserialize)]
pub struct Toil {
    /// The hosts that have been told to march hard whenever they pursue somebody.
    pub forced: std::collections::BTreeSet<u32>,
    /// Captains who lost a battle, and on what day.
    pub beaten: std::collections::BTreeMap<Pid, f32>,
}

impl Host {
    pub fn size(&self) -> usize {
        self.members.len() + 1
    }
    /// Under a captain's banner, and not villagers who defend their home.
    pub fn regular(&self) -> bool {
        self.militia.is_none()
    }
    /// In or beside the village with this middle.
    pub fn at(&self, c: Vec2) -> bool {
        (self.pos - c).length() < TOWN
    }
    pub fn rests_at(&self, c: Vec2) -> bool {
        self.regular() && self.path.is_empty() && self.at(c)
    }
    pub(super) fn camped(&self) -> bool {
        self.path.is_empty() && !self.fighting() && self.regular()
    }
    pub fn describe(&self, s: &Sim) -> String {
        if let Some(f) = self.facing().filter(|_| self.camped()).and_then(|f| s.host(f.0)) {
            return format!("Facing {}'s host across the green.", s.p(f.captain).name);
        }
        if self.besieging() {
            return "Breaking down the gates.".into();
        }
        if self.fighting() {
            if !self.note.is_empty() {
                return self.note.clone();
            }
            return match s.held_by(self.id) {
                Some(f) => format!("Fighting {}, who is fierce. There is no retreat.", s.p(f.captain).name),
                None => "Fighting. Send them somewhere to retreat.".into(),
            };
        }
        match self.order {
            // What came of the last errand, for a moment, and then how far they are.
            Order::Hold if let Some(v) = s.courts(self).filter(|_| self.food > 0.0 && (self.note.is_empty() || self.halted > 12.0)) => {
                format!("Winning over {}: {:.0} % of the way.", s.villages[v].name, s.courtship(v, self.realm) * 100.0)
            }
            Order::Hold if !self.note.is_empty() => self.note.clone(),
            Order::Hold => "Awaiting your word.".into(),
            Order::Go(_) => "On the march.".into(),
            Order::Attack(h) => match s.host(h) {
                Some(h) => format!("Pursuing {}{}", s.p(h.captain).name, if s.hurries(self) { " at a forced march." } else if s.toil.forced.contains(&self.id) && self.food <= self.size() as f32 * LEAN { ". Too little food to march hard." } else { "." }),
                None => "Regrouping.".into(),
            },
            Order::Village(v, d) => {
                let n = &s.villages[v as usize].name;
                if !self.path.is_empty() {
                    return format!("Marching to {n}.");
                }
                match d {
                    Deed::WinOver if self.posture == Posture::Fierce => format!("Taking {n}."),
                    Deed::WinOver => format!("Winning over {n}: {:.0} % of the way.", s.courtship(v as usize, self.realm) * 100.0),
                    _ => format!("At {n}."),
                }
            }
        }
    }
}

impl Sim {
    /// Is this host on a forced march? Only those who pursue somebody are, never those who run away.
    /// The computer's lords do it when they have food to spare and the others are getting away.
    pub fn hurries(&self, h: &Host) -> bool {
        let Order::Attack(foe) = h.order else { return false };
        let each = h.food / h.size() as f32;
        let wants = if self.plays(h.realm) { self.toil.forced.contains(&h.id) && each > LEAN } else { each > LEAN * 3.0 && self.host(foe).is_some_and(|f| !f.path.is_empty()) };
        wants && h.regular() && !h.path.is_empty() && !h.fighting() && !h.besieging()
    }
    /// How fast a host marches, next to one with a captain who is new to it.
    pub(super) fn stride(&self, h: &Host) -> f32 {
        self.pace(h.captain) * if self.hurries(h) { HASTE } else { 1.0 }
    }
    /// For how many more days somebody has to rest after a lost battle.
    pub fn resting(&self, id: Pid) -> Option<f32> {
        self.toil.beaten.get(&id).map(|d| d + REST - self.day).filter(|d| *d > 0.0)
    }
    /// Those who have rested long enough can lead again. Those of the player say so, once their wounds have healed too.
    fn rested(&mut self) {
        let up: Vec<Pid> = self.toil.beaten.keys().copied().filter(|&p| self.resting(p).is_none() && (!self.waits(p) || self.p(p).health >= 60.0)).collect();
        for p in up {
            self.toil.beaten.remove(&p);
            if self.waits(p) && self.fit_to_lead(p) {
                let (n, at) = (self.p(p).full(), self.p(p).pos);
                self.whisper(What::Rule, at, Some(p), self.first(), format!("{n} is rested, and ready to lead again."));
            }
        }
    }
    pub fn host(&self, id: u32) -> Option<&Host> {
        self.hosts.iter().find(|h| h.id == id)
    }
    pub fn host_mut(&mut self, id: u32) -> Option<&mut Host> {
        self.hosts.iter_mut().find(|h| h.id == id)
    }
    /// The hosts of a realm.
    pub fn banners(&self, realm: u8) -> impl Iterator<Item = &Host> {
        self.hosts.iter().filter(move |h| h.realm == realm && h.regular())
    }
    /// The village somebody is in or beside.
    pub fn village_at(&self, p: Vec2) -> Option<usize> {
        self.villages.iter().position(|v| (v.c - p).length() < TOWN)
    }
    /// Hosts of other realms in or beside a village.
    pub fn strangers(&self, v: usize, realm: u8) -> Vec<&Host> {
        self.hosts.iter().filter(|h| h.realm != realm && h.regular() && h.at(self.villages[v].c)).collect()
    }
    pub fn holdings(&self, realm: u8) -> usize {
        self.villages.iter().filter(|v| v.realm == realm).count()
    }
    pub fn captain_limit(&self, realm: u8) -> usize {
        (1 + (0..self.villages.len()).filter(|&v| self.villages[v].realm == realm && self.loyal(v)).count() / 2).min(6)
    }
    pub fn captains(&self, realm: u8) -> usize {
        self.banners(realm).count()
    }

    pub(super) fn new_host(&mut self, realm: u8, captain: Pid) -> u32 {
        let id = self.ticks as u32 * 8 + self.hosts.iter().filter(|h| h.id / 8 == self.ticks as u32).count() as u32;
        let id = (id..).find(|i| self.host(*i).is_none()).unwrap();
        let c = self.villages[self.p(captain).village as usize].c;
        let pos = c + vec2(4.5, 0.0);
        self.hosts.push(Host {
            id,
            realm,
            captain,
            members: vec![],
            food: 0.0,
            posture: Posture::Gentle,
            order: Order::Hold,
            pos,
            yaw: 0.0,
            path: vec![],
            trail: VecDeque::from([pos]),
            state: State::Free,
            strength0: 1,
            militia: None,
            think: 20.0,
            note: String::new(),
            halted: 0.0,
            handed: vec![],
            entry: None,
            weary: 0,
            asked: 0.0,
            wagons: 0,
            resume: None,
        });
        self.enlist(id, captain);
        self.host_mut(id).unwrap().members.clear();
        id
    }

    pub(super) fn enlist(&mut self, host: u32, id: Pid) {
        if self.p(id).inside {
            let d = self.buildings[self.indoors(id) as usize].door();
            let p = self.pm(id);
            p.pos = d;
            p.prev = d;
        }
        if self.p(id).afloat {
            let at = self.villages[self.p(id).village as usize].jetty.map_or(self.p(id).pos, |j| j.0);
            let p = self.pm(id);
            p.pos = at;
            p.prev = at;
        }
        let p = self.pm(id);
        p.inside = false;
        p.afloat = false;
        p.carry = Item::None;
        p.path.clear();
        p.host = Some(host);
        p.task = Task { kind: Kind::March, doing: true, t: 1.0, r: 0 };
        self.host_mut(host).unwrap().members.push(id);
        self.outfit(id);
        self.swear(id);
    }

    pub fn raise_captain(&mut self, v: usize, realm: u8) -> Option<u32> {
        let day = self.day;
        let ids = self.villages[v].folk.clone();
        let best = ids.into_iter().filter(|&i| {
            let p = self.p(i);
            let a = p.age(day);
            p.host.is_none() && (20.0..52.0).contains(&a) && p.health > 70.0 && !self.waits(i) && self.spy(i).is_none() && self.resting(i).is_none()
        }).max_by(|&a, &b| {
            let f = |i: Pid| {
                let p = self.p(i);
                // Veterans are first in line.
                let old = self.standing(i);
                let first = if old >= 2 { old as f32 * 50.0 } else { 0.0 };
                first + p.skill * 3.0 + self.experience(i) * 4.0 + if p.is(Trait::Brave) { 3.0 } else { 0.0 } + if p.is(Trait::Kind) { 1.0 } else { 0.0 } - if p.is(Trait::Timid) { 3.0 } else { 0.0 }
            };
            f(a).total_cmp(&f(b))
        })?;
        let h = self.new_host(realm, best);
        self.pm(best).captain = true;
        let was = if self.standing(best) >= 2 { format!(", a {} soldier,", self.grade(best)) } else { String::new() };
        self.promote(best);
        let (n, vn, at) = (self.p(best).full(), self.villages[v].name.clone(), self.p(best).pos);
        self.pm(best).remember(day, "Was named a captain.");
        self.tell_host(at, Some(best), realm, format!("{n} of {vn}{was} is now a captain."));
        self.host_mut(h).unwrap().food = 12.0;
        Some(h)
    }

    /// Ask a village for followers. Returns how many came.
    pub fn muster(&mut self, host: u32, v: usize, count: usize) -> usize {
        let day = self.day;
        let cap = self.host(host).map(|h| h.captain).unwrap_or(0);
        let mut c: Vec<(f32, Pid)> = self.villages[v].folk.iter().filter_map(|&i| {
            let p = self.p(i);
            if p.host.is_some() || !p.of_age(day) || p.health < 70.0 || p.job == Job::Keeper || self.waits(i) || self.spy(i).is_some() || self.spoken_for(i, cap) {
                return None;
            }
            let kids = p.children.iter().filter(|&&c| self.p(c).age(day) < 12.0).count() as f32;
            let w = self.prowess(i) * 8.0 + if p.is(Trait::Brave) { 3.0 } else { 0.0 } - if p.is(Trait::Timid) { 3.0 } else { 0.0 } - kids * 0.8 + if p.spouse.is_none() { 1.5 } else { 0.0 } + (i.wrapping_mul(2654435761) >> 24) as f32 / 160.0;
            Some((w, i))
        }).collect();
        c.sort_by(|a, b| b.0.total_cmp(&a.0));
        let cn = self.p(cap).full();
        let mut n = 0;
        for (_, i) in c.into_iter().take(count) {
            self.enlist(host, i);
            self.pm(i).remember(day, format!("Left home to follow {cn}."));
            n += 1;
        }
        if let Some(h) = self.host_mut(host) {
            h.food += n as f32 * 1.5;
            h.strength0 = h.size();
        }
        n
    }

    pub fn leave_host(&mut self, id: Pid) {
        let Some(h) = self.p(id).host else { return };
        self.hand_in(id);
        self.pm(id).host = None;
        self.pm(id).task = Task { kind: Kind::Idle, doing: true, t: 0.5, r: 0 };
        let was_captain = self.p(id).captain;
        self.pm(id).captain = false;
        let Some(host) = self.host_mut(h) else { return };
        host.members.retain(|&m| m != id);
        if was_captain && host.captain == id {
            // The most seasoned follower steps up, or the host goes home.
            let next = self.host(h).unwrap().members.iter().copied().max_by(|&a, &b| (self.p(a).skill + self.experience(a) + if self.renowned(a) { 5.0 } else { 0.0 }).total_cmp(&(self.p(b).skill + self.experience(b) + if self.renowned(b) { 5.0 } else { 0.0 })));
            match next {
                Some(n) if self.host(h).unwrap().militia.is_none() => {
                    let host = self.host_mut(h).unwrap();
                    host.captain = n;
                    host.members.retain(|&m| m != n);
                    self.promote(n);
                    for m in self.host(h).unwrap().members.clone() {
                        self.swear(m);
                    }
                    let (name, at, realm) = (self.p(n).full(), self.p(n).pos, self.host(h).unwrap().realm);
                    let day = self.day;
                    self.pm(n).captain = true;
                    self.pm(n).remember(day, "Took up the captain's banner.");
                    self.tell_host(at, Some(n), realm, format!("{name} takes up the captain's banner."));
                }
                _ => {
                    // Without anybody to lead them they run.
                    if self.host(h).unwrap().fighting() {
                        self.drop_all(h);
                    }
                    self.disband(h)
                }
            }
        }
    }

    pub fn disband(&mut self, h: u32) {
        let Some(i) = self.hosts.iter().position(|x| x.id == h) else { return };
        let host = self.hosts.remove(i);
        self.toil.forced.remove(&h);
        self.unpack(h, self.p(host.captain).village as usize);
        let day = self.day;
        for &m in host.members.iter().chain([&host.captain]) {
            let militia = host.militia.is_some();
            self.hand_in(m);
            let p = self.pm(m);
            if p.dead.is_some() {
                continue;
            }
            p.host = None;
            p.captain = false;
            p.task = Task { kind: Kind::Idle, doing: true, t: 0.3 + (m % 10) as f32 * 0.2, r: 0 };
            if !militia {
                p.remember(day, "Came home from the marches.");
                p.mood = (p.mood + 10.0).min(100.0);
            }
        }
    }

    // ----------------------------------------------------------------- tick
    pub fn tick_hosts(&mut self) {
        let mut i = 0;
        while i < self.hosts.len() {
            let id = self.hosts[i].id;
            self.tick_host(id);
            if self.hosts.get(i).is_some_and(|h| h.id == id) {
                i += 1;
            }
        }
        self.tick_fate();
        // Nobody is ever out of the game, except in a war: friends always gather again.
        if self.ticks % 400 == 0 {
            self.rested();
            for realm in self.played.clone().into_iter().filter(|&r| self.captains(r) == 0 && !(self.deadly() && self.holdings(r) == 0)).collect::<Vec<_>>() {
                let v = (0..self.villages.len()).max_by(|&a, &b| {
                    let s = |v: usize| self.villages[v].hearts[realm as usize] + if self.villages[v].realm == realm { 200.0 } else if self.villages[v].realm == 0 { 60.0 } else { 0.0 };
                    s(a).total_cmp(&s(b))
                });
                if let Some(v) = v {
                    let next = self.saga.waiting.iter().copied().find(|&w| realm == self.first() && self.fit_to_lead(w)).and_then(|w| self.call_up(w, v));
                    if let Some(h) = next.or_else(|| self.raise_captain(v, realm)) {
                        self.muster(h, v, 6);
                    }
                }
            }
            let first = self.first();
            if !self.won && self.holdings(first) * 3 >= self.villages.len() * 2 {
                self.won = true;
                let c = self.villages.iter().find(|v| v.realm == first).unwrap().c;
                self.tell(What::Rule, c, None, &[first], "The balance has tipped: most of the land looks to you.".into());
                self.isle_won(c);
            }
        }
    }

    fn tick_host(&mut self, id: u32) {
        let Some(hi) = self.hosts.iter().position(|h| h.id == id) else { return };
        self.hosts[hi].halted += DT;
        self.barred(hi);
        let shut = if self.hosts[hi].fighting() { None } else { self.gate_ahead(&self.hosts[hi]) };
        match shut {
            Some(v) => self.at_the_gate(id, v),
            None if self.hosts[hi].besieging() => self.hosts[hi].state = State::Free,
            None => {}
        }
        let Some(hi) = self.hosts.iter().position(|h| h.id == id) else { return };
        // Captain moves along the path, dropping a trail for the column.
        let lead = self.hosts[hi].captain;
        let mut pace = 2.5 * self.stride(&self.hosts[hi]) * if self.season() == Season::Winter { 0.8 } else { 1.0 };
        let mut walked = 0.0;
        {
            let h = &self.hosts[hi];
            // Wait for stragglers, but not for the end of a long column that is where it should be.
            let late = |&(i, m): &(usize, &Pid)| {
                let p = self.p(*m).pos;
                (p - h.pos).length() > 26.0 && h.place(i).is_none_or(|k| (p - h.trail[k]).length() > 14.0)
            };
            let lag = h.members.iter().enumerate().filter(late).count();
            if lag * 3 > h.members.len() {
                pace *= 0.35;
            }
        }
        let slope = self.world.slope(self.hosts[hi].pos).min(0.8);
        let h = &mut self.hosts[hi];
        if !h.fighting() && shut.is_none() {
            if let Some(&n) = h.path.last() {
                let d = n - h.pos;
                let s = pace * DT * (1.0 - slope * 0.4);
                walked = s.min(d.length());
                if d.length() <= s {
                    h.pos = n;
                    h.path.pop();
                } else {
                    let d = d.normalize();
                    h.pos += d * s;
                    h.yaw = turn(h.yaw, d.x.atan2(d.y), DT * 4.0);
                }
                h.halted = 0.0;
                if h.trail.front().is_none_or(|t| (*t - h.pos).length() > PRINT) {
                    h.trail.push_front(h.pos);
                    h.trail.truncate(140);
                }
                if h.path.is_empty() {
                    self.arrived(id);
                }
            }
        }
        if walked > 0.0 {
            self.learn(lead, Knack::March, walked * 0.00016);
        }
        let Some(hi) = self.hosts.iter().position(|h| h.id == id) else { return };
        if self.hosts[hi].fighting() {
            self.fight(id);
        } else {
            self.keep_ranks(hi);
        }
        if (self.ticks + id as u64) % 20 == 0 {
            self.find_way_round(id);
            self.host_second(id);
        }
    }

    fn arrived(&mut self, id: u32) {
        let Some(h) = self.host(id) else { return };
        let (realm, posture, order, cap) = (h.realm, h.posture, h.order, h.captain);
        let k = posture as usize;
        match order {
            Order::Village(v, deed) => {
                let v = v as usize;
                let own = self.villages[v].realm == realm;
                let vn = self.villages[v].name.clone();
                let friendly = own || self.villages[v].hearts[realm as usize] > 40.0;
                match deed {
                    Deed::WinOver if !own => return, // handled every second
                    Deed::Muster => {
                        let able = self.able(v).count();
                        if own && !self.loyal(v) {
                            self.note(id, format!("Nobody in {vn} would follow you yet. They need time, and a captain who stays."));
                        } else if !friendly && posture == Posture::Gentle {
                            self.note(id, format!("Nobody in {vn} would leave home for a stranger."));
                        } else {
                            let ask = (able as f32 * [0.14, 0.27, 0.45][k]).ceil() as usize;
                            let n = self.muster(id, v, ask);
                            self.sour(v, realm, [2.0, 9.0, 22.0][k]);
                            self.note(id, format!("{n} joined from {vn}."));
                        }
                    }
                    Deed::Provision => {
                        if !friendly && posture == Posture::Gentle {
                            self.note(id, format!("{vn} politely keeps its barn shut."));
                        } else {
                            let size = self.host(id).unwrap().size() as f32;
                            let have = self.host(id).unwrap().food;
                            let t = (self.villages[v].food * [0.15, 0.35, 0.7][k]).min((size * 12.0 + 30.0 - have).max(0.0));
                            self.villages[v].food -= t;
                            self.host_mut(id).unwrap().food += t;
                            self.sour(v, realm, [1.0, 7.0, 20.0][k]);
                            self.note(id, format!("Took {t:.0} food from {vn}."));
                        }
                    }
                    Deed::Gift => {
                        let size = self.host(id).unwrap().size() as f32;
                        let have = self.host(id).unwrap().food;
                        let g = (have - size * 1.5).max(0.0);
                        self.host_mut(id).unwrap().food -= g;
                        self.villages[v].food += g;
                        let w = (g / self.villages[v].folk.len().max(1) as f32 * 12.0).min(12.0);
                        let h = &mut self.villages[v].hearts[realm as usize];
                        *h = (*h + w).min(100.0);
                        self.note(id, if g < 1.0 { "Nothing to spare for a gift.".into() } else { format!("{vn} was glad of {g:.0} food.") });
                    }
                    Deed::Smithy if own => {
                        let m = Make::suited(posture);
                        self.craft.towns[v].order = m;
                        let n = match (m.map(|m| m.spec().many), self.forge_wants(v)) {
                            (None, _) => format!("The smith in {vn} makes tools, and no more weapons."),
                            (Some(s), Some(w)) => format!("The smith in {vn} would make {s}, but is short of {w}."),
                            (Some(s), None) => format!("The smith in {vn} is making {s}."),
                        };
                        self.note(id, n);
                    }
                    Deed::Settle => {
                        let f = self.host(id).unwrap().food;
                        self.villages[v].food += f;
                        let (n, at) = (self.p(cap).full(), self.villages[v].c);
                        self.tell_host(at, Some(cap), realm, format!("{n}'s followers have gone home to their families."));
                        self.disband(id);
                        return;
                    }
                    _ => {}
                }
                if let Some(h) = self.host_mut(id) {
                    h.order = Order::Hold;
                }
            }
            Order::Attack(_) => {}
            _ => {
                if let Some(h) = self.host_mut(id) {
                    h.order = Order::Hold;
                }
            }
        }
    }

    pub(super) fn note(&mut self, id: u32, s: String) {
        if let Some(h) = self.host_mut(id) {
            h.note = s;
        }
    }
    fn sour(&mut self, v: usize, realm: u8, k: f32) {
        let h = &mut self.villages[v].hearts[realm as usize];
        *h = (*h - k).max(0.0);
        for i in 0..self.villages[v].folk.len() {
            let p = self.villages[v].folk[i];
            self.pm(p).mood = (self.p(p).mood - k * 0.6).max(0.0);
        }
    }

    /// What a host eats in a second, out of its own sacks or a friendly barn.
    fn eat(&mut self, id: u32) {
        let Some(h) = self.host(id) else { return };
        let (realm, cap, size, marching) = (h.realm, h.captain, h.size() as f32, !h.path.is_empty());
        let hard = if self.hurries(h) { HUNGER } else { 1.0 };
        let eat = hard * size * 0.8 / DAY * if marching { 1.0 - 0.3 * self.knack(cap, Knack::March) } else { 1.0 };
        // A gentle guest who lends a hand is fed as well.
        let guest = h.posture == Posture::Gentle && !marching && self.courts(h).is_some();
        let barn = self.village_at(h.pos).filter(|&v| self.villages[v].realm == realm || (guest && self.villages[v].food > self.villages[v].folk.len() as f32 * 2.0));
        if let Some(v) = barn.filter(|&v| self.villages[v].food > 10.0) {
            self.villages[v].food -= eat;
            return;
        }
        let winter = self.season() == Season::Winter;
        let hm = self.host_mut(id).unwrap();
        hm.food = (hm.food - eat * if winter { 1.6 } else { 1.0 }).max(0.0);
        if hm.food <= 0.0 && self.rng.chance(0.02) {
            // The veterans hold out longest.
            let l = &self.host(id).unwrap().members;
            if let Some(m) = l.iter().rev().copied().find(|m| !self.band.sworn.contains_key(m)).or(l.last().copied()) {
                self.leave_host(m);
                let day = self.day;
                self.pm(m).remember(day, "Went home hungry from the marches.");
                self.note(id, "We are out of food. People are drifting home.".into());
            }
        }
    }

    /// In a village of its own a host leaves what it carries too much of, and takes up weapons.
    fn stock(&mut self, id: u32) {
        let Some(h) = self.host(id) else { return };
        let (realm, cap) = (h.realm, h.captain);
        let Some(v) = self.village_at(h.pos).filter(|&v| h.regular() && h.path.is_empty() && self.villages[v].realm == realm) else { return self.tell_arms(id) };
        self.unpack(id, v);
        self.arm(id, v);
        if self.building_site(v) {
            self.learn(cap, Knack::Works, 0.00015);
        }
    }

    /// What a host sees to once a second.
    fn host_second(&mut self, id: u32) {
        self.tend_wounds(id);
        let Some(h) = self.host(id) else { return };
        let (realm, cap, pos, regular, marching) = (h.realm, h.captain, h.pos, h.regular(), !h.path.is_empty());
        let (size, might) = (h.size() as f32, self.might(h));
        if regular {
            self.eat(id);
        }
        self.stock(id);
        if self.court(id, size, might) {
            return;
        }
        self.pursue(id);
        if !regular && !self.host(id).is_some_and(|h| matches!(h.order, Order::Attack(_))) {
            return self.disband(id);
        }
        if self.stand_off(id) {
            return;
        }
        self.outstay(id);
        if !self.plays(realm) && regular {
            // A lord without a single village has nobody left to march for.
            if self.holdings(realm) == 0 && !marching && self.host(id).is_some_and(|h| !h.fighting() && h.order == Order::Hold) {
                let (n, lord) = (self.p(cap).full(), REALM_NAMES[realm as usize]);
                self.tell(What::Rule, pos, Some(cap), &[1, 2, 3, 4], format!("{lord} has no village left. {n} has laid down the banner, and the host has gone home."));
                return self.disband(id);
            }
            if !self.contends() {
                self.rival(id);
            }
        }
    }

    // ----------------------------------------------------------------- rivals
    /// Neighbourly lords live from day to day and only court free villages. For the others see lords.rs.
    fn rival(&mut self, id: u32) {
        let h = self.host_mut(id).unwrap();
        h.think -= 1.0;
        if h.think > 0.0 || h.fighting() || !h.path.is_empty() || !matches!(h.order, Order::Hold) {
            return;
        }
        h.think = 240.0;
        let (realm, pos, size, food) = (h.realm, h.pos, h.size(), h.food);
        self.host_mut(id).unwrap().think += self.rng.range(0.0, 140.0);
        let home = self.nearest_on_foot(pos, |v| self.villages[v].realm == realm);
        self.host_mut(id).unwrap().posture = Posture::Gentle;
        if size < 9 {
            if let Some(v) = home {
                self.order(id, Order::Village(v as u16, Deed::Muster));
                return;
            }
        }
        if food < size as f32 * 3.0 {
            if let Some(v) = home {
                self.order(id, Order::Village(v as u16, Deed::Provision));
                return;
            }
        }
        if self.captains(realm) + self.recovering(realm) < self.captain_limit(realm).min(3) && self.rng.chance(0.3) {
            if let Some(v) = home {
                if let Some(n) = self.raise_captain(v, realm) {
                    self.muster(n, v, 6);
                }
            }
        }
        let most = self.villages.len() * 2 / 7;
        if self.holdings(realm) >= most || self.rng.chance(0.55) {
            // Content for now: ride the bounds.
            if let Some(v) = home {
                self.order(id, Order::Village(v as u16, Deed::Visit));
            }
            return;
        }
        let goal = self.nearest_on_foot(pos, |v| self.villages[v].realm == 0);
        if let Some(v) = goal {
            self.order(id, Order::Village(v as u16, Deed::WinOver));
        }
    }
}
