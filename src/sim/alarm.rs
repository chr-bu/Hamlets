//! What a village on its guard does when somebody comes to take it: ring the bell, get in, man the gate.
use super::*;

/// How near they come before somebody sees what they are up to, and how long it takes to believe they are gone.
pub(super) const NOTICE: f32 = 120.0;
const CALM: u64 = 160;
/// Where the besiegers stand: out of reach of stones, though not of arrows.
pub const RAM: usize = 6;
const RANGE: f32 = 17.0;

#[derive(Clone, Copy, Debug)]
pub struct Alarm {
    pub since: u64,
    pub last: u64,
    pub gate: Option<usize>, // the one they are coming to
}

/// How long a walled village waits for an unwelcome host to leave, in seconds.
const PATIENCE: f32 = 60.0;

impl Sim {
    pub fn alarm(&self, v: usize) -> Option<&Alarm> {
        self.craft.alarms.get(v)?.as_ref()
    }
    /// Does this host come to take the village, or somebody in it, by force?
    pub(super) fn hostile(&self, h: &Host, v: usize) -> bool {
        if h.realm == self.villages[v].realm || h.militia.is_some() {
            return false;
        }
        let inside = |p: Vec2| self.town(v).wall.as_ref().is_some_and(|w| w.encloses(p));
        match h.order {
            Order::Village(o, d) => o as usize == v && match h.posture {
                Posture::Gentle => false,
                Posture::Firm => d != Deed::WinOver || !self.cowed(v, h.realm),
                Posture::Fierce => true,
            },
            Order::Go(p) => h.posture != Posture::Gentle && inside(p),
            Order::Attack(t) => self.host(t).is_some_and(|t| inside(t.pos)),
            Order::Hold => false,
        }
    }

    /// A village with walls that stands by its lord. It gives in to nobody, not even when the gates are
    /// broken. Those without a lord make up their own minds.
    pub(super) fn stands(&self, v: usize) -> bool {
        self.villages[v].realm != 0 && self.town(v).walled() && self.loyalty(v) >= loyal::SULLEN
    }
    /// The same with its gates still whole: whoever wants to get in has to break them.
    pub fn holds_out(&self, v: usize) -> bool {
        self.town(v).shut() && self.stands(v)
    }
    /// Whether a village would rather open to a firm realm than fight it. Only those with little love
    /// for their lord do, and only when the hosts on their way are plainly the stronger.
    pub(super) fn cowed(&self, v: usize, realm: u8) -> bool {
        !self.stands(v) && self.pressing(v, realm) > self.guard_might(v)
    }
    /// Does this host want in where the gates are shut against it?
    pub(super) fn kept_out(&self, h: &Host, v: usize) -> bool {
        let here = match h.order {
            Order::Village(o, _) => o as usize == v,
            Order::Go(p) => self.town(v).wall.as_ref().is_some_and(|w| w.encloses(p)),
            _ => false,
        };
        self.hostile(h, v) || here && h.realm != self.villages[v].realm && h.regular() && self.holds_out(v)
    }

    /// Is this host resting inside the walls of a village that stands by another lord?
    pub fn intrudes(&self, h: &Host, v: usize) -> bool {
        h.camped() && h.realm != self.villages[v].realm && self.holds_out(v) && self.town(v).wall.as_ref().is_some_and(|w| w.encloses(h.pos))
    }
    /// Once a second: such a village puts up with gentle guests. Others are asked to leave, and if they
    /// do not, the people take up arms.
    pub(super) fn outstay(&mut self, id: u32) {
        let Some(h) = self.host(id) else { return };
        let v = self.village_at(h.pos).filter(|&v| h.posture != Posture::Gentle && self.intrudes(h, v));
        let (cap, realm, pos, asked) = (h.captain, h.realm, h.pos, h.asked);
        let Some(v) = v else {
            if h.path.is_empty() && asked > 0.0 {
                // Settled, one way or the other.
                let h = self.host_mut(id).unwrap();
                h.asked = 0.0;
                h.note.clear();
            }
            return;
        };
        self.host_mut(id).unwrap().asked += 1.0;
        let vn = self.villages[v].name.clone();
        if asked == 0.0 {
            self.note(id, format!("{vn} stands by its lord, and wants us gone. We must leave, or be gentle, or be fierce."));
            let (n, to) = (self.p(cap).full(), [self.villages[v].realm, realm]);
            self.tell(What::Clash, pos, Some(cap), &to, format!("The people of {vn} ask {n} to leave."));
        } else if asked >= PATIENCE && self.defenders(v) > 1.0 && !self.hosts.iter().any(|m| m.militia == Some(v as u16)) {
            self.host_mut(id).unwrap().asked = 1.0;
            self.rise(v, id);
        }
    }

    pub(super) fn tick_alarms(&mut self) {
        if self.ticks % 10 != 0 {
            return;
        }
        self.craft.alarms.resize(self.villages.len(), None);
        self.craft.opened.resize(self.villages.len(), false);
        for v in 0..self.villages.len() {
            // Also in saves from when a village could be told to stand down.
            if self.town(v).walled() {
                self.craft.towns[v].guard = true;
            }
            if !self.town(v).guard {
                self.craft.alarms[v] = None;
                continue;
            }
            let c = self.villages[v].c;
            let foe = self.hosts.iter().filter(|h| (h.pos - c).length() < NOTICE && self.hostile(h, v)).min_by(|a, b| (a.pos - c).length().total_cmp(&(b.pos - c).length()));
            let foe = foe.map(|h| (h.captain, h.realm, h.pos, self.gate_towards(v, h)));
            let was = self.craft.alarms[v];
            let own = self.villages[v].realm;
            let Some((cap, realm, _, gate)) = foe else {
                // Those they would rather not fight are let in, and the bell falls silent. A road may wind out of sight and
                // back, so somebody already let in is not forgotten at once.
                let notice = if self.craft.opened[v] { NOTICE * 1.5 } else { NOTICE };
                let to_them = |h: &&Host| h.realm != own && h.regular() && h.posture == Posture::Firm && (h.order == Order::Village(v as u16, Deed::WinOver) || self.courts(h) == Some(v)) && (h.pos - c).length() < notice;
                let w = self.town(v).wall.as_ref();
                let guest = self.hosts.iter().find(to_them).map(|h| (h.captain, h.realm, w.is_some_and(|w| w.encloses(h.pos))));
                let Some((cap, realm, inside)) = guest else {
                    self.craft.opened[v] = false;
                    self.calm(v, false);
                    continue;
                };
                if !self.craft.opened[v] && !inside && self.town(v).shut() {
                    let why = if own == 0 { "would rather not fight" } else { "has no heart to fight for its lord" };
                    self.tell(What::Clash, c, None, &[own, realm], format!("{} {why}, and opens its gates to {}.", self.villages[v].name, self.p(cap).full()));
                }
                self.craft.opened[v] = true;
                self.calm(v, true);
                continue;
            };
            self.craft.opened[v] = false;
            self.craft.alarms[v] = Some(Alarm { since: was.map_or(self.ticks, |a| a.since), last: self.ticks, gate });
            if was.is_some() {
                continue;
            }
            self.tell(What::Clash, c, None, &[own, realm], format!("The bell is ringing in {}: {}'s host is coming.", self.villages[v].name, self.p(cap).full()));
            // Everybody drops what they are doing, one a little sooner than the other.
            for id in self.villages[v].folk.clone() {
                if !self.heeds(id) {
                    continue;
                }
                let t = self.rng.range(0.1, 2.0);
                let p = self.pm(id);
                p.path.clear();
                p.carry = Item::None;
                p.task = Task { kind: Kind::Idle, doing: true, t, r: 0 };
            }
        }
    }
    /// The bell falls silent: at once if the gates are opened, otherwise when nobody has come for a while.
    fn calm(&mut self, v: usize, opened: bool) {
        let Some(a) = self.craft.alarms[v].filter(|a| opened || self.ticks > a.last + CALM) else { return };
        self.craft.alarms[v] = None;
        // Those still on the run can stop running.
        for id in self.villages[v].folk.clone() {
            let p = self.pm(id);
            if matches!(p.task.kind, Kind::Shelter | Kind::Ready) && !p.task.doing {
                p.path.clear();
                p.task = Task { kind: Kind::Idle, doing: true, t: 1.0, r: 0 };
            }
        }
        if !opened && a.last > a.since + 200 {
            self.whisper(What::Clash, self.villages[v].c, None, self.villages[v].realm, format!("The danger is over, and {} goes back to its work.", self.villages[v].name));
        }
    }
    /// The gate that a host is on its way to.
    fn gate_towards(&self, v: usize, h: &Host) -> Option<usize> {
        let w = self.town(v).wall.as_ref().filter(|w| w.whole())?;
        let at = if h.besieging() { h.pos } else { h.path.iter().rev().copied().find(|&p| w.encloses(p)).unwrap_or(h.pos) };
        w.gates().min_by(|&a, &b| (w.segs[a].mid() - at).length().total_cmp(&(w.segs[b].mid() - at).length()))
    }
    /// Not those at sea, away with a cart, or out as spies.
    fn heeds(&self, id: Pid) -> bool {
        let p = self.p(id);
        p.host.is_none() && !p.afloat && p.carry != Item::Cart && self.spy(id).is_none()
    }

    /// What somebody does while the bell has rung. Returns whether they have heard it.
    pub(super) fn heed(&mut self, id: Pid, v: usize) -> bool {
        let Some(a) = self.alarm(v).copied() else { return false };
        if !self.heeds(id) {
            return false;
        }
        let w = self.town(v).wall.as_ref().filter(|w| w.whole());
        let safe = |p: Vec2| w.is_none_or(|w| w.encloses(p));
        let p = self.p(id);
        let able = p.of_age(self.day) && p.health > 60.0 && !p.is(Trait::Timid);
        // Round the host, not through it.
        let foes: Vec<(Vec2, f32)> = self.hosts.iter().filter(|h| (h.pos - self.villages[v].c).length() < NOTICE && self.hostile(h, v)).map(|h| (h.pos, 32.0)).collect();
        if able {
            if let Some(g) = a.gate {
                let up = self.villages[v].folk.iter().filter(|&&q| q != id && self.p(q).task.kind == Kind::Guard && self.p(q).task.r == g as u32).count();
                if up < self.watch_size(v) {
                    self.search.shun = foes;
                    self.stand_guard(id, v, g, 12.0);
                    self.search.shun.clear();
                    return true;
                }
            }
            let c = self.villages[v].c;
            let to = self.around(c, 3.0, 9.0);
            let t = self.rng.range(4.0, 8.0);
            self.search.shun = foes;
            self.go(id, Kind::Ready, to, t, 0);
            self.search.shun.clear();
            return true;
        }
        // Home, or to the hall if home is outside the wall.
        let home = p.home;
        let hall = self.villages[v].buildings.iter().copied().find(|&b| self.buildings[b as usize].kind == BKind::Hall);
        let to = if safe(self.buildings[home as usize].door()) { home } else { hall.unwrap_or(home) };
        if p.inside && self.indoors(id) == to {
            self.pm(id).task = Task { kind: Kind::Shelter, doing: true, t: 5.0, r: to };
            return true;
        }
        let door = self.buildings[to as usize].door();
        self.search.shun = foes;
        self.go(id, Kind::Shelter, door, 5.0, to);
        self.search.shun.clear();
        true
    }
    /// The house somebody is in, if they are in one.
    pub(super) fn indoors(&self, id: Pid) -> u32 {
        let p = self.p(id);
        if p.task.kind == Kind::Shelter { p.task.r } else { p.home }
    }
    /// How many man a gate that is under attack.
    pub(super) fn watch_size(&self, v: usize) -> usize {
        5 + self.villages[v].folk.len() / 15
    }

    /// What it takes to storm a village: those who fall before the gate, and those needed behind it.
    pub fn storm(&self, v: usize) -> f32 {
        let (n, t) = (self.defence(v) * 0.9, self.town(v));
        if !t.shut() {
            return n;
        }
        n * 1.3 + self.watch_size(v) as f32 * if self.shops(v).contains(&Shop::Pots) { 2.1 } else { 1.4 } * t.wall.as_ref().map_or(0.0, |w| w.gate)
    }

    /// The gate a host is beating on, and the way out from it.
    pub fn before_gate(&self, h: &Host) -> Option<(Vec2, Vec2)> {
        if !h.besieging() {
            return None;
        }
        let v = self.nearest(h.pos, |_| true)?;
        let w = self.town(v).wall.as_ref()?;
        let g = w.gates().min_by(|&a, &b| (w.segs[a].mid() - h.pos).length().total_cmp(&(w.segs[b].mid() - h.pos).length()))?;
        let g = &w.segs[g];
        Some((g.mid(), (g.mid() - g.within(1.0)).normalize_or(Vec2::X)))
    }
    /// Where the k-th of a host stands before a gate: six at the ram, the others in rows round about.
    /// None where there is no room for them.
    pub(super) fn siege_place(&self, gate: Vec2, out: Vec2, k: usize) -> Option<Vec2> {
        if k < RAM {
            return Some(gate + out * (2.3 + (k / 2) as f32 * 1.15) + out.perp() * if k % 2 == 0 { 0.62 } else { -0.62 });
        }
        const WIDE: usize = 15;
        let (row, i) = ((k - RAM) / WIDE, (k - RAM) % WIDE);
        // From the middle outwards.
        let side = if i % 2 == 0 { 1.0 } else { -1.0 } * ((i + 1) / 2) as f32 + (row % 2) as f32 * 0.5;
        let p = gate + Vec2::from_angle(side * 0.1).rotate(out) * (RANGE + row as f32 * 1.7);
        self.world.line_clear(gate + out * 5.0, p).then_some(p)
    }
}
