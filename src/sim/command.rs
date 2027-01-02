//! Everything somebody who plays a lord can ask for. All of it goes through `obey`, which makes sure
//! that they only give orders to their own.
use super::*;

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Command {
    March(u32, Order),
    Bearing(u32, Posture),
    /// March hard whenever this host pursues another, or no longer.
    Force(u32, bool),
    /// Begin on a wall round a village, or stop building.
    Wall(u16, bool),
    /// The smith goes back to tools and household wares.
    RestSmith(u16),
    /// A new captain from a village, or one who has been waiting to be called on.
    Captain(u16, Option<Pid>),
    SendSpy(u16),
    PostSpy(Pid, Post),
    /// No more war with the other lords, after a victory.
    Peace,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Answer {
    No,
    Done,
    Host(u32),
    Person(Pid),
}

impl Sim {
    pub fn obey(&mut self, realm: u8, c: Command) -> Answer {
        let own_host = |s: &Self, h: u32| s.host(h).is_some_and(|h| h.realm == realm && h.regular());
        let own_village = |s: &Self, v: u16| s.villages.get(v as usize).is_some_and(|v| v.realm == realm);
        match c {
            Command::March(h, o) if own_host(self, h) => {
                // They come back from driving off somebody who is near the village they are winning over. Anything else
                // they are told makes them forget about it.
                self.interrupted(h);
                let back = self.host(h).unwrap().resume.filter(|r| match o {
                    Order::Attack(t) => self.host(t).is_some_and(|t| (t.pos - self.villages[r.0 as usize].c).length() < alarm::NOTICE),
                    _ => false,
                });
                let done = self.order(h, o);
                if let Some(h) = self.host_mut(h).filter(|h| done || !h.fighting()) {
                    h.resume = back;
                }
                return if done { Answer::Done } else { Answer::No };
            }
            Command::Bearing(id, p) if own_host(self, id) => {
                let h = self.host_mut(id).unwrap();
                // Turning fierce, perhaps because of an enemy, is not yet an order to attack the village they are talking to.
                if p == Posture::Fierce && h.posture != p && h.camped() && matches!(h.order, Order::Village(_, Deed::WinOver)) {
                    h.order = Order::Hold;
                }
                h.posture = p;
            }
            Command::Force(h, true) if own_host(self, h) => { self.toil.forced.insert(h); }
            Command::Force(h, false) if own_host(self, h) => { self.toil.forced.remove(&h); }
            Command::Wall(v, on) if own_village(self, v) => self.set_guard(v as usize, on),
            Command::RestSmith(v) if own_village(self, v) => self.craft.towns[v as usize].order = None,
            Command::Captain(v, call) if own_village(self, v) && self.loyal(v as usize) && self.captains(realm) < self.captain_limit(realm) => {
                let v = v as usize;
                let Some(h) = (match call { Some(c) => self.call_up(c, v), None => self.raise_captain(v, realm) }) else { return Answer::No };
                self.muster(h, v, 5);
                return Answer::Host(h);
            }
            // Only the first player has spies, so far.
            Command::SendSpy(v) if realm == self.first() && (v as usize) < self.villages.len() && !own_village(self, v) => return self.send_spy(v as usize).map_or(Answer::No, Answer::Person),
            Command::PostSpy(id, p) if realm == self.first() && self.spy(id).is_some() => self.post_spy(id, p),
            Command::Peace if self.won => self.make_peace(),
            _ => return Answer::No,
        }
        Answer::Done
    }
}
