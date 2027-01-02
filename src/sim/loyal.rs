//! The slow side of winning a land: hearts take days, and what was taken by force stays sullen for long.
use super::*;

/// How much of a heart is won in a second, against what the postures would do in a hurry.
pub(super) const PATIENCE: f32 = 0.115;
/// From here on a village is fully with its lord: it sends followers and counts towards new captains.
pub const LOYAL: f32 = 50.0;
/// Below this it is sullen, and may throw its lord out when no host is there to prevent it.
pub const SULLEN: f32 = 33.0;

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

impl Sim {
    /// What a village feels for the lord it belongs to.
    pub fn loyalty(&self, v: usize) -> f32 {
        self.villages[v].hearts[self.villages[v].realm as usize]
    }
    pub fn loyal(&self, v: usize) -> bool {
        self.loyalty(v) >= LOYAL
    }
    /// How far a realm has come in winning a village over, from 0 to 1.
    pub fn courtship(&self, v: usize, realm: u8) -> f32 {
        let h = &self.villages[v].hearts;
        let (mine, theirs) = (h[realm as usize], h[self.villages[v].realm as usize]);
        (mine / 45.0).min(mine / (theirs + 5.0)).clamp(0.0, 1.0)
    }
    /// A host of the village's own lord that rests there.
    pub(super) fn keeper_host(&self, v: usize) -> Option<&Host> {
        let vil = &self.villages[v];
        self.banners(vil.realm).filter(|h| h.rests_at(vil.c)).max_by(|a, b| self.knack(a.captain, Knack::Speech).total_cmp(&self.knack(b.captain, Knack::Speech)))
    }
    /// Once a day: a captain who stays wins hearts, and a sullen village left to itself may rise.
    pub fn loyalty_day(&mut self, v: usize) {
        let realm = self.villages[v].realm;
        if realm == 0 {
            return;
        }
        let kept = self.keeper_host(v).map(|h| h.captain);
        if let Some(c) = kept {
            let k = 2.0 + 3.0 * self.knack(c, Knack::Speech);
            let h = &mut self.villages[v].hearts[realm as usize];
            if *h < 75.0 {
                *h += k;
            }
        }
        // The last village of a realm stays with it: nobody is put out of the game like this.
        if kept.is_some() || self.loyalty(v) >= SULLEN || self.holdings(realm) <= 1 || !self.rng.chance(0.22) {
            return;
        }
        let vil = &mut self.villages[v];
        vil.realm = 0;
        vil.hearts[realm as usize] = 5.0;
        vil.hearts[0] = 60.0;
        let (n, c) = (vil.name.clone(), vil.c);
        let lord = self.lord_name(realm);
        (self.craft.towns[v].order, self.craft.towns[v].guard) = (None, self.town(v).walled());
        self.tell(What::Rule, c, None, &[realm], format!("{n} has risen against {lord}, and is free again."));
        self.buildings_dirty = true;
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
    pub(super) fn go_back(&mut self, id: u32) {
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
    pub(super) fn change_hands(&mut self, v: usize, realm: u8, by: Pid, how: Won) {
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
    /// A second of winning a village over, for a host that is at it, with the size and might it began the second with.
    /// Returns whether that was all it has time for.
    pub(super) fn court(&mut self, id: u32, size: f32, might: f32) -> bool {
        let Some(h) = self.host(id) else { return true };
        let (realm, posture, order, cap) = (h.realm, h.posture, h.order, h.captain);
        let Some(v) = self.courts(h) else { return false };
        if self.villages[v].realm == realm {
            self.host_mut(id).unwrap().order = Order::Hold;
            self.note(id, format!("{} is with us.", self.villages[v].name.clone()));
            return true;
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
                let k = (0.42 + (size / 40.0).min(0.3)) * speech * PATIENCE * if posture == Posture::Gentle { 1.0 } else { 0.5 };
                vil.hearts[realm as usize] += k;
                vil.hearts[own] = (vil.hearts[own] - k * 0.45).max(0.0);
            }
            Posture::Firm => {
                if cowed {
                    vil.hearts[realm as usize] += speech * PATIENCE;
                    vil.hearts[own] = (vil.hearts[own] - 1.5 * speech * PATIENCE).max(0.0);
                } else {
                    let n = vil.name.clone();
                    self.host_mut(id).unwrap().order = Order::Hold;
                    let stands = self.stands(v);
                    self.note(id, if stands { format!("{n} stands by its lord, and will not be frightened. We must be gentle, or fierce.") } else { format!("{n} laughed at our numbers.") });
                    return true;
                }
            }
            Posture::Fierce => {
                if !self.hosts.iter().any(|m| m.militia == Some(v as u16)) {
                    self.rise(v, id);
                }
                return true;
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
        false
    }
}
