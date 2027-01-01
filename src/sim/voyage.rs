//! What goes with the player from one island to the next: the retinue, its families, and the memory of those who are gone.
use super::*;
use crate::isle::Shape;

/// From this age a captain stays behind when the others sail.
pub const SETTLES: f32 = 55.0;
/// So many captains there is room for on the boats.
pub const BERTHS: usize = 8;

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum End { Fell, Died, Settled, Steward }

/// A line in the roll of honour.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Line {
    pub name: String,
    pub what: String,  // "renowned fighter"
    pub place: String, // the village nearest to where it happened
    pub isle: u16,     // counted from nought
    pub age: u16,
    pub end: End,
}

/// An island that has been left behind.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Isle {
    pub seed: u32,
    pub home: String,
    pub years: f32,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Saga {
    pub isles: Vec<Isle>,
    /// Captains without a host, who wait to be called upon.
    pub waiting: Vec<Pid>,
    pub roll: Vec<Line>,
    pub peace: bool,
}

/// Somebody on the way to a new land.
pub(super) struct Mate {
    p: Person,
    skills: Option<Vec<f32>>,
    kit: Option<Vec<Shop>>,
    captain: bool,
}
pub struct Crew {
    pub(super) saga: Saga,
    pub(super) chart: Chart,
    pub(super) families: Vec<Vec<Mate>>, // that of the leader first, and the captain first in each
    sworn: Vec<(Pid, Pid)>, // which of them follow whom
    day: f32,
}

impl Sim {
    /// How the other lords behave. Peace turns rivals into neighbours.
    pub fn temper(&self) -> Rivals {
        if self.saga.peace && matches!(self.rivals, Rivals::Contested | Rivals::War) { Rivals::Neighbourly } else { self.rivals }
    }
    pub(super) fn waits(&self, id: Pid) -> bool {
        self.saga.waiting.contains(&id)
    }
    /// "renowned fighter and pathfinder", "seasoned speaker", or just "captain".
    pub fn repute(&self, id: Pid) -> String {
        if let Some(r) = self.renown(id) {
            return format!("renowned {r}");
        }
        let best = Knack::ALL.into_iter().max_by(|&a, &b| self.knack(id, a).total_cmp(&self.knack(id, b))).unwrap();
        if self.knack(id, best) >= 0.25 { format!("{} {}", captain::rank_name(self.knack(id, best)), best.spec().who) } else { "captain".into() }
    }

    fn line(&self, id: Pid, end: End) -> Line {
        let p = self.p(id);
        let near = self.villages.iter().min_by(|a, b| (a.c - p.pos).length().total_cmp(&(b.c - p.pos).length())).unwrap();
        Line { name: p.full(), what: self.repute(id), place: near.name.clone(), isle: self.saga.isles.len() as u16, age: p.age(self.day) as u16, end }
    }
    pub(super) fn leads_for_player(&self, id: Pid) -> bool {
        self.p(id).captain && self.p(id).host.and_then(|h| self.host(h)).is_some_and(|h| h.realm == self.first() && h.regular())
    }
    /// Fit to take command.
    pub fn fit_to_lead(&self, id: Pid) -> bool {
        self.p(id).health >= 60.0 && self.p(id).dead.is_none() && self.p(id).host.is_none() && self.resting(id).is_none()
    }
    /// What keeps a captain of the retinue from taking command.
    pub fn ailment(&self, id: Pid) -> Option<String> {
        if self.p(id).health < 60.0 {
            return Some("healing from wounds".into());
        }
        self.resting(id).map(|d| format!("getting over a lost battle, {} to go", if d > 1.0 { "less than two days" } else { "less than a day" }))
    }
    /// Up to 0.1.9 captains who lost their host in battle were forgotten. The Chronicle still knows them.
    pub fn find_lost_captains(&mut self) {
        let first = self.first();
        let mut lost = vec![];
        for e in self.events.iter().filter(|e| e.what == What::Clash && e.heard.concerns(first)) {
            let Some((_, name)) = e.text.split_once(" drove off ") else { continue };
            // One of the two was ours, and it was not the one who won.
            if e.who.is_none_or(|w| self.realm_of(w) == first) {
                continue;
            }
            let led = |p: &Person| p.log.iter().any(|l| l.0 <= e.day && ["Was named a captain", "Took up the captain", "Took command"].iter().any(|t| l.1.starts_with(t)));
            lost.extend(self.live.iter().copied().filter(|&i| {
                let p = self.p(i);
                p.host.is_none() && self.realm_of(i) == first && !self.waits(i) && self.spy(i).is_none() && p.full() == name.trim_end_matches('.') && led(p)
            }));
        }
        for p in lost {
            if !self.waits(p) {
                self.saga.waiting.push(p);
            }
        }
    }
    /// Called while the captain is still in command.
    pub(super) fn enrol(&mut self, id: Pid, end: End) {
        if self.leads_for_player(id) || self.waits(id) {
            let l = self.line(id, end);
            self.saga.roll.push(l);
            self.saga.waiting.retain(|&w| w != id);
        }
    }

    /// A captain of the retinue comes to a village of yours and takes command there.
    pub fn call_up(&mut self, id: Pid, v: usize) -> Option<u32> {
        if !self.waits(id) || !self.fit_to_lead(id) {
            return None;
        }
        self.saga.waiting.retain(|&w| w != id);
        let h = self.new_host(self.first(), id);
        let (c, day) = (self.villages[v].c, self.day);
        let at = c + vec2(4.5, 0.0);
        let host = self.host_mut(h).unwrap();
        (host.pos, host.trail, host.food) = (at, VecDeque::from([at]), 12.0);
        let p = self.pm(id);
        (p.captain, p.pos, p.prev) = (true, at, at);
        p.remember(day, "Took command of a host again.");
        let (n, vn) = (self.p(id).full(), self.villages[v].name.clone());
        self.tell(What::Rule, at, Some(id), &[self.first()], format!("{n} has answered your call, and takes command in {vn}."));
        self.rejoin(h);
        Some(h)
    }

    /// The other lords lay down their arms against the player, and against each other.
    pub fn make_peace(&mut self) {
        if self.saga.peace {
            return;
        }
        self.saga.peace = true;
        if !matches!(self.rivals, Rivals::Contested | Rivals::War) {
            return;
        }
        self.lords.clear();
        let played = self.played.clone();
        for h in self.hosts.iter_mut().filter(|h| !played.contains(&h.realm) && h.regular()) {
            (h.order, h.posture, h.state) = (Order::Hold, Posture::Gentle, State::Free);
            h.path.clear();
        }
        let c = self.villages.iter().find(|v| v.realm == self.first()).map_or(vec2(SIZE, SIZE) * 0.5, |v| v.c);
        self.tell(What::Rule, c, None, &[self.first()], "The other lords have made peace with you.".into());
    }

    /// Captains who would sail, the most experienced first, and those who would stay behind.
    pub fn retinue(&self) -> (Vec<Pid>, Vec<Pid>) {
        let mut all: Vec<Pid> = self.banners(self.first()).map(|h| h.captain).chain(self.saga.waiting.iter().copied()).collect();
        all.sort_by(|&a, &b| self.experience(b).total_cmp(&self.experience(a)).then(a.cmp(&b)));
        let (mut go, mut stay): (Vec<Pid>, Vec<Pid>) = all.into_iter().partition(|&c| self.p(c).age(self.day) < SETTLES);
        if go.is_empty() && !stay.is_empty() {
            // Somebody has to.
            let young = (0..stay.len()).min_by(|&a, &b| self.p(stay[a]).age(self.day).total_cmp(&self.p(stay[b]).age(self.day))).unwrap();
            go.push(stay.remove(young));
        }
        if go.len() > BERTHS {
            stay.extend(go.split_off(BERTHS));
        }
        (go, stay)
    }
    /// Those at home who come along with a captain: a partner, and children who are not grown.
    pub fn household(&self, captain: Pid) -> Vec<Pid> {
        let here = |&i: &Pid| self.p(i).dead.is_none();
        let q = self.p(captain);
        let mate = q.spouse.filter(here);
        let mut l: Vec<Pid> = mate.into_iter().collect();
        for &c in q.children.iter().chain(mate.iter().flat_map(|&m| &self.p(m).children)) {
            if here(&c) && self.p(c).age(self.day) < 16.0 && !l.contains(&c) {
                l.push(c);
            }
        }
        l
    }
    /// A land number for the next island, of another kind than this one.
    pub fn course(&self, k: u32) -> u32 {
        let (now, was) = (self.world.seed, Shape::of(self.world.seed));
        let mut r = Rng::new(now as u64 * 977 + self.saga.isles.len() as u64 * 31 + k as u64 * 7 + 3);
        loop {
            let s = r.below(10_000) as u32;
            if s != now && Shape::of(s) != was && !self.saga.isles.iter().any(|i| i.seed == s) {
                return s;
            }
        }
    }

    /// Leave for a new island. The land that is left stays as it is.
    pub fn set_sail(&self, seed: u32, rivals: Rivals, lead: Option<Pid>) -> Sim {
        self.cast_off(seed, rivals, lead, None, Chart::default())
    }
    /// Leave for another island on the chart. The steward stays, and looks after this one.
    pub fn sail_to(&self, isle: usize, lead: Option<Pid>, steward: Option<Pid>) -> Sim {
        let mut chart = self.chart.clone();
        let here = chart.here as usize;
        chart.isles[here].steward = steward.map(|s| chart::Steward { name: self.p(s).full(), what: self.repute(s), age: self.p(s).age(self.day), skill: self.stewardship(s) });
        chart.here = isle as u8;
        self.cast_off(chart.isles[isle].seed, self.rivals, lead.filter(|l| Some(*l) != steward), steward, chart)
    }
    fn cast_off(&self, seed: u32, rivals: Rivals, lead: Option<Pid>, steward: Option<Pid>, chart: Chart) -> Sim {
        let (mut go, mut stay) = self.retinue();
        go.retain(|&c| Some(c) != steward);
        stay.retain(|&c| Some(c) != steward);
        if let Some(k) = lead.and_then(|l| go.iter().position(|&g| g == l)) {
            let l = go.remove(k);
            go.insert(0, l);
        }
        let mut saga = self.saga.clone();
        let home = match go.first() {
            Some(&c) => self.villages[self.p(c).village as usize].name.clone(),
            None => self.villages[0].name.clone(),
        };
        saga.isles.push(Isle { seed: self.world.seed, home, years: self.day / YEAR });
        (saga.waiting, saga.peace) = (vec![], false);
        let mut aboard: Vec<Pid> = vec![];
        let mut families = vec![];
        // The captains, and then their veterans, each with those at home.
        let veterans: Vec<(Pid, Pid)> = go.iter().flat_map(|&c| self.sail_along(c).into_iter().map(move |m| (m, c))).filter(|m| !go.contains(&m.0)).collect();
        for c in go.iter().copied().chain(veterans.iter().map(|m| m.0)) {
            let who: Vec<Pid> = [c].into_iter().chain(self.household(c)).filter(|i| !aboard.contains(i) && Some(*i) != steward && (*i == c || !go.contains(i))).collect();
            aboard.extend(&who);
            // Two captains who are married share a house, whoever of them comes first.
            let with = self.p(c).spouse.and_then(|s| families.iter().position(|f: &Vec<Mate>| f.iter().any(|m| m.p.id == s)));
            let l: Vec<Mate> = who.into_iter().map(|i| Mate { p: self.p(i).clone(), skills: self.skills.get(&i).cloned(), kit: self.shops.kit.get(&i).cloned(), captain: go.contains(&i) }).collect();
            match with {
                Some(k) => families[k].extend(l),
                None if !l.is_empty() => families.push(l),
                None => {}
            }
        }
        saga.roll.extend(stay.iter().filter(|c| !aboard.contains(c)).map(|&c| self.line(c, End::Settled)));
        saga.roll.extend(steward.map(|c| self.line(c, End::Steward)));
        Sim::found(self.first(), seed, rivals, Some(Crew { saga, chart, families, sworn: veterans, day: self.day }))
    }

    /// The crew comes ashore and settles in its first village.
    pub(super) fn step_ashore(&mut self, crew: Crew, v: usize) {
        let mut new: std::collections::BTreeMap<Pid, Pid> = Default::default();
        let (day, back) = (self.day, crew.day - self.day);
        let (c, vn) = (self.villages[v].c, self.villages[v].name.clone());
        let isle = self.saga.isles.last().map_or(String::new(), |i| i.home.clone());
        for f in &crew.families {
            let k = if f.len() > 4 { BKind::Longhouse } else { BKind::Cottage };
            let home = match self.plot(v, k.half(), 13.0, 60.0, 3.5, true) {
                Some((p, d)) => self.put(v, k, p, d, 1.0),
                // No room for another house: move in where there are fewest.
                None => self.villages[v].buildings.iter().copied().filter(|&b| self.buildings[b as usize].kind.is_home()).min_by_key(|&b| self.buildings[b as usize].folk.len()).unwrap(),
            };
            for m in f {
                let id = self.spawn(v, home, m.p.female, m.p.age(crew.day), m.p.sur.clone());
                new.insert(m.p.id, id);
                let p = self.pm(id);
                p.name = m.p.name.clone();
                (p.traits, p.skill, p.health, p.mood) = (m.p.traits, m.p.skill, m.p.health.max(80.0), m.p.mood.max(55.0));
                (p.skin, p.hair, p.cloth) = (m.p.skin, m.p.hair, m.p.cloth);
                p.log = m.p.log.iter().map(|(d, s)| (d - back, s.clone())).collect();
                p.remember(day, format!("Left the land of {isle}, and came ashore at {vn}."));
                if let Some(s) = &m.skills {
                    self.skills.insert(id, s.clone());
                }
                if let Some(k) = &m.kit {
                    self.shops.kit.insert(id, k.clone());
                }
                if m.captain {
                    self.saga.waiting.push(id);
                }
            }
        }
        // Who they are to each other. Those who stayed behind are only in their stories.
        for m in crew.families.iter().flatten() {
            let id = new[&m.p.id];
            let to = |o: &Pid| new.get(o).copied();
            let parents = m.p.parents.and_then(|[a, b]| Some([to(&a)?, to(&b)?]));
            let p = &mut self.people[id as usize];
            p.spouse = m.p.spouse.as_ref().and_then(to);
            p.children = m.p.children.iter().filter_map(to).collect();
            p.parents = parents;
            p.bonds = m.p.bonds.iter().filter_map(|(o, k)| Some((to(o)?, *k))).collect();
            if p.age(day) >= 14.0 {
                let j = self.wanted_job(v);
                self.set_job(id, j);
            }
        }
        self.band.sworn = crew.sworn.iter().map(|(m, c)| (new[m], new[c])).collect();
        let n = self.saga.waiting.len();
        let who = if n == 1 { "a captain".to_string() } else { format!("{n} captains") };
        let at = self.chart.isle().map_or(vn.clone(), |i| format!("{vn} on {}", i.name));
        self.tell(What::Rule, c, None, &[self.first()], format!("You have come ashore at {at} with {who}, and {} people in all.", new.len()));
        let more = self.bring_boons(v);
        if let Some(&lead) = self.saga.waiting.first() {
            if let Some(h) = self.call_up(lead, v) {
                self.muster(h, v, 10 + more);
            }
        }
    }

    /// The lords of later islands have had more time: more villages, and captains who know their work.
    pub(super) fn seasoned_lords(&mut self) {
        let level = self.saga.isles.len();
        if self.chart.on() && level > 0 {
            return self.settle_in();
        }
        if level == 0 || self.rivals == Rivals::None {
            return;
        }
        let n = self.villages.len();
        // A third of the land is always free to begin with.
        for _ in 0..level.min(3) {
            for realm in (1..REALMS as u8).filter(|&r| !self.plays(r)).collect::<Vec<_>>() {
                if self.holdings(0) <= n.div_ceil(3) {
                    break;
                }
                let Some(home) = (0..n).find(|&v| self.villages[v].realm == realm) else { continue };
                let c = self.villages[home].c;
                let next = self.nearest(c, |v| self.villages[v].realm == 0);
                if let Some(v) = next {
                    self.villages[v].realm = realm;
                    self.villages[v].hearts = [10.0; REALMS];
                    self.villages[v].hearts[realm as usize] = 66.0;
                }
            }
        }
        let theirs: Vec<Pid> = self.hosts.iter().filter(|h| h.realm > 0 && !self.plays(h.realm)).map(|h| h.captain).collect();
        for c in theirs {
            let l = Knack::ALL.iter().map(|_| (level as f32 * self.rng.range(0.06, 0.16)).min(0.6)).collect();
            self.skills.insert(c, l);
        }
    }
}
