use super::*;

#[test]
fn nobody_commands_what_is_not_theirs() {
    let mut s = Sim::new(7, Rivals::Contested);
    let theirs = s.banners(2).next().map(|h| (h.id, h.order, h.posture)).expect("the Red Thane has a host");
    let v = s.villages.iter().position(|v| v.realm == 2).unwrap();
    let ours = s.villages.iter().position(|v| v.realm == PLAYER).unwrap();
    for c in [Command::March(theirs.0, Order::Go(s.villages[ours].c)), Command::Bearing(theirs.0, Posture::Fierce), Command::Wall(v as u16, true), Command::RestSmith(v as u16), Command::Captain(v as u16, None), Command::SendSpy(ours as u16), Command::Peace, Command::Wall(9999, true), Command::March(9999, Order::Hold)] {
        assert_eq!(s.obey(PLAYER, c), Answer::No, "{c:?}");
    }
    let h = s.host(theirs.0).unwrap();
    assert!((h.id, h.order, h.posture) == theirs && !s.town(v).guard, "they obeyed a stranger");
    // The same orders from their own lord are followed.
    assert_eq!(s.obey(2, Command::Bearing(theirs.0, Posture::Fierce)), Answer::Done);
    assert_eq!(s.obey(2, Command::Wall(v as u16, true)), Answer::Done);
    assert!(s.host(theirs.0).unwrap().posture == Posture::Fierce && s.town(v).guard);
}
