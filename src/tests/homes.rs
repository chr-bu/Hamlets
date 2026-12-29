//! Houses, and the room they give for children.
use super::*;

#[test]
fn children_need_room() {
    let mut s = Sim::new(7, Rivals::None);
    // A large village, so that size alone is not what holds children back.
    let v = (0..s.villages.len()).max_by_key(|&v| s.beds(v)).unwrap();
    let (beds, folk) = (s.beds(v), s.villages[v].folk.clone());
    let room: Vec<f32> = [0.85, 1.05, 1.25].into_iter().map(|full| {
        s.villages[v].folk = folk.iter().copied().cycle().take((beds as f32 * full) as usize).collect();
        s.elbow_room(v)
    }).collect();
    assert!(beds >= 90 && room[0] == 1.0 && room[1] > 0.3 && room[1] < 0.7 && room[2] == 0.0, "room for {beds}, {room:?}");
}

#[test]
fn a_full_village_builds_when_it_has_the_timber() {
    let mut s = Sim::new(7, Rivals::None);
    let count = |s: &Sim, v: usize| s.villages[v].buildings.iter().filter(|&&b| s.buildings[b as usize].kind.is_home()).count();
    // Crowded, with every house lived in and none being built.
    let v = (0..s.villages.len()).find(|&v| {
        let homes: Vec<u32> = s.villages[v].buildings.iter().copied().filter(|&b| s.buildings[b as usize].kind.is_home()).collect();
        s.elbow_room(v) < 1.0 && homes.iter().all(|&b| !s.buildings[b as usize].folk.is_empty())
    }).unwrap();
    let had = count(&s, v);
    s.villages[v].wood = 0.0;
    assert!(s.no_house(v).unwrap().contains("60 timber"));
    let mut rich = decode(&encode(&s).unwrap()).unwrap();
    let day = |s: &mut Sim, v: usize, wood: f32| {
        let from = s.day as u32;
        while s.day as u32 == from || s.dawn > 0 {
            s.villages[v].wood = wood;
            s.tick();
        }
    };
    day(&mut s, v, 40.0);
    assert_eq!(count(&s, v), had);
    day(&mut rich, v, 100.0);
    assert_eq!(count(&rich, v), had + 1);
    assert_eq!(rich.no_house(v), None);
}
