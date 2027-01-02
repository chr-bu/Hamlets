//! Hosts that face each other, fight and win, and villagers who take up arms.
use super::loyal::Won;
use super::*;

impl Sim {
    /// Rival hosts in one village do not share the fire. They face each other until one backs down
    /// or loses patience. Returns whether that is what this host is busy with.
    pub(super) fn stand_off(&mut self, id: u32) -> bool {
        let me = self.host(id).unwrap();
        let v = if me.camped() { self.village_at(me.pos) } else { None };
        let foe = v.and_then(|v| {
            let c = self.villages[v].c;
            let there = |h: &&Host| h.realm != me.realm && h.camped() && h.at(c);
            // Keep to the one already faced, if still there.
            self.hosts.iter().filter(there).max_by_key(|h| (me.facing().is_some_and(|f| f.0 == h.id), h.size()))
        });
        let (Some(v), Some(foe)) = (v, foe) else {
            let h = self.host_mut(id).unwrap();
            if matches!(h.state, State::Facing { .. } | State::Barred(_)) {
                // The way is clear again.
                let then = h.state.then().filter(|_| h.order == Order::Hold && h.path.is_empty());
                h.state = State::Free;
                if let Some(o) = then {
                    self.order(id, o);
                }
            }
            return false;
        };
        let t = me.facing().filter(|f| f.0 == foe.id).map_or(0.0, |f| f.1) + 1.0;
        // Friends in the same village stand together.
        let c = self.villages[v].c;
        let side = |r: u8| self.hosts.iter().filter(|h| h.realm == r && h.camped() && h.at(c)).map(|h| self.might(h)).sum::<f32>();
        let (mine, theirs) = (side(me.realm), side(foe.realm));
        let (stronger, weaker) = (mine >= theirs * 1.5, theirs >= mine * 1.5);
        let owner = self.villages[v].realm;
        // Where the village belongs to neither, whoever came last is the visitor.
        let visitor = owner != me.realm && (owner == foe.realm || (me.halted, foe.id) < (foe.halted, me.id));
        let pressed = self.plays(foe.realm) && foe.posture != Posture::Gentle;
        let attack = if self.plays(me.realm) {
            match me.posture {
                Posture::Gentle => false,
                Posture::Firm => t >= 25.0 && mine >= theirs,
                Posture::Fierce => t >= 2.0,
            }
        } else {
            self.contends() && stronger && t >= 8.0
        };
        let leave = (weaker && t >= if pressed { 3.0 } else { 20.0 }) || (visitor && !stronger && t >= 40.0) || (visitor && t >= 120.0);
        let (foe_id, foe_cap, foe_realm, first) = (foe.id, foe.captain, foe.realm, me.facing().is_none() && foe.facing().is_none());
        let (realm, cap, pos) = (me.realm, me.captain, me.pos);
        let (n, fnm, vn) = (self.p(cap).full(), self.p(foe_cap).full(), self.villages[v].name.clone());
        let to = &[realm, foe_realm];
        let day = self.day;
        let h = self.host_mut(id).unwrap();
        h.state = State::Facing { foe: foe_id, secs: t, then: h.state.then() };
        if first {
            let (me, foe) = (self.host(id).unwrap().state.then().is_some(), self.host(foe_id).unwrap().state.then().is_some());
            let text = match (me, foe) {
                (true, false) => format!("{fnm} bars the way through {vn} to {n}."),
                (false, true) => format!("{n} bars the way through {vn} to {fnm}."),
                _ => format!("{n} and {fnm} have drawn up their hosts across the green in {vn}."),
            };
            self.tell(What::Clash, pos, Some(foe_cap), to, text);
        }
        if attack {
            self.tell(What::Clash, pos, Some(cap), to, format!("{n} has lost patience and attacks {fnm} in {vn}."));
            self.interrupted(id);
            self.order(id, Order::Attack(foe_id));
            return true;
        }
        if leave {
            let home = self.nearest_on_foot(pos, |o| o != v && self.villages[o].realm == realm);
            if let Some(o) = home {
                self.order(id, Order::Village(o as u16, Deed::Visit));
                let weary = self.ticks + 3_000;
                let h = self.host_mut(id).unwrap();
                if !h.path.is_empty() {
                    h.state = State::Yielding;
                    h.think = h.think.max(150.0);
                    h.weary = weary;
                    self.tell(What::Clash, pos, Some(cap), to, format!("{n} has backed down and left {vn} to {fnm}."));
                    self.pm(cap).remember(day, format!("Backed down before {fnm} in {vn}."));
                    self.pm(cap).mood = (self.p(cap).mood - 8.0).max(5.0);
                    return true;
                }
            } else if !self.plays(realm) && self.holdings(realm) == 0 {
                return false; // nowhere left to go: they lay down the banner instead
            }
        }
        true
    }

    pub fn defenders(&self, v: usize) -> f32 {
        let vil = &self.villages[v];
        let able = self.able(v).count() as f32;
        able * 0.4 * (0.25 + 0.75 * vil.hearts[vil.realm as usize] / 100.0)
    }

    /// Villagers take up arms against a fierce host.
    pub(super) fn rise(&mut self, v: usize, foe: u32) {
        let n = self.defenders(v).ceil() as usize;
        let own = self.villages[v].realm;
        let day = self.day;
        let lead = self.villages[v].folk.iter().copied().filter(|&p| self.p(p).host.is_none() && (18.0..56.0).contains(&self.p(p).age(day))).max_by(|&a, &b| self.p(a).skill.total_cmp(&self.p(b).skill));
        let (Some(lead), true) = (lead, n > 1) else {
            let cap = self.host(foe).unwrap().captain;
            let r = self.host(foe).unwrap().realm;
            return self.change_hands(v, r, cap, Won::Seized);
        };
        let h = self.new_host(own, lead);
        self.host_mut(h).unwrap().militia = Some(v as u16);
        self.muster_militia(h, v, n);
        let (c, name) = (self.villages[v].c, self.villages[v].name.clone());
        self.host_mut(h).unwrap().pos = c;
        self.host_mut(h).unwrap().order = Order::Attack(foe);
        let fr = self.host(foe).unwrap().realm;
        let gear: Vec<Make> = self.host(h).unwrap().members.iter().filter_map(|&p| self.gear(p)).collect();
        let with = if gear.is_empty() { String::new() } else { format!(", with {} from the smithy", craft::listed(&gear)) };
        self.tell(What::Clash, c, Some(lead), &[own, fr], format!("The people of {name} have taken up arms{with}."));
    }

    fn muster_militia(&mut self, h: u32, v: usize, n: usize) {
        // Those who know how come first.
        let mut c: Vec<Pid> = self.able(v).filter(|&p| !self.p(p).is(Trait::Timid)).collect();
        c.sort_by(|&a, &b| self.prowess(b).total_cmp(&self.prowess(a)));
        c.truncate(n);
        for p in c {
            self.enlist(h, p);
        }
        for p in self.host(h).unwrap().members.clone() {
            let bows = self.bow_room(self.host(h).unwrap());
            let m = self.take_weapon(v, self.hand_for(p).map(|w| w.0), bows);
            self.set_gear(p, m);
        }
        let hm = self.host_mut(h).unwrap();
        hm.strength0 = hm.size();
    }

    pub(super) fn fight(&mut self, id: u32) {
        let h = self.host(id).unwrap();
        let Order::Attack(foe) = h.order else {
            self.host_mut(id).unwrap().state = State::Free;
            return;
        };
        let Some(e) = self.host(foe) else {
            let hm = self.host_mut(id).unwrap();
            hm.state = State::Free;
            hm.order = Order::Hold;
            return;
        };
        // A captain with followers left stands behind them, and is only struck by those who get that far.
        let (safe, theirs) = (self.shielded(h), self.shielded(e).then_some(e.captain));
        let enemies: Vec<(Pid, Vec2)> = e.members.iter().chain([&e.captain]).map(|&m| (m, self.p(m).pos)).collect();
        let ours: Vec<Pid> = h.members.iter().copied().chain([h.captain]).collect();
        let cap = h.captain;
        let mid = |l: &[Pid]| l.iter().map(|&m| self.p(m).pos).sum::<Vec2>() / l.len().max(1) as f32;
        let (us, them) = (mid(&h.members), mid(if e.members.is_empty() { std::slice::from_ref(&e.captain) } else { &e.members }));
        let away = (us - them).normalize_or((self.p(cap).pos - them).normalize_or(Vec2::X));
        // As far back as there is room for.
        let post = [8.0, 6.0, 4.0, 2.0].into_iter().map(|k| us + away * k).find(|&p| self.world.walkable(p)).unwrap_or(us);
        let fierce = h.posture == Posture::Fierce || e.posture == Posture::Fierce;
        let trained = (if h.militia.is_some() { 0.8 } else { 1.1 }) * (1.0 + 0.3 * self.knack(cap, Knack::Battle));
        let mut hits = vec![];
        for &m in &ours {
            let p = self.p(m);
            let far = |a: &(Pid, Vec2)| (a.1 - p.pos).length() + if theirs == Some(a.0) { 7.0 } else { 0.0 };
            let Some(&(t, tp)) = enemies.iter().min_by(|a, b| far(a).total_cmp(&far(b))) else { break };
            let d = tp - p.pos;
            let l = d.length();
            let brave = if p.is(Trait::Brave) { 1.25 } else { 1.0 };
            // The captain makes for the place behind the line, but in a wide arc round any enemy.
            let retreat = Some(post - p.pos).filter(|d| m == cap && safe && (d.length() > 0.8 || l < 7.0)).map(|to| {
                let dir = to.normalize_or_zero() - d.normalize_or_zero() * ((8.0 - l) * 0.4).max(0.0);
                let step = |dir: Vec2| p.pos + dir.normalize_or_zero() * 3.2 * DT;
                [dir, -d, dir.perp(), -dir.perp()].into_iter().map(step).find(|&n| self.world.walkable(n)).unwrap_or(p.pos)
            });
            let swing = (self.ticks + m as u64 * 7) % 24 == 0;
            let arms = self.gear(m).map(|g| g.spec());
            let bow = arms.as_ref().and_then(|a| a.shot).filter(|s| l > 3.0 && l < s.spec().range);
            let harm = arms.map_or(1.0, |a| a.harm);
            let keen = 1.0 + 0.25 * self.knack(m, Knack::Arms);
            let q = self.pm(m);
            q.task.kind = Kind::Fight;
            q.yaw = turn(q.yaw, d.x.atan2(d.y), DT * 9.0);
            if m == cap && safe {
                q.pos = retreat.unwrap_or(q.pos);
            } else if bow.is_none() && l > 1.25 {
                q.pos += d / l * 2.6 * DT;
            }
            if let Some(s) = bow {
                if (self.ticks + m as u64 * 7) % 50 == 0 {
                    self.loose(m, 1.3, s, t, fierce);
                }
            } else if l <= 1.25 && swing {
                hits.push((t, self.rng.range(4.0, 17.0) * trained * brave * harm * keen));
            }
        }
        let at = self.host(id).unwrap().pos;
        if self.ticks % 20 == 0 {
            self.learn(cap, Knack::Battle, 0.002);
            for &m in ours.iter().filter(|&&m| m != cap) {
                self.learn(m, Knack::Arms, 0.002);
            }
        }
        for (t, dmg) in hits {
            if self.p(t).host == Some(foe) {
                let dmg = self.blunted(t, dmg);
                self.hurt(t, dmg, fierce);
            }
        }
        let Some(e) = self.host(foe) else { return self.after_fight(id, None, at) };
        if e.size() * 5 < e.strength0 * 2 || e.size() <= 2 {
            self.after_fight(id, Some(foe), at);
        }
    }

    /// Swords down, and back into line.
    pub(super) fn at_ease(&mut self, id: u32, at: Vec2) {
        let Some(h) = self.host(id) else { return };
        for m in h.members.clone().into_iter().chain([h.captain]) {
            self.pm(m).task.kind = Kind::March;
        }
        let h = self.host_mut(id).unwrap();
        h.state = State::Free;
        h.path.clear();
        h.trail.clear();
        h.trail.push_front(at);
    }

    fn after_fight(&mut self, id: u32, loser: Option<u32>, at: Vec2) {
        let Some(h) = self.host(id) else { return };
        let (realm, cap, mine) = (h.realm, h.captain, h.militia);
        let lost_v = loser.and_then(|l| self.host(l)).and_then(|l| l.militia);
        let cn = self.p(cap).full();
        let mut to = vec![realm];
        self.at_ease(id, at);
        self.host_mut(id).unwrap().order = Order::Hold;
        if let Some(l) = loser.and_then(|l| self.host(l)) {
            let (lr, lid, ln) = (l.realm, l.id, self.p(l.captain).full());
            to.push(lr);
            self.tell(What::Clash, at, Some(cap), &to, format!("{cn} drove off {ln}."));
            let beaten = self.host(lid).unwrap().captain;
            self.blooded(id, lid);
            self.learn(cap, Knack::Battle, 0.09);
            self.learn(beaten, Knack::Battle, 0.04);
            if self.host(lid).unwrap().regular() && self.p(beaten).dead.is_none() {
                let day = self.day;
                self.toil.beaten.insert(beaten, day);
                // They stay in the retinue, to be called again.
                if lr == self.first() && !self.waits(beaten) {
                    self.saga.waiting.push(beaten);
                }
                self.pm(beaten).remember(day, format!("Was beaten by {cn}, and has to rest before leading again."));
            }
            self.drop_all(lid);
            self.disband(lid);
        }
        self.claim(id, at, &to);
        if let Some(v) = lost_v {
            self.change_hands(v as usize, realm, cap, Won::Taken);
        }
        if mine.is_some() {
            return self.disband(id);
        }
        self.go_back(id);
    }

    /// Once a second, for those who are after somebody: shoot, close in, or find that they are gone.
    pub(super) fn pursue(&mut self, id: u32) {
        let Some(h) = self.host(id) else { return };
        let (Order::Attack(t), pos) = (h.order, h.pos) else { return };
        let Some(e) = self.host(t).map(|e| e.pos) else {
            self.host_mut(id).unwrap().order = Order::Hold;
            // Villagers have no errand to go back to, and go home.
            return self.go_back(id);
        };
        let far = (e - pos).length();
        let (fighting, besieging) = (h.fighting(), h.besieging());
        if far < 11.0 {
            for x in [id, t] {
                self.interrupted(x);
                let h = self.host_mut(x).unwrap();
                if !h.fighting() {
                    h.state = State::Fighting;
                    h.strength0 = h.size();
                    h.path.clear();
                }
            }
            self.host_mut(t).unwrap().order = Order::Attack(id);
        } else if !fighting {
            if far < 30.0 && !besieging {
                self.volley(id, t);
                if self.host(t).is_some_and(|h| h.order != Order::Attack(id)) {
                    self.volley(t, id);
                }
            }
            if (self.ticks / 20) % 4 == 0 {
                self.order(id, Order::Attack(t));
            }
        }
    }
}
