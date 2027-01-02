//! What is dropped in battle, and who takes it along.
use super::*;

/// How far from the middle of a fight its weapons are looked for.
const AROUND: f32 = 45.0;
/// How near a village has to be for its people to find what nobody has claimed.
const FOUND: f32 = 70.0;

/// A weapon that lies on the ground.
#[derive(Clone, Serialize, Deserialize)]
pub struct Dropped {
    pub pos: Vec2,
    pub make: Make,
    /// The host it belongs to, which takes it along unless it is beaten.
    pub of: u32,
    /// Somebody has claimed it, and has picked it up by this tick. Until then it can still be seen.
    pub gone: Option<u64>,
}

#[derive(Default, Serialize, Deserialize)]
pub struct Spoils {
    pub ground: Vec<Dropped>,
    /// Weapons that a host carries without anybody to use them, by host and by Make.
    pub packs: std::collections::BTreeMap<u32, Vec<u16>>,
}

impl Sim {
    /// How many of something a host has to spare.
    pub fn spare(&self, h: u32, m: Make) -> u16 {
        self.spoils.packs.get(&h).and_then(|p| p.get(m as usize)).copied().unwrap_or(0)
    }

    /// How many carts full of food, and of weapons to spare, a host has with it: a cart takes 100 food or ten weapons.
    pub fn baggage(&self, h: &Host) -> (f32, f32) {
        let arms: u16 = Make::ALL.iter().filter(|m| m.weapon()).map(|&m| self.spare(h.id, m)).sum();
        (h.food / 100.0, arms as f32 / 10.0)
    }
    /// How many carts a host needs, with somebody to lead each. What is less than a quarter of a load is carried on their backs.
    pub fn carts(&self, h: &Host) -> usize {
        let (food, arms) = self.baggage(h);
        if !h.regular() || food + arms < 0.25 { 0 } else { ((food + arms - 0.001).ceil() as usize).min(h.members.len()) }
    }

    /// Somebody lets go of their weapon where they stand.
    pub(super) fn drop_weapon(&mut self, id: Pid) {
        if let (Some(make), Some(of)) = (self.gear(id), self.p(id).host) {
            self.set_gear(id, None);
            self.spoils.ground.push(Dropped { pos: self.p(id).pos, make, of, gone: None });
        }
    }
    /// A beaten host leaves everything behind.
    pub fn drop_all(&mut self, h: u32) {
        let Some(host) = self.host(h) else { return };
        let (all, at) = (host.members.iter().chain([&host.captain]).copied().collect::<Vec<_>>(), host.pos);
        for id in all {
            self.drop_weapon(id);
        }
        for (k, n) in self.spoils.packs.remove(&h).unwrap_or_default().into_iter().enumerate() {
            for i in 0..n {
                let pos = at + Vec2::from_angle(i as f32 * 2.4 + k as f32) * (0.5 + i as f32 * 0.15);
                self.spoils.ground.push(Dropped { pos, make: Make::ALL[k], of: h, gone: None });
            }
        }
    }

    /// Whoever holds the field takes what the beaten have left there, and picks up their own. What belongs to a host
    /// that got away is not for them.
    pub fn claim(&mut self, id: u32, at: Vec2, to: &[u8]) {
        let beaten: Vec<bool> = self.spoils.ground.iter().map(|d| self.host(d.of).is_none() && (d.pos - at).length() < AROUND).collect();
        let lost = self.gather(id, &beaten);
        let own = self.gather(id, &self.spoils.ground.iter().map(|d| d.of == id).collect::<Vec<_>>());
        self.take_up(id, at, to, lost, own);
    }
    /// A host that is done fighting, or has given up a siege, leaves nothing of its own behind.
    fn take_back(&mut self, id: u32) {
        let own = self.gather(id, &self.spoils.ground.iter().map(|d| d.of == id).collect::<Vec<_>>());
        let Some(h) = self.host(id) else { return };
        let (at, realm) = (h.pos, h.realm);
        self.take_up(id, at, &[realm], vec![], own);
    }
    /// They go round and gather them one by one.
    fn gather(&mut self, id: u32, which: &[bool]) -> Vec<Make> {
        if self.host(id).is_none() {
            return vec![];
        }
        let now = self.ticks;
        let mut found = vec![];
        for (d, _) in self.spoils.ground.iter_mut().zip(which).filter(|(d, w)| **w && d.gone.is_none()) {
            d.gone = Some(now + 100 + (found.len() as u64 * 12).min(500));
            found.push(d.make);
        }
        found
    }

    /// First those without a weapon get one, and the rest is carried along.
    fn take_up(&mut self, id: u32, at: Vec2, to: &[u8], lost: Vec<Make>, own: Vec<Make>) {
        let Some(h) = self.host(id) else { return };
        let (cap, militia) = (h.captain, h.militia);
        let found: Vec<Make> = lost.iter().chain(&own).copied().collect();
        if found.is_empty() {
            return;
        }
        if let Some(v) = militia {
            for &m in &found {
                self.craft.towns[v as usize].add(m, 1);
            }
        } else {
            let pack = self.spoils.packs.entry(id).or_default();
            pack.resize(Make::ALL.len(), 0);
            for &m in &found {
                pack[m as usize] += 1;
            }
            self.share_out(id);
        }
        if lost.is_empty() {
            return; // only what was theirs already
        }
        let what = craft::listed(&lost);
        let text = match militia {
            Some(v) => format!("The people of {} gathered {what} from the battlefield.", self.villages[v as usize].name),
            None => {
                let h = self.host(id).unwrap();
                let left: u16 = Make::ALL.iter().map(|&m| self.spare(id, m)).sum();
                let rest = if left > 0 { format!(", {left} of them to spare") } else { String::new() };
                let armed: usize = Make::ALL.iter().filter(|m| m.weapon()).map(|&m| self.armed(h, m)).sum();
                format!("{}'s host took {what} from the battlefield{rest}. {armed} of {} have a bow or a sword now.", self.p(cap).full(), h.size())
            }
        };
        self.tell(What::Clash, at, Some(cap), to, text);
    }

    /// The captain first, then the most experienced, and each what they are best with.
    fn share_out(&mut self, id: u32) {
        let Some(h) = self.host(id) else { return };
        let (cap, day) = (h.captain, self.day);
        let mut all = h.members.clone();
        all.sort_by(|&a, &b| self.prowess(b).total_cmp(&self.prowess(a)));
        all.insert(0, cap);
        for p in all {
            if self.gear(p).is_some() {
                continue;
            }
            let bows = self.bow_room(self.host(id).unwrap());
            let want = if p == cap { Some(Make::Swords) } else { self.hand_for(p).map(|w| w.0) };
            let best = Make::ALL.into_iter().filter(|&m| m.weapon() && self.spare(id, m) > 0 && (bows || m != Make::Bows)).max_by_key(|&m| (Some(m) == want, self.spare(id, m)));
            let Some(m) = best else { continue };
            self.spoils.packs.get_mut(&id).unwrap()[m as usize] -= 1;
            self.set_gear(p, Some(m));
            self.pm(p).remember(day, format!("Picked up a {} on the battlefield.", m.spec().one));
        }
        self.tidy_pack(id);
    }
    fn tidy_pack(&mut self, id: u32) {
        if self.spoils.packs.get(&id).is_some_and(|p| p.iter().all(|&n| n == 0)) {
            self.spoils.packs.remove(&id);
        }
    }

    /// At home, or when the host breaks up, what is to spare goes to the smithy.
    pub(super) fn unpack(&mut self, id: u32, v: usize) {
        for (k, n) in self.spoils.packs.remove(&id).unwrap_or_default().into_iter().enumerate() {
            self.craft.towns[v].add(Make::ALL[k], n as i32);
        }
    }

    /// Every second what has been picked up is cleared away.
    pub(super) fn tick_spoils(&mut self) {
        if self.ticks % 20 == 0 && !self.spoils.ground.is_empty() {
            // Nobody has time for it while the fight or the siege goes on.
            let free: Vec<u32> = self.hosts.iter().filter(|h| !h.fighting() && !h.besieging()).map(|h| h.id).collect();
            for id in free {
                if self.spoils.ground.iter().any(|d| d.of == id && d.gone.is_none()) {
                    self.take_back(id);
                }
            }
            let now = self.ticks;
            self.spoils.ground.retain(|d| d.gone.is_none_or(|t| t > now));
        }
    }
    /// At dawn people from the nearest village fetch what nobody has claimed, unless a fight is still going on there.
    pub fn spoils_day(&mut self) {
        let busy: Vec<Vec2> = self.hosts.iter().filter(|h| h.fighting() || h.besieging()).map(|h| h.pos).collect();
        let old = std::mem::take(&mut self.spoils.ground);
        for d in old {
            if d.gone.is_some() || busy.iter().any(|b| (*b - d.pos).length() < AROUND) {
                self.spoils.ground.push(d);
            } else if let Some(v) = self.nearest(d.pos, |_| true).filter(|&v| (self.villages[v].c - d.pos).length() < FOUND) {
                self.craft.towns[v].add(d.make, 1);
            }
        }
    }
}
