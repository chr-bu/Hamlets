//! War: the one kind of land where the last hamlet can be taken, and everything lost.
use super::*;

/// How many days a lord without a hamlet has to win one, as long as there is a host to do it with.
pub const GRACE: f32 = 2.0;

#[derive(Default, Serialize, Deserialize)]
pub struct Fate {
    /// Players without a hamlet, and since what day.
    pub homeless: std::collections::BTreeMap<u8, f32>,
    /// Those for whom it is over.
    pub lost: std::collections::BTreeSet<u8>,
}

impl Sim {
    /// Do the other lords have plans of their own, and march on each other and on the player?
    pub fn contends(&self) -> bool {
        matches!(self.temper(), Rivals::Contested | Rivals::War)
    }
    /// Can a player be put out of the game?
    pub fn deadly(&self) -> bool {
        self.temper() == Rivals::War
    }
    pub fn lost(&self, realm: u8) -> bool {
        self.fate.lost.contains(&realm)
    }
    /// For how many more days a player without a hamlet can still win one.
    pub fn reprieve(&self, realm: u8) -> Option<f32> {
        self.fate.homeless.get(&realm).filter(|_| !self.lost(realm)).map(|d| (d + GRACE - self.day).max(0.0))
    }

    /// Once a second.
    pub(super) fn tick_fate(&mut self) {
        if self.ticks % 20 != 0 || !self.deadly() {
            return;
        }
        for r in self.played.clone() {
            if self.lost(r) {
                continue;
            }
            let at = self.banners(r).next().map(|h| h.pos);
            let mid = at.unwrap_or(vec2(SIZE, SIZE) * 0.5);
            if let Some(v) = self.villages.iter().find(|v| v.realm == r) {
                let (n, c) = (v.name.clone(), v.c);
                if self.fate.homeless.remove(&r).is_some() {
                    self.whisper(What::Rule, c, None, r, format!("You have a home again: {n}."));
                }
                continue;
            }
            let day = self.day;
            if at.is_some() && !self.fate.homeless.contains_key(&r) {
                self.fate.homeless.insert(r, day);
                self.whisper(What::Rule, mid, None, r, format!("You have no hamlet left. Win one within {GRACE:.0} days, or all is lost."));
            }
            if at.is_none() || self.reprieve(r) == Some(0.0) {
                self.fate.homeless.remove(&r);
                self.fate.lost.insert(r);
                for h in self.banners(r).map(|h| h.id).collect::<Vec<_>>() {
                    self.disband(h);
                }
                self.whisper(What::Rule, mid, None, r, "All is lost. Nobody on this land looks to you any more.".into());
            }
        }
    }
    /// A village has been taken from somebody: is there only one left now?
    pub(super) fn warn_of_the_end(&mut self, realm: u8) {
        if self.deadly() && self.plays(realm) && self.holdings(realm) == 1 {
            let v = self.villages.iter().find(|v| v.realm == realm).unwrap();
            let (n, c) = (v.name.clone(), v.c);
            self.whisper(What::Rule, c, None, realm, format!("{n} is the last hamlet you have. The other lords will not spare it."));
        }
    }
}
