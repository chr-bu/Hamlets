//! How the other lords think in a contested land. Each has a strategy, looked over every few seconds:
//! what threatens them, whom they fear most, what is worth having and whether they have the strength
//! for it. What they settle on becomes a campaign, and the tactics of a campaign are its own:
//! gathering several hosts, marching together, choosing between pressure and force, striking at one
//! enemy at a time, and turning back when it was a bad idea.
//! None of this is saved. A lord makes new plans soon after a land is loaded.
use super::hosts::TOWN;
use super::*;

/// What sets the four apart.
struct Nature {
    war: f32,    // taste for villages that belong to somebody
    free: f32,   // taste for villages that do not
    prey: f32,   // taste for places left without a host nearby
    margin: f32, // how much stronger they want to be before they march
    host: usize, // people they like to have behind a captain
    busy: usize, // campaigns they like to have going, besides the usual
    seats: usize, // villages they fortify, besides one for every four they hold
}

fn nature(realm: u8) -> Nature {
    match realm {
        1 => Nature { war: 12.0, free: 7.0, prey: 14.0, margin: 1.2, host: 16, busy: 0, seats: 1 },  // Hamlet does a little of everything
        2 => Nature { war: 22.0, free: 0.0, prey: 8.0, margin: 1.1, host: 17, busy: 1, seats: 0 },   // Macbeth conquers
        3 => Nature { war: 0.0, free: 14.0, prey: 6.0, margin: 1.35, host: 15, busy: 0, seats: 1 },  // Portia settles, and holds what she has
        _ => Nature { war: 8.0, free: 4.0, prey: 26.0, margin: 1.2, host: 14, busy: 0, seats: 1 },   // Iago waits for a door left open
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Aim {
    Win(usize),
    Relieve(usize),
}
impl Aim {
    fn place(self) -> usize {
        match self { Aim::Win(v) | Aim::Relieve(v) => v }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Stage { Gather, March, Strike }

#[derive(Clone, Debug)]
pub struct Campaign {
    pub aim: Aim,
    pub hosts: Vec<u32>,
    pub rally: usize,
    pub stage: Stage,
    pub time: f32, // seconds in this stage
    pub quiet: f32, // seconds without an enemy in sight
}

#[derive(Default, Clone)]
pub struct Lord {
    pub plans: Vec<Campaign>,
    /// The realm this lord fears most.
    pub foe: u8,
    /// No new campaigns before this tick.
    pub rest: u64,
    /// Villages that were too much for them, and until when to leave them be.
    shy: Vec<(usize, u64)>,
}

const SIGHT: f32 = 46.0;

impl Sim {
    pub(super) fn tick_lords(&mut self) {
        if !self.contends() {
            return;
        }
        self.lords.resize(REALMS, Lord::default());
        for realm in (1..REALMS as u8).filter(|&r| !self.plays(r)).collect::<Vec<_>>() {
            let t = self.ticks + realm as u64 * 7;
            if t % 20 != 0 || self.holdings(realm) == 0 {
                continue;
            }
            // Taken out while it is worked on, so that it can look at the rest of the land.
            let mut lord = std::mem::take(&mut self.lords[realm as usize]);
            for h in self.hosts.iter_mut().filter(|h| h.realm == realm) {
                h.think = (h.think - 1.0).max(0.0);
            }
            if t % 100 == 0 {
                self.strategy(realm, &mut lord);
            }
            let mut won = false;
            lord.plans.retain_mut(|c| {
                let on = self.tactics(realm, c, &mut lord.shy);
                won |= !on && matches!(c.aim, Aim::Win(v) if self.villages[v].realm == realm);
                on
            });
            if won {
                // Time to settle in. The first villages of a young land are taken in one go.
                lord.rest = self.ticks + if self.holdings(realm) < 4 { 2_400 } else { 9_000 };
            }
            self.lords[realm as usize] = lord;
        }
    }

    // ----------------------------------------------------------------- strategy
    fn strategy(&mut self, realm: u8, lord: &mut Lord) {
        let nat = nature(realm);
        let now = self.ticks;
        lord.shy.retain(|s| s.1 > now);
        lord.foe = self.most_feared(realm);
        self.new_captains(realm);
        let own: Vec<usize> = (0..self.villages.len()).filter(|&v| self.villages[v].realm == realm).collect();

        // First of all, what is under threat.
        let mut danger: Vec<(f32, usize)> = own.iter().map(|&v| (self.menace(v), v)).filter(|d| d.0 > 0.0).collect();
        danger.sort_by(|a, b| b.0.total_cmp(&a.0));
        for &(foe, v) in &danger {
            let there: f32 = lord.plans.iter().filter(|c| c.aim == Aim::Relieve(v)).map(|c| self.strength(&c.hosts)).sum();
            if there >= foe * 1.15 {
                continue;
            }
            // Whoever is nearest goes, even if that spoils something else.
            let c = self.villages[v].c;
            let mut near: Vec<(f32, u32)> = self.banners(realm)
                .filter(|h| !h.fighting() && h.weary <= self.ticks && (h.pos - c).length() < 330.0)
                .filter(|h| !lord.plans.iter().any(|p| p.hosts.contains(&h.id) && match (p.aim, p.stage) {
                    (Aim::Relieve(_), _) | (_, Stage::Strike) => true,
                    // On the road already: only called back from close by.
                    (_, Stage::March) => (h.pos - c).length() > 140.0,
                    _ => false,
                }))
                .map(|h| ((h.pos - c).length(), h.id)).collect();
            near.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut go = vec![];
            for (_, h) in near {
                if there + self.strength(&go) >= foe * 1.25 {
                    break;
                }
                go.push(h);
            }
            if go.is_empty() || there + self.strength(&go) + self.defenders(v) * 0.5 < foe * 0.75 {
                continue; // nothing to be done for it but walls
            }
            lord.plans.iter_mut().for_each(|p| p.hosts.retain(|h| !go.contains(h)));
            match lord.plans.iter_mut().find(|p| p.aim == Aim::Relieve(v)) {
                Some(p) => p.hosts.extend(go),
                None => lord.plans.push(Campaign { aim: Aim::Relieve(v), hosts: go, rally: v, stage: Stage::March, time: 0.0, quiet: 0.0 }),
            }
        }
        self.strongholds(realm, &own, &danger, nat.seats);

        // Then everybody without a task: some are fit to march, the others see to that first.
        // Nobody walks out of a stand-off on a whim.
        let idle: Vec<u32> = self.banners(realm).filter(|h| !h.fighting() && h.facing().is_none() && !lord.plans.iter().any(|p| p.hosts.contains(&h.id))).map(|h| h.id).collect();
        let want = (nat.host as f32 + self.day / YEAR * 5.0).min(28.0) as usize;
        let mut ready = vec![];
        for h in idle {
            if self.fit(h, want) || !self.make_ready(h, want, &own) {
                ready.push(h);
            }
        }
        // A few things at a time, and a rest in between.
        // Content with a third of the land: nobody swallows it whole, and there is always a way back.
        // In a war they want half of it, and a last hamlet is worth a campaign to those who have even that.
        // Nor does anybody set out in winter.
        let share = if self.deadly() { self.villages.len() / 2 } else { self.villages.len() / 3 };
        let full = own.len() >= share + nat.busy;
        let room = if self.season() == Season::Winter || full && !self.deadly() { 0 } else if full { 1 } else { 1 + own.len() / 4 + nat.busy };
        while !ready.is_empty() && now >= lord.rest && lord.plans.iter().filter(|p| matches!(p.aim, Aim::Win(_))).count() < room {
            let Some(c) = self.choose(realm, lord, &ready, &nat, full) else { break };
            ready.retain(|h| !c.hosts.contains(h));
            if let (Aim::Win(v), true) = (c.aim, c.hosts.len() > 1) {
                let to = self.villages[v].realm;
                if to > 0 {
                    let (n, at) = (self.villages[v].name.clone(), self.villages[c.rally].c);
                    self.whisper(What::Clash, at, None, to, format!("Travellers say that {} is gathering hosts in {}, and means to march on {n}.", self.lord_name(realm), self.villages[c.rally].name));
                }
            }
            lord.plans.push(c);
        }
        // With nothing better to do, stand where trouble is most likely.
        for h in ready {
            if let Some(v) = self.post(h, &own) {
                self.send(h, Order::Village(v as u16, Deed::Visit), Posture::Gentle);
            }
        }
    }

    /// The strongest other realm. When one holds a third of the land, that is everybody's concern.
    fn most_feared(&self, realm: u8) -> u8 {
        let weight = |r: u8| {
            let arms: f32 = self.banners(r).map(|h| self.might(h)).sum();
            self.holdings(r) as f32 * 10.0 + arms * 0.4
        };
        (1..REALMS as u8).filter(|&r| r != realm && self.holdings(r) > 0).max_by(|&a, &b| weight(a).total_cmp(&weight(b))).unwrap_or(0)
    }

    /// How many beaten captains of this realm are still resting at home.
    pub(super) fn recovering(&self, realm: u8) -> usize {
        self.toil.beaten.keys().filter(|&&p| self.resting(p).is_some() && self.p(p).dead.is_none() && self.p(p).host.is_none() && self.realm_of(p) == realm).count()
    }
    fn new_captains(&mut self, realm: u8) {
        // Whoever was beaten keeps their place while they rest, so that a victory is worth something.
        if self.captains(realm) + self.recovering(realm) >= self.captain_limit(realm).min(5) {
            return;
        }
        // From the village with most hands to spare.
        let v = (0..self.villages.len()).filter(|&v| self.villages[v].realm == realm).filter(|&v| self.loyal(v)).max_by_key(|&v| self.able(v).count());
        if let Some(v) = v.filter(|&v| self.able(v).count() >= 14) {
            if let Some(h) = self.raise_captain(v, realm) {
                self.muster(h, v, 6);
            }
        }
    }

    pub fn strength(&self, hosts: &[u32]) -> f32 {
        hosts.iter().filter_map(|&h| self.host(h)).map(|h| self.might(h)).sum()
    }

    /// The strength of hosts that are in a village to take it, or near and on their way there.
    fn menace(&self, v: usize) -> f32 {
        let (c, realm) = (self.villages[v].c, self.villages[v].realm);
        self.hosts.iter().filter(|h| h.realm != realm && h.regular()).filter(|h| {
            let d = (h.pos - c).length();
            let bound = h.path.first().is_some_and(|e| (*e - c).length() < TOWN);
            let here = d < 32.0 && (h.besieging() || h.fighting() || h.posture != Posture::Gentle || h.order == Order::Village(v as u16, Deed::WinOver));
            here || (bound && d < 170.0 && (h.posture != Posture::Gentle || h.order == Order::Village(v as u16, Deed::WinOver)))
        }).map(|h| self.might(h)).sum()
    }

    /// Enemy hosts close to a place, the people of the village itself included if they have risen.
    fn foes_near(&self, p: Vec2, realm: u8, r: f32) -> Vec<u32> {
        self.hosts.iter().filter(|h| h.realm != realm && (h.pos - p).length() < r).map(|h| h.id).collect()
    }

    fn exposed(&self, v: usize, realm: u8) -> f32 {
        let c = self.villages[v].c;
        let foes = self.villages.iter().filter(|o| o.realm != realm && o.realm != 0 && (o.c - c).length() < 300.0).count() as f32;
        let sullen = if self.loyalty(v) < loyal::SULLEN && realm == self.villages[v].realm { 60.0 } else { 0.0 };
        foes * 10.0 + 100.0 - self.villages[v].hearts[realm as usize] + sullen
    }

    /// Whether a host would only come to a village to back down before a stronger one that rests there.
    fn outfaced(&self, h: &Host, v: usize) -> bool {
        let c = self.villages[v].c;
        let there = |own: bool| -> f32 { self.hosts.iter().filter(|o| o.id != h.id && (o.realm == h.realm) == own && o.rests_at(c)).map(|o| self.might(o)).sum() };
        there(false) >= (there(true) + self.might(h)) * 1.5
    }

    /// Where a host without a task is most use. A sullen village that another host sees to can do
    /// without this one, and nobody leaves a post for one that is hardly worse off.
    fn post(&self, id: u32, own: &[usize]) -> Option<usize> {
        let h = self.host(id)?;
        let at = |h: &Host, v: usize| if h.path.is_empty() { h.at(self.villages[v].c) } else { matches!(h.order, Order::Village(o, _) if o as usize == v) };
        let worth = |v: usize| {
            let others = self.banners(h.realm).filter(|o| o.id != id && at(o, v)).count();
            let kept = if self.loyalty(v) < loyal::SULLEN { others as f32 * 40.0 } else { 0.0 };
            self.exposed(v, h.realm) - kept + if at(h, v) { 15.0 } else { 0.0 }
        };
        own.iter().copied().filter(|&v| self.world.connected(h.pos, self.villages[v].c) && !self.outfaced(h, v)).max_by(|&a, &b| worth(a).total_cmp(&worth(b)))
    }

    /// Walls for the villages that lie worst, as far as the lord can afford to have people felling and hauling.
    fn strongholds(&mut self, realm: u8, own: &[usize], danger: &[(f32, usize)], seats: usize) {
        if self.day < 4.0 {
            return;
        }
        let have = own.iter().filter(|&&v| self.town(v).guard).count();
        if have >= 1 + seats + own.len() / 4 {
            return;
        }
        let v = danger.iter().map(|d| d.1).find(|&v| !self.town(v).guard)
            .or_else(|| own.iter().copied().filter(|&v| !self.town(v).guard).max_by(|&a, &b| self.exposed(a, realm).total_cmp(&self.exposed(b, realm))));
        if let Some(v) = v {
            self.set_guard(v, true);
        }
    }

    // ------------------------------------------------- getting a host into shape
    fn fit(&self, h: u32, want: usize) -> bool {
        let h = self.host(h).unwrap();
        let armed = Make::ALL.iter().filter(|m| m.weapon()).map(|&m| self.armed(h, m)).sum::<usize>();
        // Weapons are worth waiting for when they are there to be handed out.
        let rack = self.villages.iter().position(|v| v.realm == h.realm && h.at(v.c)).map_or(0, |v| self.town(v).weapons());
        h.size() * 5 >= want * 4 && h.food >= h.size() as f32 * 1.6 && (rack == 0 || armed >= h.size())
    }

    /// Returns whether there is anything to be done for it.
    fn make_ready(&mut self, id: u32, want: usize, own: &[usize]) -> bool {
        let h = self.host(id).unwrap();
        if !h.path.is_empty() || h.think > 0.0 {
            return true;
        }
        let (pos, size, food) = (h.pos, h.size(), h.food);
        let deed = if size * 5 < want * 4 { Deed::Muster } else if food < size as f32 * 1.6 { Deed::Provision } else { Deed::Visit };
        let worth = |v: usize| {
            let vil = &self.villages[v];
            let far = (vil.c - pos).length() * 0.12;
            let racks = self.town(v).weapons() as f32 * 1.5;
            match deed {
                Deed::Muster if vil.hearts[vil.realm as usize] < loyal::LOYAL + 8.0 || self.able(v).count() < 12 => f32::MIN,
                Deed::Muster => self.able(v).count() as f32 + racks - far,
                Deed::Provision => vil.food * 0.05 - far,
                _ => racks - far,
            }
        };
        let best = own.iter().copied().filter(|&v| self.world.connected(pos, self.villages[v].c) && !self.outfaced(h, v)).map(|v| (worth(v), v)).max_by(|a, b| a.0.total_cmp(&b.0));
        let Some((k, v)) = best else { return false };
        if k == f32::MIN {
            // Nobody left to ask. A small lord makes do with a small host.
            return size < 7;
        }
        if deed == Deed::Visit && (self.villages[v].c - pos).length() < TOWN {
            return true; // already waiting by the rack
        }
        self.host_mut(id).unwrap().think = 25.0;
        self.send(id, Order::Village(v as u16, deed), Posture::Firm);
        true
    }

    // ------------------------------------------------- choosing what to go for
    /// What it would take to get a village: against pressure, and against force.
    fn price(&self, v: usize, realm: u8) -> (f32, f32) {
        let hosts: f32 = self.foes_near(self.villages[v].c, realm, 60.0).iter().filter_map(|&h| self.host(h)).filter(|h| h.regular()).map(|h| self.might(h)).sum();
        // No show of strength opens the gates of a village that stands by its lord.
        (if self.stands(v) { f32::INFINITY } else { self.guard_might(v) + hosts }, self.storm(v) + hosts)
    }

    fn choose(&self, realm: u8, lord: &Lord, ready: &[u32], nat: &Nature, full: bool) -> Option<Campaign> {
        let total: usize = self.villages.len();
        let mut best: Option<(f32, Campaign)> = None;
        for v in 0..total {
            let vil = &self.villages[v];
            if vil.realm == realm || lord.shy.iter().any(|s| s.0 == v) || lord.plans.iter().any(|p| p.aim == Aim::Win(v)) {
                continue;
            }
            // Nobody takes a player's last village, except in a war: you cannot lose.
            let last = self.plays(vil.realm) && self.holdings(vil.realm) <= 1;
            if last && !self.deadly() || full && !last {
                continue;
            }
            // One that has just been fought over is not worth another fight yet.
            if vil.realm != 0 && self.loyalty(v) < loyal::SULLEN {
                continue;
            }
            let near = self.nearest_on_foot(vil.c, |o| self.villages[o].realm == realm);
            let Some(rally) = near else { continue };
            let far = (self.villages[rally].c - vil.c).length();
            let (press, force) = self.price(v, realm);
            let need = press.min(force) * nat.margin;
            // As few hosts as will do, the nearest first.
            let mut by: Vec<(f32, u32)> = ready.iter().filter_map(|&h| self.host(h)).map(|h| ((h.pos - self.villages[rally].c).length(), h.id)).collect();
            by.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut hosts = vec![];
            for (_, h) in by {
                hosts.push(h);
                if self.strength(&hosts) >= need {
                    break;
                }
            }
            let enough = self.strength(&hosts) >= need;
            // A free village can also be courted by a host that is too small to impress it.
            let court = vil.realm == 0 && self.foes_near(vil.c, realm, 60.0).is_empty();
            if !enough && !court {
                continue;
            }
            if !enough {
                hosts.truncate(1);
            }
            let walk = self.host(hosts[0]).map_or(0.0, |h| (h.pos - vil.c).length());
            let mut score = 60.0 - far * 0.14 - walk * 0.05 - need * 0.7 + vil.hearts[realm as usize] * 0.4 + vil.folk.len() as f32 * 0.08;
            if self.town(v).mine.is_some() {
                score += 10.0;
            }
            if vil.realm == 0 {
                score += nat.free + 12.0 - if enough { 0.0 } else { 14.0 };
            } else {
                score += nat.war;
                // To be rid of somebody for good, once everybody has found their feet.
                if last && self.day > YEAR {
                    score += 30.0;
                }
                // One who leads by far is everybody's concern, and old quarrels can wait.
                let lead = self.holdings(lord.foe) as f32 / total as f32 - 0.22;
                if vil.realm == lord.foe {
                    score += 10.0 + lead.max(0.0) * 160.0;
                } else {
                    score -= lead.max(0.0) * 160.0;
                }
                if !self.hosts.iter().any(|h| h.realm == vil.realm && (h.pos - vil.c).length() < 170.0) {
                    score += nat.prey;
                }
            }
            if best.as_ref().is_none_or(|b| score > b.0) {
                let stage = if hosts.len() > 1 { Stage::Gather } else { Stage::March };
                best = Some((score, Campaign { aim: Aim::Win(v), hosts, rally, stage, time: 0.0, quiet: 0.0 }));
            }
        }
        best.filter(|b| b.0 > 0.0).map(|b| b.1)
    }

    // ----------------------------------------------------------------- tactics
    /// Give an order only when it is news, and never to somebody in the middle of a fight.
    /// Returns `false` if there is no way to get there.
    fn send(&mut self, id: u32, o: Order, posture: Posture) -> bool {
        let Some(h) = self.host_mut(id) else { return true };
        if h.fighting() {
            return true;
        }
        h.posture = posture;
        let there = match o {
            Order::Village(v, Deed::Visit) => {
                let pos = h.pos;
                (self.villages[v as usize].c - pos).length() < 16.0 && self.host(id).unwrap().path.is_empty()
            }
            _ => false,
        };
        let h = self.host(id).unwrap();
        // One whose way is barred takes the order up again by itself.
        there || h.order == o || h.state.then() == Some(o) || self.order(id, o)
    }

    /// One second of a campaign. Returns whether it goes on.
    fn tactics(&mut self, realm: u8, c: &mut Campaign, shy: &mut Vec<(usize, u64)>) -> bool {
        let on = self.manoeuvre(realm, c, shy);
        if on == Some(false) {
            // Somebody cannot get there, so this is not worth another thought for a while.
            shy.push((c.aim.place(), self.ticks + 12_000));
        }
        on == Some(true)
    }
    /// The same: `None` when it is over, `Some(false)` when the way is barred.
    fn manoeuvre(&mut self, realm: u8, c: &mut Campaign, shy: &mut Vec<(usize, u64)>) -> Option<bool> {
        // One that has just backed down needs a while before it is of any use.
        c.hosts.retain(|&h| self.host(h).is_some_and(|h| h.realm == realm && h.weary <= self.ticks));
        c.time += 1.0;
        let v = c.aim.place();
        let (at, holder) = (self.villages[v].c, self.villages[v].realm);
        if c.hosts.is_empty() || c.time > 1_600.0 || (holder == realm) != matches!(c.aim, Aim::Relieve(_)) {
            return None;
        }
        let here = |s: &Self, h: u32, p: Vec2, r: f32| (s.host(h).unwrap().pos - p).length() < r;
        if c.stage == Stage::Gather {
            let rally = self.villages[c.rally].c;
            if self.villages[c.rally].realm != realm {
                return None;
            }
            let way = self.send_all(&c.hosts, Order::Village(c.rally as u16, Deed::Visit), Posture::Gentle);
            if c.hosts.iter().all(|&h| here(self, h, rally, TOWN)) || c.time > 130.0 {
                (c.stage, c.time) = (Stage::March, 0.0);
            }
            return Some(way);
        }

        let ours = self.strength(&c.hosts);
        let arrived: Vec<u32> = c.hosts.iter().copied().filter(|&h| here(self, h, at, SIGHT)).collect();
        let foes = self.foes_near(at, realm, SIGHT);
        let theirs = self.strength(&foes);

        if let Aim::Relieve(_) = c.aim {
            c.quiet = if self.menace(v) > 0.0 { 0.0 } else { c.quiet + 1.0 };
            if c.quiet > 12.0 {
                return None;
            }
            return Some(self.close_in(c, &foes, v, 0.85, Posture::Firm));
        }

        if self.season() == Season::Winter && c.stage != Stage::Strike {
            return None;
        }
        // Second thoughts, on the road or in sight of the place.
        let (press, force) = self.price(v, realm);
        let fighting = c.hosts.iter().any(|&h| self.host(h).unwrap().fighting());
        let courting = holder == 0 && ours < press;
        if !fighting && !courting && c.time as u32 % 8 == 0 && ours < press.min(force) * 0.8 {
            self.call_off(realm, c, shy);
            return None;
        }
        if c.stage == Stage::March && !arrived.is_empty() {
            (c.stage, c.time) = (Stage::Strike, 0.0);
        }
        let militia = foes.iter().any(|&f| self.host(f).is_some_and(|h| h.militia.is_some()));
        if !foes.is_empty() && !arrived.is_empty() && (militia || self.strength(&arrived) >= theirs * 0.95) {
            // One enemy at a time, everybody together.
            return Some(self.close_in(c, &foes, v, 0.0, if militia { Posture::Fierce } else { Posture::Firm }));
        }
        if !fighting && theirs > ours * 1.3 {
            self.call_off(realm, c, shy);
            return None;
        }
        // Pressure is cheaper than blood; force is for those who will not be impressed.
        let posture = if courting { Posture::Gentle } else if ours > press { Posture::Firm } else { Posture::Fierce };
        Some(self.send_all(&c.hosts, Order::Village(v as u16, Deed::WinOver), posture))
    }

    /// Returns `false` if one of them has no way to get there.
    fn send_all(&mut self, hosts: &[u32], o: Order, posture: Posture) -> bool {
        hosts.iter().fold(true, |way, &h| self.send(h, o, posture) && way)
    }

    /// All hosts of a campaign fall on the weakest enemy in sight, if together they are strong enough.
    fn close_in(&mut self, c: &Campaign, foes: &[u32], v: usize, need: f32, posture: Posture) -> bool {
        let near: Vec<u32> = c.hosts.iter().copied().filter(|&h| self.host(h).is_some_and(|h| (h.pos - self.villages[v].c).length() < SIGHT)).collect();
        let mark = foes.iter().copied().filter(|&f| self.host(f).is_some_and(|f| self.world.connected(f.pos, self.villages[v].c))).min_by(|&a, &b| {
            // Finish what has been started before turning to the next.
            let k = |f: u32| self.strength(&[f]) - if c.hosts.iter().any(|&h| self.host(h).unwrap().order == Order::Attack(f)) { 100.0 } else { 0.0 };
            k(a).total_cmp(&k(b))
        });
        let go = self.strength(&near) >= self.strength(foes) * need;
        let mut way = true;
        for &h in &c.hosts {
            way &= match mark.filter(|_| go && near.contains(&h)) {
                Some(m) => self.send(h, Order::Attack(m), posture),
                None => self.send(h, Order::Village(v as u16, Deed::Visit), Posture::Gentle),
            };
        }
        way
    }

    fn call_off(&mut self, realm: u8, c: &Campaign, shy: &mut Vec<(usize, u64)>) {
        let v = c.aim.place();
        shy.push((v, self.ticks + 6_000));
        self.send_all(&c.hosts, Order::Village(c.rally as u16, Deed::Visit), Posture::Gentle);
        let to = self.villages[v].realm;
        if to > 0 && to != realm {
            let (n, at) = (self.villages[v].name.clone(), self.villages[v].c);
            self.whisper(What::Clash, at, None, to, format!("{} has thought better of marching on {n}.", REALM_NAMES[realm as usize]));
        }
    }
}
