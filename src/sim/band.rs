//! Veterans of renown, and the captains they follow wherever they go.
use super::*;
use super::voyage::SETTLES;

/// So many of them there is room for with each captain, on the way to a new island.
pub const FOLLOW: usize = 5;

#[derive(Default, Serialize, Deserialize)]
pub struct Band {
    /// Whom each of them follows.
    pub sworn: std::collections::BTreeMap<Pid, Pid>,
}

impl Sim {
    pub fn renowned(&self, id: Pid) -> bool {
        self.standing(id) == 3
    }
    /// Somebody in a host joins the retinue of its captain, if they are renowned enough.
    pub(super) fn swear(&mut self, id: Pid) {
        let Some(h) = self.p(id).host.and_then(|h| self.host(h)) else { return };
        let (cap, regular) = (h.captain, h.regular());
        if regular && cap != id && self.renowned(id) {
            self.band.sworn.insert(id, cap);
        }
    }
    /// Everybody at once, for lands from before there were retinues.
    pub fn swear_all(&mut self) {
        for m in self.hosts.iter().flat_map(|h| h.members.clone()).collect::<Vec<_>>() {
            self.swear(m);
        }
    }
    /// The veterans of a captain, the best first.
    pub fn followers(&self, captain: Pid) -> Vec<Pid> {
        let mut l: Vec<Pid> = self.band.sworn.iter().filter(|s| *s.1 == captain && self.p(*s.0).dead.is_none() && self.realm_of(*s.0) == self.realm_of(captain)).map(|s| *s.0).collect();
        l.sort_by(|&a, &b| self.prowess(b).total_cmp(&self.prowess(a)));
        l
    }
    /// Those who would sail with their captain.
    pub fn sail_along(&self, captain: Pid) -> Vec<Pid> {
        let mut l = self.followers(captain);
        l.retain(|&m| self.p(m).age(self.day) < SETTLES);
        l.truncate(FOLLOW);
        l
    }
    /// Does this veteran wait at home for a captain who will be called again?
    pub(super) fn spoken_for(&self, id: Pid, by: Pid) -> bool {
        self.band.sworn.get(&id).is_some_and(|&c| c != by && self.waits(c))
    }
    /// A captain who is called up brings those veterans who are well and at home.
    pub(super) fn rejoin(&mut self, host: u32) {
        let Some(h) = self.host(host) else { return };
        let (cap, at, day) = (h.captain, h.pos, self.day);
        let n = self.p(cap).full();
        for (k, m) in self.followers(cap).into_iter().enumerate() {
            if self.p(m).host.is_some() || self.p(m).health < 60.0 || self.waits(m) || self.spy(m).is_some() {
                continue;
            }
            self.enlist(host, m);
            let q = self.pm(m);
            q.pos = at + Vec2::from_angle(k as f32 * 0.9) * 1.6;
            q.prev = q.pos;
            q.remember(day, format!("Followed {n} again."));
        }
        let h = self.host_mut(host).unwrap();
        h.strength0 = h.size();
    }
    /// What somebody who has fought in the ranks knows on the day they take command.
    pub(super) fn promote(&mut self, id: Pid) {
        self.band.sworn.remove(&id);
        let k = self.prowess(id);
        if k < 0.25 {
            return;
        }
        let s = self.skills.entry(id).or_default();
        s.resize(s.len().max(4), 0.0);
        for (what, share) in [(Knack::Battle, 0.4), (Knack::March, 0.35)] {
            s[what as usize] = s[what as usize].max(k * share);
        }
    }
    /// The weapon somebody has learned to use, and by how much they are better with it.
    pub(super) fn hand_for(&self, id: Pid) -> Option<(Make, f32)> {
        let d = self.knack(id, Knack::Archery) - self.knack(id, Knack::Arms);
        (d.abs() > 0.02).then_some((if d > 0.0 { Make::Bows } else { Make::Swords }, d.abs()))
    }
}
