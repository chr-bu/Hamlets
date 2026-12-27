//! What there is to tell. Everything that happens is written down, together with the lords it concerns
//! and the lords who heard of it. Whoever shows the news picks out what one lord may know.
use super::*;

/// How many pieces of news are kept.
const KEPT: usize = 1000;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum What { Birth, Death, Love, Rule, Clash, Feast, Work, Wild }

#[derive(Clone, Serialize, Deserialize)]
pub struct Event {
    pub day: f32,
    pub what: What,
    pub text: String,
    pub pos: Vec2,
    pub who: Option<Pid>,
    pub heard: Heard,
}

/// How far a piece of news travels beyond the lords it concerns.
#[derive(Clone, Copy, PartialEq)]
enum Reach { All, Witnesses, Nobody }

/// For each of the four lords: 0 has not heard, 1 has heard, 2 it concerns them. Packed into one byte,
/// in threes, from 5 and up. Older saves have the number of the one realm it concerned, 0 to 4, and all heard.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Heard(u8);
impl Heard {
    fn new(how: impl Fn(u8) -> u8) -> Self {
        Heard((1..REALMS as u8).rev().fold(0, |n, r| n * 3 + how(r)) + 5)
    }
    fn how(self, realm: u8) -> u8 {
        match self.0 {
            0..5 => 1 + (self.0 == realm && realm > 0) as u8,
            n if realm > 0 => (n - 5) / 3u8.pow(realm as u32 - 1) % 3,
            _ => 0,
        }
    }
    pub fn known_to(self, realm: u8) -> bool {
        self.how(realm) > 0
    }
    pub fn concerns(self, realm: u8) -> bool {
        self.how(realm) == 2
    }
}

impl Sim {
    /// News for everybody, and above all for the realms named. A fight is only heard of by those in it,
    /// and by those who have somebody there to see it.
    pub fn tell(&mut self, what: What, pos: Vec2, who: Option<Pid>, realms: &[u8], text: String) {
        self.write_down(what, pos, who, realms, if what == What::Clash { Reach::Witnesses } else { Reach::All }, text);
    }
    /// News of a host, which is no news to those who have nobody there.
    pub(super) fn tell_host(&mut self, at: Vec2, who: Option<Pid>, realm: u8, text: String) {
        self.write_down(What::Rule, at, who, &[realm], Reach::Witnesses, text);
    }
    /// Word to one lord, and nobody else.
    pub(super) fn whisper(&mut self, what: What, pos: Vec2, who: Option<Pid>, realm: u8, text: String) {
        self.write_down(what, pos, who, &[realm], Reach::Nobody, text);
    }
    fn write_down(&mut self, what: What, pos: Vec2, who: Option<Pid>, realms: &[u8], reach: Reach, text: String) {
        let heard = Heard::new(|r| {
            if realms.contains(&r) {
                2
            } else {
                (reach == Reach::All || reach == Reach::Witnesses && self.witnessed(r, pos)) as u8
            }
        });
        self.events.push_back(Event { day: self.day, what, text, pos, who, heard });
        if self.events.len() > KEPT {
            self.events.pop_front();
        }
    }
    /// The other lords have no fog to look through yet.
    fn witnessed(&self, realm: u8, at: Vec2) -> bool {
        !self.plays(realm) || self.in_sight(realm, at)
    }
    /// What a lord knows of, the newest first.
    pub fn news(&self, realm: u8) -> impl Iterator<Item = &Event> {
        self.events.iter().rev().filter(move |e| e.heard.known_to(realm))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_heard_fits_in_a_byte() {
        for old in 0..5 {
            for r in 1..5 {
                assert!(Heard(old).known_to(r) && Heard(old).concerns(r) == (old == r));
            }
        }
        for k in 0..81u8 {
            let want = [k % 3, k / 3 % 3, k / 9 % 3, k / 27];
            let h = Heard::new(|r| want[r as usize - 1]);
            assert!((1..5).all(|r| h.how(r) == want[r as usize - 1]) && h.0 >= 5, "{want:?}");
        }
    }
}
