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

    /// Whoever two villages in three look to has won the land.
    pub fn victor(&self) -> Option<u8> {
        (1..REALMS as u8).find(|&r| self.holdings(r) * 3 >= self.villages.len() * 2)
    }

    /// Once a second.
    pub(super) fn tick_fate(&mut self) {
        if self.ticks % 20 != 0 || !self.deadly() {
            return;
        }
        let victor = self.victor();
        for r in self.played.clone() {
            if self.lost(r) {
                continue;
            }
            if let Some(w) = victor.filter(|&w| w != r) {
                self.bow(r, w);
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
                self.fall(r);
                self.whisper(What::Rule, mid, None, r, "All is lost. Nobody on this land looks to you any more.".into());
            }
        }
    }
    fn fall(&mut self, r: u8) {
        self.fate.homeless.remove(&r);
        self.fate.lost.insert(r);
        for h in self.banners(r).map(|h| h.id).collect::<Vec<_>>() {
            self.disband(h);
        }
    }
    /// Another lord has won the land, and what is left of a player's villages goes over to them.
    fn bow(&mut self, r: u8, victor: u8) {
        let c = self.villages.iter().find(|v| v.realm == r).map_or(vec2(SIZE, SIZE) * 0.5, |v| v.c);
        self.fall(r);
        for v in (0..self.villages.len()).filter(|&v| self.villages[v].realm == r).collect::<Vec<_>>() {
            self.craft.towns[v].order = None;
            let vil = &mut self.villages[v];
            vil.realm = victor;
            vil.hearts[victor as usize] = vil.hearts[victor as usize].max(60.0);
        }
        self.whisper(What::Rule, c, None, r, format!("All is lost. Most of the land looks to {}, and the rest follows.", self.lord_name(victor)));
    }
    /// One of the other lords has just won a village: do they have half the land now?
    pub(super) fn warn_of_a_victor(&mut self, realm: u8) {
        let n = self.villages.len();
        if !self.deadly() || self.plays(realm) || self.holdings(realm) != n.div_ceil(2) {
            return;
        }
        let c = self.villages.iter().find(|v| v.realm == realm).unwrap().c;
        for r in self.played.clone().into_iter().filter(|&r| !self.lost(r)).collect::<Vec<_>>() {
            self.whisper(What::Rule, c, None, r, format!("{} holds half the land. With {} of the {n} villages it is lost to you.", self.lord_name(realm), (n * 2).div_ceil(3)));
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
