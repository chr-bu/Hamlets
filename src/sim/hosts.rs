//! Captains, their followers, and the slow contest for hearts.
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

/// How far apart the points of a trail are, in metres.
const PRINT: f32 = 0.8;

/// From one cart horse to the next, and from the last of the column to the first of them, in metres.
const APART: f32 = 5.2;
const GAP: f32 = 3.5;

/// How somebody in a host gets about: on horseback, on foot, or on foot beside a cart horse.
#[derive(Clone, Copy, PartialEq)]
enum Gait { Rides, Walks, Led }

/// How a village came under a new lord.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Won { Joined, Yielded, Seized, Taken }
impl Won {
    /// The words for it, and what people think of their new lord to begin with.
    fn spec(self) -> (&'static str, f32) {
        match self {
            Won::Joined => ("gladly joined", 45.0),
            Won::Yielded => ("yielded to", 36.0),
            Won::Seized => ("was seized by", 18.0),
            Won::Taken => ("was taken by", 18.0),
        }
    }
}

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
    /// The last few of them each lead a cart; this many walk in the column.
    fn ranks(&self) -> usize {
        self.members.len().saturating_sub(self.wagons)
    }
    /// Which cart somebody leads.
    pub fn tends(&self, i: usize) -> Option<usize> {
        i.checked_sub(self.ranks()).filter(|&k| k < self.wagons)
    }
    /// How far behind the newest point of the trail the horse of a cart is, in metres.
    pub fn cart_at(&self, k: usize) -> f32 {
        let column = (3 + (self.ranks().max(1) - 1) / 2 * 2) as f32 * PRINT;
        column + GAP + k as f32 * APART - self.trail.front().map_or(0.0, |t| (self.pos - *t).length())
    }
    /// The point so many metres back along the trail, if it is that long.
    pub fn back_along(&self, mut m: f32) -> Option<Vec2> {
        for (&a, &b) in self.trail.iter().zip(self.trail.iter().skip(1)) {
            let l = (b - a).length();
            if m <= l {
                return Some(a.lerp(b, (m / l.max(1e-4)).max(0.0)));
            }
            m -= l;
        }
        None
    }
    /// Where on the trail behind the captain somebody walks, two abreast, or beside a cart.
    fn place(&self, i: usize) -> Option<usize> {
        let k = self.tends(i).map_or(3 + (i / 2) * 2, |c| (self.cart_at(c) / PRINT) as usize);
        Some(k.min(self.trail.len().checked_sub(1)?))
    }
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
    /// The village a host is winning over. A player's host does so wherever it camps, without being told.
    pub fn courts(&self, h: &Host) -> Option<usize> {
        match h.order {
            Order::Village(v, Deed::WinOver) if h.path.is_empty() => Some(v as usize),
            Order::Hold if h.camped() && self.plays(h.realm) => {
                // Those who stand by their lord only put up with the gentle inside their walls.
                self.village_at(h.pos).filter(|&v| self.villages[v].realm != h.realm && (h.posture == Posture::Gentle || !self.intrudes(h, v)))
            }
            _ => None,
        }
    }
    /// A fight gets in the way of winning a village over. It is not forgotten.
    pub(super) fn interrupted(&mut self, id: u32) {
        let Some(h) = self.host(id).filter(|h| self.plays(h.realm)) else { return };
        let asked = if let Order::Village(v, Deed::WinOver) = h.order { Some(v) } else { None };
        if let Some(v) = asked.or(self.courts(h).map(|v| v as u16)) {
            let force = asked.is_some() && h.posture == Posture::Fierce;
            self.host_mut(id).unwrap().resume = Some((v, force));
        }
    }
    /// The fight is won, or there is nobody left to fight: back to the village.
    fn go_back(&mut self, id: u32) {
        let Some((v, force)) = self.host_mut(id).and_then(|h| h.resume.take()) else { return };
        let h = self.host(id).unwrap();
        if self.villages[v as usize].realm == h.realm || h.fighting() || h.order != Order::Hold {
            return;
        }
        // A captain who turned fierce for the sake of the fight does not turn on the village.
        let deed = if h.posture == Posture::Fierce && !force { Deed::Visit } else { Deed::WinOver };
        if deed == Deed::WinOver || !h.at(self.villages[v as usize].c) {
            self.order(id, Order::Village(v, deed));
        }
    }
    /// How fast a host marches, next to one with a captain who is new to it.
    fn stride(&self, h: &Host) -> f32 {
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

    fn keep_ranks(&mut self, hi: usize) {
        let carts = self.carts(&self.hosts[hi]);
        let h = &mut self.hosts[hi];
        h.wagons = if h.path.is_empty() { carts } else { carts.max(h.wagons).min(h.members.len()) };
        let h = &self.hosts[hi];
        let (cap, pos, yaw, marching) = (h.captain, h.pos, h.yaw, !h.path.is_empty());
        let near_v = self.villages.iter().find(|v| (v.c - pos).length() < 16.0).map(|v| v.c);
        // The first host has the fire; others in the same village make camps of their own round the green.
        // Rivals leave the fire alone and draw up in lines facing each other.
        let town = self.village_at(pos).map(|v| self.villages[v].c);
        let here = |o: &Host| town.is_some_and(|c| o.camped() && o.at(c));
        let before = self.hosts[..hi].iter().filter(|o| here(o)).count();
        let tense = !marching && self.hosts.iter().any(|o| here(o) && o.facing().is_some());
        let line = town.filter(|_| tense).map(|c| (c, Vec2::from_angle(0.6 + before as f32 * 6.283 / self.hosts.iter().filter(|o| here(o)).count().max(1) as f32)));
        let camp = near_v.filter(|_| before > 0 && !marching).map(|c| {
            let at = |k: usize| c + Vec2::from_angle(0.6 + k as f32 * 0.7) * 11.0;
            (0..9).map(|k| at(before * 3 + k)).find(|&p| self.world.walkable(p)).unwrap_or(at(before * 3))
        });
        let mut moves = Vec::with_capacity(h.members.len() + 1);
        let cp = if marching { pos } else { camp.unwrap_or(pos) + vec2(if camp.is_some() { 0.6 } else { 1.9 }, 0.0) };
        let (cp, cy) = match line {
            Some((c, d)) => (c + d * 4.6, (-d.x).atan2(-d.y)),
            None => (cp, if marching { yaw } else { -1.57 }),
        };
        // While the others beat on a gate, the captain waits behind them, clear of the stones.
        let back = if h.besieging() && self.shielded(h) { h.trail.get((h.members.len() + 6).min(h.trail.len().saturating_sub(1))).copied() } else { None };
        let quick = if marching { self.stride(h) } else { 1.0 };
        moves.push((cap, back.unwrap_or(cp), cy, Gait::Rides));
        let gate = self.before_gate(h);
        if let Some((g, out)) = gate {
            // Behind the rows, or beside the ram if there is nobody to stand behind.
            let far = self.siege_place(g, out, alarm::RAM + 45).filter(|_| self.shielded(h));
            let to = far.or(back).unwrap_or(pos);
            moves[0] = (cap, to, (g.x - to.x).atan2(g.y - to.y), Gait::Rides);
        }
        for (i, &m) in h.members.iter().enumerate() {
            let (to, face);
            if let Some((g, p)) = gate.and_then(|(g, out)| Some((g, self.siege_place(g, out, i)?))) {
                to = p;
                face = (g.x - p.x).atan2(g.y - p.y);
            } else if let Some((k, p, q)) = h.tends(i).filter(|_| marching).and_then(|k| Some((k, h.back_along(h.cart_at(k) - 0.75)?, h.back_along(h.cart_at(k) + 0.75)?))) {
                // At the horse's head, a step to the side.
                let d = (p - q).normalize_or(vec2(yaw.sin(), yaw.cos()));
                to = p + d.perp() * if k % 2 == 0 { 0.72 } else { -0.72 };
                face = d.x.atan2(d.y);
                moves.push((m, to, face, Gait::Led));
                continue;
            } else if marching {
                let k = h.place(i).unwrap_or(0);
                let t = h.trail[k];
                let ahead = h.trail[k.saturating_sub(2)];
                let d = (ahead - t).normalize_or(vec2(yaw.sin(), yaw.cos()));
                to = t + d.perp() * if i % 2 == 0 { 0.65 } else { -0.65 };
                face = d.x.atan2(d.y);
            } else if let Some((c, d)) = line {
                let (row, k) = ((i / 8) as f32, (i % 8) as f32 - 3.5);
                to = c + d * (6.0 + row * 1.1) + d.perp() * k * 0.95;
                face = (-d.x).atan2(-d.y);
            } else {
                // Rings round the campfire.
                let c = camp.or(near_v).unwrap_or(pos);
                let (ring, n, k) = if i < 10 { (2.6, 10, i) } else if i < 28 { (4.4, 18, i - 10) } else { (6.2 + ((i - 28) / 30) as f32 * 1.7, 30, (i - 28) % 30) };
                let ring = if near_v.is_some() && camp.is_none() { ring + 2.6 } else { ring };
                let a = k as f32 / n as f32 * 6.283 + ring;
                to = c + Vec2::from_angle(a) * ring;
                face = (c.x - to.x).atan2(c.y - to.y);
            }
            moves.push((m, to, face, Gait::Walks));
        }
        for (m, to, face, gait) in moves {
            self.step_member(m, to, face, gait, quick);
        }
    }

    fn step_member(&mut self, m: Pid, to: Vec2, face: f32, gait: Gait, quick: f32) {
        let pos = self.p(m).pos;
        let d = to - pos;
        let dist = d.length();
        let mut target = to;
        if dist > 14.0 {
            // Far from the column: find a proper way there.
            let stale = self.p(m).path.first().is_none_or(|e| (*e - to).length() > 12.0);
            if stale && (self.ticks + m as u64) % 40 == 0 {
                if !self.walk_to(m, to) {
                    self.pm(m).path.clear();
                }
            }
            let p = self.pm(m);
            while let Some(&n) = p.path.last() {
                if (n - pos).length() < 0.7 {
                    p.path.pop();
                } else {
                    target = n;
                    break;
                }
            }
        } else {
            self.pm(m).path.clear();
        }
        let d = target - pos;
        let l = d.length();
        let sp = if gait == Gait::Rides { 6.0 } else if dist > 6.0 { 3.3 * quick } else { 2.7 * quick };
        let s = sp * DT;
        let p = self.pm(m);
        // A captain keeps right up with the host, and so does somebody with a cart horse. Otherwise they would stop and
        // start with every step it takes.
        if l > if gait == Gait::Walks { 0.12 } else { 0.001 } {
            let dir = d / l;
            p.pos += dir * s.min(l);
            p.yaw = turn(p.yaw, dir.x.atan2(dir.y), DT * 8.0);
        } else {
            p.yaw = turn(p.yaw, face, DT * 5.0);
        }
        let np = p.pos;
        if (self.ticks + m as u64) % 8 == 0 && l > 0.12 {
            self.world.tread(np, 0.005);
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

    pub fn defenders(&self, v: usize) -> f32 {
        let vil = &self.villages[v];
        let able = self.able(v).count() as f32;
        able * 0.4 * (0.25 + 0.75 * vil.hearts[vil.realm as usize] / 100.0)
    }

    /// Strength of everybody a realm has sent to win this village, there or in sight of it.
    pub fn pressing(&self, v: usize, realm: u8) -> f32 {
        let c = self.villages[v].c;
        self.hosts.iter().filter(|h| h.realm == realm && (h.order == Order::Village(v as u16, Deed::WinOver) || self.courts(h) == Some(v)) && (h.pos - c).length() < alarm::NOTICE).map(|h| self.might(h)).sum()
    }

    /// What it takes to overawe a village: its people, the weapons on the rack, and the walls.
    pub fn guard_might(&self, v: usize) -> f32 {
        let (n, t) = (self.defence(v), self.town(v));
        let k = (n + n.min(t.weapons() as f32) * 0.4) * (1.0 + if t.guard { t.walls() * 0.8 } else { 0.0 });
        // Nobody opens a gate to those who could not have broken it down.
        if t.shut() { k.max(self.storm(v) * 1.25) } else { k }
    }

    fn change_hands(&mut self, v: usize, realm: u8, by: Pid, how: Won) {
        (self.craft.towns[v].order, self.craft.towns[v].guard) = (None, self.town(v).walled());
        let old = self.villages[v].realm;
        let vil = &mut self.villages[v];
        vil.realm = realm;
        vil.hearts[old as usize] *= 0.4;
        // How it was won is not forgotten.
        let (done, hearts) = how.spec();
        vil.hearts[realm as usize] = hearts;
        for h in vil.hearts.iter_mut().enumerate().filter(|h| h.0 != realm as usize) {
            *h.1 = h.1.min(40.0);
        }
        let (n, c) = (vil.name.clone(), vil.c);
        let folk = vil.folk.clone();
        let day = self.day;
        let who = self.lord_name(realm);
        let new = if self.plays(realm) { "a new lord" } else { &who };
        for p in folk {
            if self.p(p).age(day) > 8.0 {
                self.pm(p).remember(day, format!("{n} came under {new}."));
            }
        }
        self.tell(What::Rule, c, Some(by), &[old, realm], format!("{n} {done} {who}."));
        if how != Won::Joined {
            self.whisper(What::Rule, c, Some(by), realm, format!("The people of {n} are sullen. They may rise if no captain stays with them."));
        }
        self.warn_of_the_end(old);
        self.warn_of_a_victor(realm);
        self.buildings_dirty = true;
    }

    fn host_second(&mut self, id: u32) {
        self.tend_wounds(id);
        let Some(h) = self.host(id) else { return };
        let (realm, posture, order, cap, pos) = (h.realm, h.posture, h.order, h.captain, h.pos);
        let (size, might) = (h.size() as f32, self.might(h));
        let militia = h.militia;
        let marching = !h.path.is_empty();
        let near = self.village_at(pos);
        let winter = self.season() == Season::Winter;
        // Meals.
        if militia.is_none() {
            let hard = if self.hurries(self.host(id).unwrap()) { HUNGER } else { 1.0 };
            let eat = hard * size * 0.8 / DAY * if marching { 1.0 - 0.3 * self.knack(cap, Knack::March) } else { 1.0 };
            // A gentle guest who lends a hand is fed as well.
            let guest = posture == Posture::Gentle && !marching && self.courts(self.host(id).unwrap()).is_some();
            let own = near.filter(|&v| self.villages[v].realm == realm || (guest && self.villages[v].food > self.villages[v].folk.len() as f32 * 2.0));
            if let Some(v) = own.filter(|&v| self.villages[v].food > 10.0) {
                self.villages[v].food -= eat;
            } else {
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
        }
        if let Some(v) = near.filter(|&v| militia.is_none() && !marching && self.villages[v].realm == realm) {
            self.unpack(id, v);
            self.arm(id, v);
            if self.building_site(v) {
                self.learn(cap, Knack::Works, 0.00015);
            }
        } else {
            self.tell_arms(id);
        }
        // Winning a village over.
        if let Some(v) = self.host(id).filter(|_| !marching).and_then(|h| self.courts(h)) {
            if self.villages[v].realm == realm {
                self.host_mut(id).unwrap().order = Order::Hold;
                self.note(id, format!("{} is with us.", self.villages[v].name.clone()));
                return;
            }
            let (guard, might) = (self.guard_might(v), self.pressing(v, realm).max(might));
            let cowed = might > guard && !self.stands(v);
            let speech = 1.0 + 0.6 * self.knack(cap, Knack::Speech);
            // Without an order nobody is attacked. Those who cannot press a village talk to it, which the gentle do best.
            let asked = matches!(order, Order::Village(..));
            let how = if asked || (posture == Posture::Firm && cowed) { posture } else { Posture::Gentle };
            if how == Posture::Gentle || (how == Posture::Firm && cowed) {
                self.learn(cap, Knack::Speech, 0.00012);
            }
            let vil = &mut self.villages[v];
            let own = vil.realm as usize;
            match how {
                Posture::Gentle => {
                    let k = (0.42 + (size / 40.0).min(0.3)) * speech * loyal::PATIENCE * if posture == Posture::Gentle { 1.0 } else { 0.5 };
                    vil.hearts[realm as usize] += k;
                    vil.hearts[own] = (vil.hearts[own] - k * 0.45).max(0.0);
                }
                Posture::Firm => {
                    if cowed {
                        vil.hearts[realm as usize] += speech * loyal::PATIENCE;
                        vil.hearts[own] = (vil.hearts[own] - 1.5 * speech * loyal::PATIENCE).max(0.0);
                    } else {
                        let n = vil.name.clone();
                        self.host_mut(id).unwrap().order = Order::Hold;
                        let stands = self.stands(v);
                        self.note(id, if stands { format!("{n} stands by its lord, and will not be frightened. We must be gentle, or fierce.") } else { format!("{n} laughed at our numbers.") });
                        return;
                    }
                }
                Posture::Fierce => {
                    if !self.hosts.iter().any(|m| m.militia == Some(v as u16)) {
                        self.rise(v, id);
                    }
                    return;
                }
            }
            let vil = &self.villages[v];
            let (mine, theirs) = (vil.hearts[realm as usize], vil.hearts[own]);
            if mine > 45.0 && mine > theirs + 5.0 {
                self.learn(cap, Knack::Speech, 0.06);
                self.change_hands(v, realm, cap, if how == Posture::Gentle { Won::Joined } else { Won::Yielded });
                if let Some(h) = self.host_mut(id) {
                    h.order = Order::Hold;
                }
            }
        }
        // Meeting an enemy.
        if let Order::Attack(t) = order {
            match self.host(t).map(|e| e.pos) {
                None => {
                    self.host_mut(id).unwrap().order = Order::Hold;
                    if militia.is_some() {
                        return self.disband(id);
                    }
                    self.go_back(id);
                }
                Some(e) => {
                    if (e - pos).length() < 11.0 {
                        for x in [id, t] {
                            self.interrupted(x);
                            let h = self.host_mut(x).unwrap();
                            if !h.fighting() {
                                h.state = State::Fighting;
                                h.strength0 = h.size();
                                h.path.clear();
                            }
                        }
                        self.host_mut(t).unwrap().order = Order::Attack(id);
                    } else if (e - pos).length() < 30.0 && !self.host(id).unwrap().fighting() && !self.host(id).unwrap().besieging() {
                        self.volley(id, t);
                        if self.host(t).is_some_and(|h| h.order != Order::Attack(id)) {
                            self.volley(t, id);
                        }
                        if (self.ticks / 20) % 4 == 0 {
                            self.order(id, Order::Attack(t));
                        }
                    } else if !self.host(id).unwrap().fighting() && (self.ticks / 20) % 4 == 0 {
                        self.order(id, Order::Attack(t));
                    }
                }
            }
        }
        if militia.is_some() && !self.host(id).is_some_and(|h| matches!(h.order, Order::Attack(_))) {
            return self.disband(id);
        }
        if self.stand_off(id) {
            return;
        }
        self.outstay(id);
        if !self.plays(realm) && militia.is_none() {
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

    /// Rival hosts in one village do not share the fire. They face each other until one backs down
    /// or loses patience. Returns whether that is what this host is busy with.
    fn stand_off(&mut self, id: u32) -> bool {
        let me = self.host(id).unwrap();
        let v = if me.camped() { self.village_at(me.pos) } else { None };
        let foe = v.and_then(|v| {
            let c = self.villages[v].c;
            let there = |h: &&Host| h.realm != me.realm && h.camped() && h.at(c);
            // Keep to the one already faced, if still there.
            self.hosts.iter().filter(there).max_by_key(|h| (me.facing().is_some_and(|f| f.0 == h.id), h.size()))
        });
        let (Some(v), Some(foe)) = (v, foe) else {
            let h = self.host_mut(id).unwrap();
            if matches!(h.state, State::Facing { .. } | State::Barred(_)) {
                // The way is clear again.
                let then = h.state.then().filter(|_| h.order == Order::Hold && h.path.is_empty());
                h.state = State::Free;
                if let Some(o) = then {
                    self.order(id, o);
                }
            }
            return false;
        };
        let t = me.facing().filter(|f| f.0 == foe.id).map_or(0.0, |f| f.1) + 1.0;
        // Friends in the same village stand together.
        let c = self.villages[v].c;
        let side = |r: u8| self.hosts.iter().filter(|h| h.realm == r && h.camped() && h.at(c)).map(|h| self.might(h)).sum::<f32>();
        let (mine, theirs) = (side(me.realm), side(foe.realm));
        let (stronger, weaker) = (mine >= theirs * 1.5, theirs >= mine * 1.5);
        let owner = self.villages[v].realm;
        // Where the village belongs to neither, whoever came last is the visitor.
        let visitor = owner != me.realm && (owner == foe.realm || (me.halted, foe.id) < (foe.halted, me.id));
        let pressed = self.plays(foe.realm) && foe.posture != Posture::Gentle;
        let attack = if self.plays(me.realm) {
            match me.posture {
                Posture::Gentle => false,
                Posture::Firm => t >= 25.0 && mine >= theirs,
                Posture::Fierce => t >= 2.0,
            }
        } else {
            self.contends() && stronger && t >= 8.0
        };
        let leave = (weaker && t >= if pressed { 3.0 } else { 20.0 }) || (visitor && !stronger && t >= 40.0) || (visitor && t >= 120.0);
        let (foe_id, foe_cap, foe_realm, first) = (foe.id, foe.captain, foe.realm, me.facing().is_none() && foe.facing().is_none());
        let (realm, cap, pos) = (me.realm, me.captain, me.pos);
        let (n, fnm, vn) = (self.p(cap).full(), self.p(foe_cap).full(), self.villages[v].name.clone());
        let to = &[realm, foe_realm];
        let day = self.day;
        let h = self.host_mut(id).unwrap();
        h.state = State::Facing { foe: foe_id, secs: t, then: h.state.then() };
        if first {
            let (me, foe) = (self.host(id).unwrap().state.then().is_some(), self.host(foe_id).unwrap().state.then().is_some());
            let text = match (me, foe) {
                (true, false) => format!("{fnm} bars the way through {vn} to {n}."),
                (false, true) => format!("{n} bars the way through {vn} to {fnm}."),
                _ => format!("{n} and {fnm} have drawn up their hosts across the green in {vn}."),
            };
            self.tell(What::Clash, pos, Some(foe_cap), to, text);
        }
        if attack {
            self.tell(What::Clash, pos, Some(cap), to, format!("{n} has lost patience and attacks {fnm} in {vn}."));
            self.interrupted(id);
            self.order(id, Order::Attack(foe_id));
            return true;
        }
        if leave {
            let home = self.nearest_on_foot(pos, |o| o != v && self.villages[o].realm == realm);
            if let Some(o) = home {
                self.order(id, Order::Village(o as u16, Deed::Visit));
                let weary = self.ticks + 3_000;
                let h = self.host_mut(id).unwrap();
                if !h.path.is_empty() {
                    h.state = State::Yielding;
                    h.think = h.think.max(150.0);
                    h.weary = weary;
                    self.tell(What::Clash, pos, Some(cap), to, format!("{n} has backed down and left {vn} to {fnm}."));
                    self.pm(cap).remember(day, format!("Backed down before {fnm} in {vn}."));
                    self.pm(cap).mood = (self.p(cap).mood - 8.0).max(5.0);
                    return true;
                }
            } else if !self.plays(realm) && self.holdings(realm) == 0 {
                return false; // nowhere left to go: they lay down the banner instead
            }
        }
        true
    }

    /// Villagers take up arms against a fierce host.
    pub(super) fn rise(&mut self, v: usize, foe: u32) {
        let n = self.defenders(v).ceil() as usize;
        let own = self.villages[v].realm;
        let day = self.day;
        let lead = self.villages[v].folk.iter().copied().filter(|&p| self.p(p).host.is_none() && (18.0..56.0).contains(&self.p(p).age(day))).max_by(|&a, &b| self.p(a).skill.total_cmp(&self.p(b).skill));
        let (Some(lead), true) = (lead, n > 1) else {
            let cap = self.host(foe).unwrap().captain;
            let r = self.host(foe).unwrap().realm;
            return self.change_hands(v, r, cap, Won::Seized);
        };
        let h = self.new_host(own, lead);
        self.host_mut(h).unwrap().militia = Some(v as u16);
        self.muster_militia(h, v, n);
        let (c, name) = (self.villages[v].c, self.villages[v].name.clone());
        self.host_mut(h).unwrap().pos = c;
        self.host_mut(h).unwrap().order = Order::Attack(foe);
        let fr = self.host(foe).unwrap().realm;
        let gear: Vec<Make> = self.host(h).unwrap().members.iter().filter_map(|&p| self.gear(p)).collect();
        let with = if gear.is_empty() { String::new() } else { format!(", with {} from the smithy", craft::listed(&gear)) };
        self.tell(What::Clash, c, Some(lead), &[own, fr], format!("The people of {name} have taken up arms{with}."));
    }

    fn muster_militia(&mut self, h: u32, v: usize, n: usize) {
        // Those who know how come first.
        let mut c: Vec<Pid> = self.able(v).filter(|&p| !self.p(p).is(Trait::Timid)).collect();
        c.sort_by(|&a, &b| self.prowess(b).total_cmp(&self.prowess(a)));
        c.truncate(n);
        for p in c {
            self.enlist(h, p);
        }
        for p in self.host(h).unwrap().members.clone() {
            let bows = self.bow_room(self.host(h).unwrap());
            let m = self.take_weapon(v, self.hand_for(p).map(|w| w.0), bows);
            self.set_gear(p, m);
        }
        let hm = self.host_mut(h).unwrap();
        hm.strength0 = hm.size();
    }

    fn fight(&mut self, id: u32) {
        let h = self.host(id).unwrap();
        let Order::Attack(foe) = h.order else {
            self.host_mut(id).unwrap().state = State::Free;
            return;
        };
        let Some(e) = self.host(foe) else {
            let hm = self.host_mut(id).unwrap();
            hm.state = State::Free;
            hm.order = Order::Hold;
            return;
        };
        // A captain with followers left stands behind them, and is only struck by those who get that far.
        let (safe, theirs) = (self.shielded(h), self.shielded(e).then_some(e.captain));
        let enemies: Vec<(Pid, Vec2)> = e.members.iter().chain([&e.captain]).map(|&m| (m, self.p(m).pos)).collect();
        let ours: Vec<Pid> = h.members.iter().copied().chain([h.captain]).collect();
        let cap = h.captain;
        let mid = |l: &[Pid]| l.iter().map(|&m| self.p(m).pos).sum::<Vec2>() / l.len().max(1) as f32;
        let (us, them) = (mid(&h.members), mid(if e.members.is_empty() { std::slice::from_ref(&e.captain) } else { &e.members }));
        let away = (us - them).normalize_or((self.p(cap).pos - them).normalize_or(Vec2::X));
        // As far back as there is room for.
        let post = [8.0, 6.0, 4.0, 2.0].into_iter().map(|k| us + away * k).find(|&p| self.world.walkable(p)).unwrap_or(us);
        let fierce = h.posture == Posture::Fierce || e.posture == Posture::Fierce;
        let trained = (if h.militia.is_some() { 0.8 } else { 1.1 }) * (1.0 + 0.3 * self.knack(cap, Knack::Battle));
        let mut hits = vec![];
        for &m in &ours {
            let p = self.p(m);
            let far = |a: &(Pid, Vec2)| (a.1 - p.pos).length() + if theirs == Some(a.0) { 7.0 } else { 0.0 };
            let Some(&(t, tp)) = enemies.iter().min_by(|a, b| far(a).total_cmp(&far(b))) else { break };
            let d = tp - p.pos;
            let l = d.length();
            let brave = if p.is(Trait::Brave) { 1.25 } else { 1.0 };
            // The captain makes for the place behind the line, but in a wide arc round any enemy.
            let retreat = Some(post - p.pos).filter(|d| m == cap && safe && (d.length() > 0.8 || l < 7.0)).map(|to| {
                let dir = to.normalize_or_zero() - d.normalize_or_zero() * ((8.0 - l) * 0.4).max(0.0);
                let step = |dir: Vec2| p.pos + dir.normalize_or_zero() * 3.2 * DT;
                [dir, -d, dir.perp(), -dir.perp()].into_iter().map(step).find(|&n| self.world.walkable(n)).unwrap_or(p.pos)
            });
            let swing = (self.ticks + m as u64 * 7) % 24 == 0;
            let arms = self.gear(m).map(|g| g.spec());
            let bow = arms.as_ref().and_then(|a| a.shot).filter(|s| l > 3.0 && l < s.spec().range);
            let harm = arms.map_or(1.0, |a| a.harm);
            let keen = 1.0 + 0.25 * self.knack(m, Knack::Arms);
            let q = self.pm(m);
            q.task.kind = Kind::Fight;
            q.yaw = turn(q.yaw, d.x.atan2(d.y), DT * 9.0);
            if m == cap && safe {
                q.pos = retreat.unwrap_or(q.pos);
            } else if bow.is_none() && l > 1.25 {
                q.pos += d / l * 2.6 * DT;
            }
            if let Some(s) = bow {
                if (self.ticks + m as u64 * 7) % 50 == 0 {
                    self.loose(m, 1.3, s, t, fierce);
                }
            } else if l <= 1.25 && swing {
                hits.push((t, self.rng.range(4.0, 17.0) * trained * brave * harm * keen));
            }
        }
        let at = self.host(id).unwrap().pos;
        if self.ticks % 20 == 0 {
            self.learn(cap, Knack::Battle, 0.002);
            for &m in ours.iter().filter(|&&m| m != cap) {
                self.learn(m, Knack::Arms, 0.002);
            }
        }
        for (t, dmg) in hits {
            if self.p(t).host == Some(foe) {
                let dmg = self.blunted(t, dmg);
                self.hurt(t, dmg, fierce);
            }
        }
        let Some(e) = self.host(foe) else { return self.after_fight(id, None, at) };
        if e.size() * 5 < e.strength0 * 2 || e.size() <= 2 {
            self.after_fight(id, Some(foe), at);
        }
    }

    /// Swords down, and back into line.
    pub(super) fn at_ease(&mut self, id: u32, at: Vec2) {
        let Some(h) = self.host(id) else { return };
        for m in h.members.clone().into_iter().chain([h.captain]) {
            self.pm(m).task.kind = Kind::March;
        }
        let h = self.host_mut(id).unwrap();
        h.state = State::Free;
        h.path.clear();
        h.trail.clear();
        h.trail.push_front(at);
    }

    fn after_fight(&mut self, id: u32, loser: Option<u32>, at: Vec2) {
        let Some(h) = self.host(id) else { return };
        let (realm, cap, mine) = (h.realm, h.captain, h.militia);
        let lost_v = loser.and_then(|l| self.host(l)).and_then(|l| l.militia);
        let cn = self.p(cap).full();
        let mut to = vec![realm];
        self.at_ease(id, at);
        self.host_mut(id).unwrap().order = Order::Hold;
        if let Some(l) = loser.and_then(|l| self.host(l)) {
            let (lr, lid, ln) = (l.realm, l.id, self.p(l.captain).full());
            to.push(lr);
            self.tell(What::Clash, at, Some(cap), &to, format!("{cn} drove off {ln}."));
            let beaten = self.host(lid).unwrap().captain;
            self.blooded(id, lid);
            self.learn(cap, Knack::Battle, 0.09);
            self.learn(beaten, Knack::Battle, 0.04);
            if self.host(lid).unwrap().regular() && self.p(beaten).dead.is_none() {
                let day = self.day;
                self.toil.beaten.insert(beaten, day);
                // They stay in the retinue, to be called again.
                if lr == self.first() && !self.waits(beaten) {
                    self.saga.waiting.push(beaten);
                }
                self.pm(beaten).remember(day, format!("Was beaten by {cn}, and has to rest before leading again."));
            }
            self.drop_all(lid);
            self.disband(lid);
        }
        self.claim(id, at, &to);
        if let Some(v) = lost_v {
            self.change_hands(v as usize, realm, cap, Won::Taken);
        }
        if mine.is_some() {
            return self.disband(id);
        }
        self.go_back(id);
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
