//! The sea chart of a campaign: an archipelago, who holds what, and what each island gives to whoever holds it.
//! The campaign is won when every island on it belongs to the player.
use super::*;
use crate::isle::Shape;

/// So many islands a new chart has.
pub const ISLES: usize = 8;

/// Lands out of Shakespeare. No village is called by any of them.
const NAMES: &[&str] = &[
    "Albion", "Aquitaine", "Arabia", "Barbary", "Bermoothes", "Candia", "Cappadocia", "Cilicia", "Dardania", "Epidamnum", "Epirus", "Hyrcania", "Ionia", "Libya", "Lydia", "Mauritania", "Paphos", "Rhodes",
    "Scythia", "Sparta", "Thessaly", "Thrace", "Tartary", "Umbria",
];

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Hold {
    /// Mostly free folk, and one lord with a single village.
    Free,
    /// Two lords or more, who have been at it for a while.
    Contested,
    /// Where a lord is from, and holds most of what there is.
    Home(u8),
}

/// What an island sends along to every new landing.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Boon { Swords, Food, Folk }

impl Boon {
    fn of(shape: Shape) -> Boon {
        match shape {
            Shape::Highlands | Shape::Long => Boon::Swords,
            Shape::Crescent | Shape::Ring => Boon::Food,
            Shape::Broad | Shape::Twins => Boon::Folk,
        }
    }
    /// How much of it. `skill` is that of the steward, from 0 to 1, if there is one.
    pub fn amount(self, skill: Option<f32>) -> usize {
        let (least, most) = match self { Boon::Swords => (3.0, 12.0), Boon::Food => (90.0, 360.0), Boon::Folk => (2.0, 8.0) };
        let k = skill.map_or(0.0, |s| 0.25 + 0.75 * s.clamp(0.0, 1.0));
        lerp(least, most, k).round() as usize
    }
    pub fn words(self, n: usize) -> String {
        match self {
            Boon::Swords => format!("{n} swords"),
            Boon::Food => format!("{} days of food for a hamlet", n / 30),
            Boon::Folk => format!("{n} volunteers"),
        }
    }
}

/// A captain who stayed behind to look after an island.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Steward {
    pub name: String,
    pub what: String,
    pub age: f32,
    pub skill: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Islet {
    pub seed: u32,
    pub name: String,
    /// On the chart, from 0 to 1 both ways.
    pub at: Vec2,
    /// Where one can sail from here.
    pub near: Vec<u8>,
    pub hold: Hold,
    pub boon: Boon,
    /// The lords who are there, besides the player.
    pub lords: Vec<u8>,
    /// Won by the player.
    pub won: bool,
    pub steward: Option<Steward>,
}

/// Empty where there is no campaign.
#[derive(Clone, Default, Debug, Serialize, Deserialize)]
pub struct Chart {
    pub isles: Vec<Islet>,
    /// The one the player is on.
    pub here: u8,
}

/// How many voyages away each island is from the first.
fn far(near: &[Vec<u8>]) -> Vec<usize> {
    let mut d = vec![usize::MAX; near.len()];
    d[0] = 0;
    let mut todo = VecDeque::from([0usize]);
    while let Some(a) = todo.pop_front() {
        for &b in &near[a] {
            if d[b as usize] == usize::MAX {
                d[b as usize] = d[a] + 1;
                todo.push_back(b as usize);
            }
        }
    }
    d
}

impl Chart {
    /// The player `first` is on land `seed`, and has been on the `before` ones already.
    pub fn draw(seed: u32, first: u8, before: &[voyage::Isle]) -> Chart {
        let mut r = Rng::new(seed as u64 * 7919 + first as u64 * 101 + before.len() as u64 + 5);
        let lords: Vec<u8> = (1..REALMS as u8).filter(|&l| l != first).collect();
        let n = ISLES.max(before.len() + 1 + 2 + lords.len());
        let (at, near) = lay_out(&mut r, n, before.len() + 1, lords.len());
        let d = far(&near);
        // In the order in which one gets there.
        let mut order: Vec<usize> = (0..n).collect();
        order.sort_by_key(|&i| (d[i], i));
        let mut names: Vec<&str> = NAMES.to_vec();
        let mut isles: Vec<Islet> = vec![];
        let mut seeds: Vec<u32> = before.iter().map(|b| b.seed).chain([seed]).collect();
        let mut shapes: Vec<Shape> = vec![];
        let (mut crowd, mut home) = (r.below(lords.len()), r.below(lords.len()));
        for (k, &i) in order.iter().enumerate() {
            let gone = before.get(k);
            let hold = if k <= before.len() {
                Hold::Contested
            } else if k >= n - lords.len() {
                home += 1;
                Hold::Home(lords[home % lords.len()])
            } else if (k - before.len()) % 2 == 1 {
                Hold::Free
            } else {
                Hold::Contested
            };
            let there = match hold {
                _ if k <= before.len() => lords.clone(),
                Hold::Home(l) => vec![l],
                Hold::Free => {
                    crowd += 1;
                    vec![lords[crowd % lords.len()]]
                }
                Hold::Contested => {
                    crowd += 2;
                    let mut two = vec![lords[(crowd + lords.len() - 1) % lords.len()], lords[crowd % lords.len()]];
                    two.sort();
                    two
                }
            };
            if k > before.len() {
                // Every kind of island comes up before any comes up again.
                if shapes.is_empty() {
                    shapes = Shape::ALL.to_vec();
                }
                let s = shapes.remove(r.below(shapes.len()));
                seeds.push((0..).map(|_| r.below(10_000) as u32).find(|&x| Shape::of(x) == s && !seeds.contains(&x)).unwrap());
            }
            let name = match gone {
                Some(g) => g.home.clone(),
                None => names.remove(r.below(names.len())).to_string(),
            };
            let seed = seeds[k];
            isles.push(Islet { seed, name, at: at[i], near: vec![], hold, boon: Boon::of(Shape::of(seed)), lords: there, won: gone.is_some(), steward: None });
        }
        let place = |i: u8| order.iter().position(|&o| o == i as usize).unwrap() as u8;
        for (k, &i) in order.iter().enumerate() {
            isles[k].near = near[i].iter().map(|&b| place(b)).collect();
            isles[k].near.sort();
        }
        Chart { isles, here: before.len() as u8 }
    }

    pub fn on(&self) -> bool {
        !self.isles.is_empty()
    }
    pub fn isle(&self) -> Option<&Islet> {
        self.isles.get(self.here as usize)
    }
    pub fn held(&self) -> usize {
        self.isles.iter().filter(|i| i.won).count()
    }
    pub fn complete(&self) -> bool {
        self.on() && self.isles.iter().all(|i| i.won)
    }
    /// Lords who have lost the island they are from are out of it.
    pub fn beaten(&self, lord: u8) -> bool {
        self.isles.iter().any(|i| i.won && i.hold == Hold::Home(lord))
    }
    /// The lords one meets on an island.
    pub fn lords(&self, i: usize) -> Vec<u8> {
        self.isles[i].lords.iter().copied().filter(|&l| !self.beaten(l)).collect()
    }
    /// On how many islands that the player has not won a lord is present. The more, the stronger they are everywhere.
    pub fn stake(&self, lord: u8) -> usize {
        if self.beaten(lord) { 0 } else { self.isles.iter().filter(|i| !i.won && i.lords.contains(&lord)).count() }
    }
    /// Somewhere that is not won yet, and next to an island that is.
    pub fn in_reach(&self, i: usize) -> bool {
        !self.isles[i].won && self.isles[i].near.iter().any(|&n| self.isles[n as usize].won)
    }
    pub fn choices(&self) -> Vec<usize> {
        (0..self.isles.len()).filter(|&i| self.in_reach(i)).collect()
    }
    /// From 0, where nobody stands in the way, to 4.
    pub fn might(&self, i: usize) -> usize {
        let l = self.lords(i);
        let most = l.iter().map(|&l| self.stake(l)).max().unwrap_or(0);
        match self.isles[i].hold {
            _ if l.is_empty() => 0,
            Hold::Free => 1,
            Hold::Contested => if most > 2 && l.len() > 1 { 3 } else { 2 },
            Hold::Home(_) => if most > 2 { 4 } else { 3 },
        }
    }
}

/// Places for so many islands, and the ways between them. From the first `known` there is a choice of two at least, and
/// none of the last `homes` is next to them.
fn lay_out(r: &mut Rng, n: usize, known: usize, homes: usize) -> (Vec<Vec2>, Vec<Vec<u8>>) {
    let mut best = None;
    for _ in 0..3000 {
        let mut at = vec![vec2(r.range(0.07, 0.14), r.range(0.3, 0.7))];
        while at.len() < n {
            // Of many places the one that is furthest from the others. The chart is wider than it is high.
            let gap = |p: Vec2| at.iter().map(|q| ((p - *q) * vec2(1.7, 1.0)).length()).fold(f32::MAX, f32::min);
            let p = (0..9).map(|_| vec2(r.range(0.07, 0.93), r.range(0.13, 0.84))).max_by(|a, b| gap(*a).total_cmp(&gap(*b))).unwrap();
            at.push(p);
        }
        let d = |a: usize, b: usize| ((at[a] - at[b]) * vec2(1.7, 1.0)).length();
        let mut near = vec![vec![]; n];
        let link = |near: &mut Vec<Vec<u8>>, a: usize, b: usize| {
            if !near[a].contains(&(b as u8)) {
                near[a].push(b as u8);
                near[b].push(a as u8);
            }
        };
        // Everywhere can be reached, and from most places there is more than one way on.
        let mut on = vec![0];
        while on.len() < n {
            let (a, b) = on.iter().flat_map(|&a| (0..n).map(move |b| (a, b))).filter(|p| !on.contains(&p.1)).min_by(|x, y| d(x.0, x.1).total_cmp(&d(y.0, y.1))).unwrap();
            link(&mut near, a, b);
            on.push(b);
        }
        for a in 0..n {
            let mut o: Vec<usize> = (0..n).filter(|&b| b != a).collect();
            o.sort_by(|&x, &y| d(a, x).total_cmp(&d(a, y)));
            o.iter().take(2).filter(|&&b| d(a, b) < 0.62).for_each(|&b| link(&mut near, a, b));
        }
        let steps = far(&near);
        let mut order: Vec<usize> = (0..n).collect();
        order.sort_by_key(|&i| (steps[i], i));
        let tight = (0..n).any(|a| (0..a).any(|b| d(a, b) < 0.9 / (n as f32).sqrt()));
        let home_near = order[n - homes..].iter().any(|&h| order[..known].iter().any(|&k| near[h].contains(&(k as u8))));
        let ways = order[known..].iter().filter(|&&o| order[..known].iter().any(|&k| near[o].contains(&(k as u8)))).count();
        let good = (ways >= 2) as usize * 2 + !tight as usize + !home_near as usize * 4;
        if best.as_ref().is_none_or(|b: &(usize, _, _)| b.0 < good) {
            best = Some((good, at, near));
            if good == 7 {
                break;
            }
        }
    }
    let (_, at, near) = best.unwrap();
    (at, near)
}

impl Sim {
    /// Is there a campaign here? Only where the other lords have plans of their own.
    pub(super) fn campaigns(rivals: Rivals) -> bool {
        matches!(rivals, Rivals::Contested | Rivals::War)
    }
    /// The chart for a land from before there were any.
    pub fn draw_chart(&mut self) {
        if !Sim::campaigns(self.rivals) {
            return;
        }
        self.chart = Chart::draw(self.world.seed, self.first(), &self.saga.isles);
        if self.won {
            let here = self.chart.here as usize;
            self.chart.isles[here].won = true;
        }
    }
    /// The balance has tipped on this island.
    pub(super) fn isle_won(&mut self, c: Vec2) {
        let here = self.chart.here as usize;
        let Some(i) = self.chart.isles.get_mut(here) else { return };
        i.won = true;
        let (name, hold, first) = (i.name.clone(), i.hold, self.first());
        if let Hold::Home(l) = hold {
            let text = format!("{} has lost {name}, where they are from, and is out of the campaign. No captains of theirs will meet you on the other islands.", self.lord_name(l));
            self.tell(What::Rule, c, None, &[first], text);
        }
        let (n, all) = (self.chart.held(), self.chart.isles.len());
        let text = if self.chart.complete() { format!("{name} is yours, and with it all {all} islands.") } else { format!("{name} is yours. That makes {n} of {all} islands.") };
        self.tell(What::Rule, c, None, &[first], text);
    }
    /// What a captain would be worth as a steward, from 0 to 1.
    pub fn stewardship(&self, id: Pid) -> f32 {
        (self.experience(id) / 2.0).min(1.0)
    }

    /// What the other islands send along to a landing. Returns how many volunteers there are.
    pub(super) fn bring_boons(&mut self, v: usize) -> usize {
        let (mut swords, mut food, mut folk) = (0, 0, 0);
        let here = self.chart.here as usize;
        for (_, i) in self.chart.isles.iter().enumerate().filter(|(k, i)| *k != here && i.won) {
            let n = i.boon.amount(i.steward.as_ref().map(|s| s.skill));
            match i.boon { Boon::Swords => swords += n, Boon::Food => food += n, Boon::Folk => folk += n }
        }
        self.craft.towns[v].add(Make::Swords, swords as i32);
        self.villages[v].food += food as f32;
        let mut home = None;
        for k in 0..folk {
            if k % 6 == 0 {
                home = self.plot(v, BKind::Longhouse.half(), 13.0, 70.0, 3.5, true).map(|(p, d)| self.put(v, BKind::Longhouse, p, d, 1.0));
            }
            let home = home.unwrap_or_else(|| self.villages[v].buildings.iter().copied().filter(|&b| self.buildings[b as usize].kind.is_home()).min_by_key(|&b| self.buildings[b as usize].folk.len()).unwrap());
            let sur = names::sur(&mut self.rng, |n| self.people.iter().any(|p| p.sur == n), |_| false);
            let (female, age) = (self.rng.chance(0.4), self.rng.range(18.0, 32.0));
            let id = self.spawn(v, home, female, age, sur);
            let (job, day) = (self.wanted_job(v), self.day);
            self.set_job(id, job);
            self.pm(id).remember(day, "Came over from another island to help.");
        }
        let c = self.villages[v].c;
        let what: Vec<String> = [(swords, Boon::Swords), (food, Boon::Food), (folk, Boon::Folk)].into_iter().filter(|w| w.0 > 0).map(|w| w.1.words(w.0)).collect();
        if let Some((last, rest)) = what.split_last() {
            let what = if rest.is_empty() { last.clone() } else { format!("{} and {last}", rest.join(", ")) };
            self.tell(What::Rule, c, None, &[self.first()], format!("The islands you hold have sent {what}."));
        }
        folk
    }

    /// What the lords have when somebody new comes ashore. It depends on the island, and on how much else they have.
    pub(super) fn settle_in(&mut self) {
        let Some(isle) = self.chart.isle() else { return };
        let (hold, n) = (isle.hold, self.villages.len());
        // Where it is hard to begin with, more than one hamlet has been waiting for somebody like you. That makes room
        // for a second captain as well.
        let first = self.first();
        let friends = match hold { Hold::Free => 1, Hold::Contested => 2, Hold::Home(_) => 3 };
        if let Some(home) = (0..n).find(|&v| self.villages[v].realm == first) {
            let c = self.villages[home].c;
            while self.holdings(first) < friends {
                let Some(v) = self.nearest(c, |v| self.villages[v].realm == 0) else { break };
                self.villages[v].realm = first;
                self.villages[v].hearts = [10.0; REALMS];
                self.villages[v].hearts[first as usize] = 75.0;
            }
            if friends > 1 {
                self.tell(What::Rule, c, None, &[first], format!("{friends} hamlets side with you from the first day."));
            }
        }
        for l in self.chart.lords(self.chart.here as usize) {
            let stake = self.chart.stake(l);
            let Some(seat) = (0..n).find(|&v| self.villages[v].realm == l) else { continue };
            // So many villages, so skilled, so many captains, so many walls.
            let (want, skill, captains, walls) = match hold {
                Hold::Free => (1, 0.08, 1, 0),
                Hold::Contested => ((1 + stake).min(4), 0.12 + 0.12 * stake.min(4) as f32, 1, (stake > 2) as usize),
                Hold::Home(_) => ((n as f32 * (0.32 + 0.03 * stake.min(4) as f32)) as usize, 0.7 + 0.06 * stake.min(4) as f32, 3, 1 + stake.min(3)),
            };
            // A third of the land is always free to begin with.
            while self.holdings(l) < want && self.holdings(0) > n.div_ceil(3) {
                let c = self.villages[seat].c;
                let Some(v) = self.nearest(c, |v| self.villages[v].realm == 0) else { break };
                self.villages[v].realm = l;
                self.villages[v].hearts = [10.0; REALMS];
                self.villages[v].hearts[l as usize] = if matches!(hold, Hold::Home(_)) { 80.0 } else { 66.0 };
            }
            let c = self.villages[seat].c;
            let mut own: Vec<usize> = (0..n).filter(|&v| self.villages[v].realm == l).collect();
            own.sort_by(|&a, &b| (self.villages[a].c - c).length().total_cmp(&(self.villages[b].c - c).length()));
            for &v in own.iter().cycle().skip(1).take(captains - 1) {
                if let Some(h) = self.raise_captain(v, l) {
                    self.muster(h, v, 10);
                }
            }
            if let Hold::Home(_) = hold {
                // They are at home, and have had time to call their people together.
                for (h, v) in self.banners(l).map(|h| (h.id, h.size(), self.p(h.captain).village as usize)).filter(|h| h.1 < 15).map(|h| ((h.0, 15 - h.1), h.2)).collect::<Vec<_>>() {
                    self.muster(h.0, v, h.1);
                }
            }
            for &v in own.iter().take(walls) {
                self.set_guard(v, true);
                self.finish_wall(v);
                self.craft.towns[v].add(Make::Swords, 6);
                self.craft.towns[v].add(Make::Bows, 6);
            }
            let lead: Vec<Pid> = self.hosts.iter().filter(|h| h.realm == l).map(|h| h.captain).collect();
            for c in lead {
                let s = Knack::ALL.iter().map(|_| (skill + self.rng.range(-0.08, 0.08)).clamp(0.0, 0.95)).collect();
                self.skills.insert(c, s);
            }
        }
    }
}
