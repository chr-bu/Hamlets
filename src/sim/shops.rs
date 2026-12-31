//! What a village is known for, and what its people bring along when they follow a captain.
use super::*;

/// What is made beside the smithy. New ones go last, so that older saves still load.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Shop { Leather, Mail, Padding, Shields, Salve, Pots }

pub struct ShopSpec {
    pub gives: &'static str, // "leather armour"
    pub tip: &'static str,
    pub blows: f32, // the share it takes off a blow
    pub shots: f32, // and off an arrow, a stone or a pot
}

impl Shop {
    pub const ALL: [Shop; 6] = [Shop::Leather, Shop::Mail, Shop::Padding, Shop::Shields, Shop::Salve, Shop::Pots];
    pub fn spec(self) -> ShopSpec {
        match self {
            Shop::Leather => ShopSpec { gives: "leather armour", tip: "Leather from the tannery takes a tenth off every blow and arrow.", blows: 0.10, shots: 0.10 },
            Shop::Mail => ShopSpec { gives: "chain mail", tip: "Mail takes a fifth off every blow and arrow.", blows: 0.20, shots: 0.20 },
            Shop::Padding => ShopSpec { gives: "padded jackets", tip: "Thick cloth takes a fifth off arrows and stones, but little off a blow.", blows: 0.05, shots: 0.20 },
            Shop::Shields => ShopSpec { gives: "shields", tip: "A shield stops one arrow or stone in three. Archers have no hand free for one.", blows: 0.0, shots: 0.0 },
            Shop::Salve => ShopSpec { gives: "honey salve", tip: "The wounded of a host recover on the way, instead of only at home. More people with salve make it quicker, up to three.", blows: 0.0, shots: 0.0 },
            Shop::Pots => ShopSpec { gives: "fire pots", tip: "They stay at home: when somebody beats on the gates, fire pots fly from the walls.", blows: 0.0, shots: 0.0 },
        }
    }
}

/// How often a shield is in the way of an arrow.
const PARRY: f32 = 1.0 / 3.0;
/// The health a day that one, two, or three and more people with salve give back to everybody in their host.
const SALVE: [f32; 4] = [0.0, 8.0, 14.0, 20.0];

#[derive(Default, Serialize, Deserialize)]
pub struct Shops {
    /// The villages with a carpenter: those with the most woodland when the land was new.
    pub carpenters: Vec<u16>,
    /// What people have been given. They keep it for life.
    pub kit: std::collections::BTreeMap<Pid, Vec<Shop>>,
}

impl Sim {
    /// Once for every land, new or loaded from before there were any.
    pub fn open_shops(&mut self) {
        let wood = |v: usize| self.world.trees.iter().filter(|t| !t.stump && (t.p - self.villages[v].c).length() < 90.0).count();
        // Hunters and miners have something else to give.
        let mut l: Vec<(usize, usize)> = (0..self.villages.len()).filter(|&v| self.market.stalls[v].craft != Good::Furs && self.town(v).mine.is_none()).map(|v| (wood(v), v)).collect();
        l.sort_by(|a, b| b.cmp(a));
        self.shops.carpenters = l.into_iter().take((self.villages.len() / 5).max(2)).map(|a| a.1 as u16).collect();
        for m in self.hosts.iter().flat_map(|h| h.members.iter().chain([&h.captain])).copied().collect::<Vec<_>>() {
            self.outfit(m);
        }
    }
    pub fn shops(&self, v: usize) -> Vec<Shop> {
        Shop::ALL.into_iter().filter(|s| match s {
            Shop::Mail => self.town(v).mine.is_some(),
            Shop::Shields => self.shops.carpenters.contains(&(v as u16)),
            Shop::Leather => self.market.stalls[v].craft == Good::Furs,
            Shop::Padding => self.market.stalls[v].craft == Good::Cloth,
            Shop::Salve => self.market.stalls[v].craft == Good::Honey,
            Shop::Pots => self.market.stalls[v].craft == Good::Pots,
        }).collect()
    }
    /// Somebody takes up arms for the first time, with what their village makes.
    pub(super) fn outfit(&mut self, id: Pid) {
        if self.shops.kit.contains_key(&id) {
            return;
        }
        let kit: Vec<Shop> = self.shops(self.p(id).village as usize).into_iter().filter(|&s| s != Shop::Pots).collect();
        if !kit.is_empty() {
            self.shops.kit.insert(id, kit);
        }
    }
    pub fn brings(&self, id: Pid, s: Shop) -> bool {
        self.shops.kit.get(&id).is_some_and(|k| k.contains(&s))
    }
    /// What somebody wears to war. Seasoned soldiers have found themselves mail, wherever they are from.
    pub fn armour(&self, id: Pid) -> Option<Shop> {
        if self.standing(id) >= 2 {
            return Some(Shop::Mail);
        }
        [Shop::Mail, Shop::Leather, Shop::Padding].into_iter().find(|&s| self.brings(id, s))
    }
    pub fn shielded_by_hand(&self, id: Pid) -> bool {
        self.brings(id, Shop::Shields) && self.gear(id).is_none_or(|g| g.spec().shot.is_none())
    }
    /// "chain mail, shield and honey salve"
    pub fn wears(&self, id: Pid) -> Option<String> {
        let mut l: Vec<&str> = self.armour(id).map(|a| if a == Shop::Padding { "a padded jacket" } else { a.spec().gives }).into_iter().collect();
        if self.shielded_by_hand(id) {
            l.push("a shield");
        }
        if self.brings(id, Shop::Salve) {
            l.push(Shop::Salve.spec().gives);
        }
        (!l.is_empty()).then(|| market::listing(&l))
    }
    /// What is left of a blow.
    pub fn blunted(&self, id: Pid, harm: f32) -> f32 {
        harm * (1.0 - self.armour(id).map_or(0.0, |a| a.spec().blows))
    }
    /// What is left of something that was shot or thrown.
    pub fn fended(&mut self, id: Pid, harm: f32) -> f32 {
        if self.shielded_by_hand(id) && self.rng.chance(PARRY) {
            return 0.0;
        }
        harm * (1.0 - self.armour(id).map_or(0.0, |a| a.spec().shots))
    }
    /// How many people without any of it somebody counts for: about half of what it takes off is won in strength.
    pub(super) fn sturdy(&self, id: Pid) -> f32 {
        1.0 + self.armour(id).map_or(0.0, |a| a.spec().blows * 0.5) + if self.shielded_by_hand(id) { 0.04 } else { 0.0 }
    }
    /// How much health everybody in a host gets back in a day, while nobody fights.
    pub fn salve(&self, h: &Host) -> f32 {
        SALVE[h.members.iter().chain([&h.captain]).filter(|&&p| self.brings(p, Shop::Salve)).count().min(3)]
    }
    /// Once a second.
    pub(super) fn tend_wounds(&mut self, id: u32) {
        let Some(h) = self.host(id).filter(|h| !h.fighting() && !h.besieging()) else { return };
        let k = self.salve(h) / DAY;
        if k > 0.0 {
            for p in h.members.iter().chain([&h.captain]).copied().collect::<Vec<_>>() {
                let q = self.pm(p);
                q.health = (q.health + k).min(q.health.max(100.0));
            }
        }
    }
    /// A fire pot has burst: the three of that host who stand nearest get some of it.
    pub(super) fn burst(&mut self, s: &craft::Shot) {
        let Some(h) = self.p(s.at).host.and_then(|h| self.host(h)) else { return };
        let away = |p: Pid| (self.p(p).pos - s.to).length();
        let mut near: Vec<Pid> = self.marks(h).into_iter().filter(|&p| away(p) < 2.2).collect();
        near.sort_by(|&a, &b| away(a).total_cmp(&away(b)));
        near.truncate(3);
        for p in near {
            let harm = self.rng.range(1.5, 4.5);
            let harm = self.blunted(p, harm); // a shield is no help against fire
            self.hurt(p, harm, s.fierce);
        }
    }
}
