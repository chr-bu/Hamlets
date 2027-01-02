//! Tests that click through the interface.
use super::*;
use crate::gfx::scene::Camera;

const W: f32 = 2560.0;
const H: f32 = 1440.0;

fn game() -> (egui::Context, Game) {
    let mut g = Game::new(Sim::new(7, Rivals::None));
    g.size = glam::vec2(W, H);
    g.mode = Mode::Play;
    let ctx = egui::Context::default();
    setup(&ctx);
    (ctx, g)
}
fn pass(ctx: &egui::Context, g: &mut Game, events: Vec<egui::Event>) -> Vec<(String, Pos2)> {
    let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(W, H))), events, ..Default::default() };
    let out = ctx.run(input, |c| draw(c, g));
    out.shapes.iter().filter_map(|s| match &s.shape {
        egui::Shape::Text(t) => Some((t.galley.text().to_string(), t.pos + t.galley.size() * 0.5)),
        _ => None,
    }).collect()
}
/// Find a piece of text on the screen and click it.
fn click(ctx: &egui::Context, g: &mut Game, what: &str) {
    pass(ctx, g, vec![]);
    let seen = pass(ctx, g, vec![]);
    let at = seen.iter().find(|s| s.0 == what).unwrap_or_else(|| panic!("no '{what}' among {seen:?}")).1;
    pass(ctx, g, vec![egui::Event::PointerMoved(at)]);
    for pressed in [true, false] {
        pass(ctx, g, vec![egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() }]);
    }
}

#[test]
fn orders_through_the_menu_reach_the_captain() {
    let (ctx, mut g) = game();
    g.update(0.01);
    let home = g.sim.villages.iter().position(|v| v.realm == PLAYER).unwrap();
    let to = g.sim.villages[home].near[0] as usize;
    g.goal = Camera { at: g.sim.villages[to].c, y: 0.0, yaw: 0.5, dist: 200.0, tilt: 0.0 };
    g.cam = g.goal.clone();
    g.update(0.001);
    let px = g.project(g.on_ground(g.sim.villages[to].c)).unwrap();
    let wide = |ctx: &egui::Context| ctx.memory(|m| m.area_rect("captains")).unwrap().width();
    pass(&ctx, &mut g, vec![]);
    pass(&ctx, &mut g, vec![]);
    let narrow = wide(&ctx);
    g.right_click(px);
    assert_eq!(g.ask.map(|a| a.0), Some(to));
    click(&ctx, &mut g, "Win them over");
    let seen = pass(&ctx, &mut g, vec![]);
    pass(&ctx, &mut g, vec![]);
    assert!(seen.iter().any(|s| s.0 == "Halt") && (wide(&ctx) - narrow).abs() < 1.0, "the box grows from {narrow} to {}", wide(&ctx));
    let h = g.sim.host(g.active.unwrap()).unwrap();
    assert_eq!(h.order, Order::Village(to as u16, Deed::WinOver));
    assert!(!h.path.is_empty());
    click(&ctx, &mut g, "Firm");
    assert_eq!(g.sim.host(g.active.unwrap()).unwrap().posture, Posture::Firm);
    for on in [true, false] {
        click(&ctx, &mut g, "Haste");
        assert_eq!(g.sim.toil.forced.contains(&g.active.unwrap()), on);
    }
    click(&ctx, &mut g, "8×");
    assert_eq!(g.speed, 8.0);
}

#[test]
fn every_captain_has_a_box_of_the_same_height() {
    let (ctx, mut g) = game();
    let first = g.sim.host(g.active.unwrap()).unwrap().clone();
    for k in 1..5 {
        let h = Host { id: 9000 + k, ..first.clone() };
        g.sim.hosts.push(h);
    }
    pass(&ctx, &mut g, vec![]);
    let seen = pass(&ctx, &mut g, vec![]);
    let at = |what: &str| seen.iter().filter(|s| s.0 == what).map(|s| s.1.y).collect::<Vec<_>>();
    let (names, buttons) = (at(&g.sim.p(first.captain).full()), at("Gentle"));
    let tall: Vec<f32> = names.iter().zip(&buttons).map(|(a, b)| b - a).collect();
    assert!(tall.len() == 5 && tall.iter().all(|t| (t - tall[0]).abs() < 0.5 && *t < 75.0), "from name to buttons {tall:?}");
}

#[test]
fn a_rival_host_in_the_village_can_be_told_apart_and_attacked() {
    let (ctx, mut g) = game();
    g.sim = Sim::new(7, Rivals::Neighbourly);
    let home = g.sim.villages.iter().position(|v| v.realm == PLAYER).unwrap();
    let foe = g.sim.hosts.iter().find(|h| h.realm != PLAYER).unwrap().id;
    let c = g.sim.villages[home].c;
    let all: Vec<Pid> = { let h = g.sim.host(foe).unwrap(); h.members.iter().copied().chain([h.captain]).collect() };
    for p in &all {
        g.sim.pm(*p).pos = c + glam::vec2(6.0, 3.0);
    }
    let h = g.sim.host_mut(foe).unwrap();
    (h.pos, h.order, h.think) = (c + glam::vec2(4.0, 2.0), Order::Hold, 900.0);
    for _ in 0..600 {
        g.sim.tick();
    }
    let own: Vec<Pid> = { let h = g.sim.host(g.active.unwrap()).unwrap(); h.members.iter().copied().chain([h.captain]).collect() };
    let gap = all.iter().flat_map(|a| own.iter().map(move |b| (*a, *b))).map(|(a, b)| (g.sim.p(a).pos - g.sim.p(b).pos).length()).fold(99.0, f32::min);
    assert!(gap > 0.6, "the camps overlap: {gap}");
    g.ask = Some((home, glam::vec2(900.0, 500.0)));
    let n = g.sim.p(g.sim.host(foe).unwrap().captain).name.clone();
    click(&ctx, &mut g, &format!("Attack {n}'s host"));
    assert_eq!(g.sim.host(g.active.unwrap()).unwrap().order, Order::Attack(foe));
    for _ in 0..100 {
        g.sim.tick();
    }
    assert!(g.sim.host(foe).is_none_or(|h| h.fighting()));
    // The card of a follower offers the same.
    g.sim = Sim::new(7, Rivals::Neighbourly);
    g.active = g.sim.hosts.iter().find(|h| h.realm == PLAYER).map(|h| h.id);
    let h = g.sim.hosts.iter().find(|h| h.realm != PLAYER).unwrap();
    g.sel = Sel::Person(h.captain);
    let t = format!("Send {} to attack {}'s host", g.sim.p(g.sim.host(g.active.unwrap()).unwrap().captain).name, g.sim.p(h.captain).name);
    click(&ctx, &mut g, &t);
    assert!(matches!(g.sim.host(g.active.unwrap()).unwrap().order, Order::Attack(_)));
}

fn press(ctx: &egui::Context, g: &mut Game, pos: Pos2, pressed: bool) {
    pass(ctx, g, vec![egui::Event::PointerMoved(pos), egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() }]);
}

#[test]
fn the_choice_after_a_defeat() {
    let (ctx, mut g) = game();
    g.sim.rivals = Rivals::War;
    g.sim.fate.lost.insert(g.me);
    g.update(0.01);
    assert!(g.fallen);
    let t = g.sim.ticks;
    (0..20).for_each(|_| g.update(0.1));
    assert_eq!(g.sim.ticks, t);
    click(&ctx, &mut g, "Watch what becomes of it");
    (0..20).for_each(|_| g.update(0.1));
    assert!(!g.fallen && g.sim.ticks > t);
    g.mode = Mode::Menu;
    click(&ctx, &mut g, "Leave this land");
    assert!(g.fallen && g.mode == Mode::Play);
    click(&ctx, &mut g, "Try this land again");
    assert!(!g.fallen && !g.sim.lost(g.me) && g.sim.rivals == Rivals::War && g.sim.holdings(g.me) == 1 && g.sim.world.seed == 7);
}

#[test]
fn a_campaign_from_the_chart_to_the_end() {
    let (ctx, _) = game();
    let mut g = Game::new(Sim::new(7, Rivals::Contested));
    (g.size, g.mode) = (glam::vec2(W, H), Mode::Play);
    let v = g.sim.villages.iter().position(|v| v.realm == PLAYER).unwrap();
    g.sim.raise_captain(v, PLAYER).unwrap();
    // Just looking: time stands still, and goes on afterwards.
    g.sel = Sel::Retinue;
    click(&ctx, &mut g, "See the sea chart");
    assert!(g.look == Some(0));
    let t = g.sim.ticks;
    (0..20).for_each(|_| g.update(0.1));
    assert_eq!(g.sim.ticks, t);
    click(&ctx, &mut g, "Back to the land");
    (0..20).for_each(|_| g.update(0.1));
    assert!(g.look.is_none() && g.sim.ticks > t);
    // Won: one leads and the other stays, and never the same for both.
    (g.sel, g.sim.won, g.sim.chart.isles[0].won) = (Sel::None, true, true);
    g.update(0.01);
    let p = g.voyage.unwrap();
    assert!(p.to.is_some_and(|i| g.sim.chart.in_reach(i)) && p.lead.is_some() && p.steward.is_some() && p.lead != p.steward);
    click(&ctx, &mut g, "No steward here");
    assert!(g.voyage.unwrap().steward.is_none());
    click(&ctx, &mut g, "Steward here");
    let p = g.voyage.unwrap();
    assert!(p.steward.is_some() && p.lead.is_some() && p.lead != p.steward);
    // Islands that are too far off can be looked at, but nobody sails there.
    let names: Vec<String> = g.sim.chart.isles.iter().map(|i| i.name.clone()).collect();
    let (far, near) = ((1..names.len()).find(|&i| !g.sim.chart.in_reach(i)).unwrap(), *g.sim.chart.choices().last().unwrap());
    let choose = |g: &mut Game, i: usize| {
        pass(&ctx, g, vec![]);
        let at = pass(&ctx, g, vec![]).iter().find(|s| s.0 == names[i]).unwrap().1 - vec2(0.0, 30.0);
        press(&ctx, g, at, true);
        press(&ctx, g, at, false);
    };
    choose(&mut g, far);
    assert!(g.voyage.unwrap().to.is_none());
    pass(&ctx, &mut g, vec![]);
    assert!(pass(&ctx, &mut g, vec![]).iter().any(|s| s.0 == "Choose an island on the chart"));
    choose(&mut g, near);
    assert!(g.voyage.unwrap().to == Some(near));
    // As the button does, but without touching the player's saves.
    g.sail();
    assert!(g.sim.chart.here as usize == near && g.sim.chart.isles[0].steward.is_some() && g.voyage.is_none() && g.look.is_none());
    g.sim.chart.isles.iter_mut().for_each(|i| i.won = true);
    g.sim.won = true;
    g.update(0.01);
    pass(&ctx, &mut g, vec![]);
    assert!(pass(&ctx, &mut g, vec![]).iter().any(|s| s.0 == "All the islands are yours"));
    click(&ctx, &mut g, "Stay a while");
    assert!(g.voyage.is_none() && g.look.is_none());
}

#[test]
fn the_choice_after_a_victory() {
    let (ctx, mut g) = game();
    g.sim.rivals = Rivals::Contested;
    g.sim.won = true;
    g.update(0.01);
    let was = g.voyage.unwrap().seed;
    click(&ctx, &mut g, "Another course");
    assert!(g.voyage.unwrap().seed != was);
    // Time stands still while they think about it.
    let t = g.sim.ticks;
    (0..20).for_each(|_| g.update(0.1));
    assert_eq!(g.sim.ticks, t);
    click(&ctx, &mut g, "Stay a while, and make peace");
    assert!(g.voyage.is_none() && g.sim.saga.peace);
    (0..20).for_each(|_| g.update(0.1));
    assert!(g.voyage.is_none() && g.sim.ticks > t);
    // It can be had again from the menu, and the retinue has a page of its own.
    g.mode = Mode::Menu;
    click(&ctx, &mut g, "Sail for a new land");
    assert!(g.voyage.is_some() && g.mode == Mode::Play);
    g.voyage = None;
    click(&ctx, &mut g, "Retinue");
    assert!(g.sel == Sel::Retinue);
}

#[test]
fn clicking_anywhere_in_a_captains_box_chooses_them() {
    let (ctx, mut g) = game();
    let mut h = g.sim.hosts.iter().find(|h| h.realm == PLAYER).unwrap().clone();
    let one = h.id;
    let two = g.sim.hosts.iter().map(|h| h.id).max().unwrap() + 1;
    h.id = two;
    g.sim.hosts.push(h);
    let (at, sel) = (g.goal.at, g.sel);
    for _ in 0..4 {
        pass(&ctx, &mut g, vec![]);
    }
    let r = ctx.memory(|m| m.area_rect("captains")).unwrap();
    assert_eq!(g.active, Some(one));
    // Bare panel, the line of text and the corner, on either box.
    for (x, who) in [(r.right() - 20.0, two), (r.left() + 20.0, one), (r.right() - 200.0, two), (r.left() + 5.0, one)] {
        for y in [r.top() + 5.0, r.center().y] {
            g.active = None;
            // Slowly, so that these are not double-clicks.
            (0..40).for_each(|_| drop(pass(&ctx, &mut g, vec![])));
            press(&ctx, &mut g, pos2(x, y), true);
            press(&ctx, &mut g, pos2(x, y), false);
            assert_eq!(g.active, Some(who), "at {x} {y} in {r:?}");
        }
    }
    // It neither moves the view nor opens anything, and the buttons inside still work.
    assert!(g.goal.at == at && g.sel == sel);
    // One after the other in haste only chooses. Twice the same goes there.
    g.sim.host_mut(two).unwrap().pos = at + glam::vec2(150.0, 0.0);
    (0..40).for_each(|_| drop(pass(&ctx, &mut g, vec![])));
    for (x, went) in [(r.left() + 5.0, false), (r.right() - 20.0, false), (r.right() - 20.0, true)] {
        for down in [true, false] {
            press(&ctx, &mut g, pos2(x, r.top() + 5.0), down);
        }
        assert_eq!(g.goal.at != at, went);
    }
    assert!(g.goal.at == at + glam::vec2(150.0, 0.0) && g.sel == Sel::Host(two) && g.active == Some(two));
    click(&ctx, &mut g, "Firm");
    assert_eq!(g.sim.hosts.iter().filter(|h| h.realm == PLAYER && h.posture == Posture::Firm).count(), 1);
}

#[test]
fn the_chronicle_can_be_dragged_taller_and_shorter() {
    let (ctx, mut g) = game();
    for _ in 0..4 {
        pass(&ctx, &mut g, vec![]);
    }
    let area = || ctx.memory(|m| m.area_rect("news")).unwrap();
    for (by, more) in [(300.0, true), (-150.0, false), (3000.0, true)] {
        let was = area();
        let from = pos2(was.center().x, was.bottom() - 18.0);
        press(&ctx, &mut g, from, true);
        for k in 1..=5 {
            pass(&ctx, &mut g, vec![egui::Event::PointerMoved(from + vec2(0.0, by * k as f32 / 5.0))]);
        }
        press(&ctx, &mut g, from + vec2(0.0, by), false);
        pass(&ctx, &mut g, vec![]);
        pass(&ctx, &mut g, vec![]);
        assert!((area().height() > was.height() + 50.0) == more && (more || area().height() < was.height() - 50.0), "{was:?} by {by} gave {:?}", area());
        assert!(area().top() == was.top());
    }
    // However far it is dragged, the map stays clear, also on a small screen.
    assert!(area().bottom() < ctx.memory(|m| m.area_rect("mini")).unwrap().top());
    assert!(g.settings().contains(&format!("chronicle {:.0}", g.log)) && g.log > 300.0);
}

#[test]
fn clicking_on_a_villager_selects_somebody_there() {
    let (ctx, mut g) = game();
    for _ in 0..2000 {
        g.sim.tick();
    }
    g.meet_someone();
    let Sel::Person(id) = g.sel else { panic!() };
    g.cam = g.goal.clone();
    g.update(0.001);
    let px = g.project(g.on_ground(g.sim.p(id).pos) + glam::Vec3::Y * 0.6).unwrap();
    match g.pick(px) {
        Sel::Person(p) => assert!((g.sim.p(p).pos - g.sim.p(id).pos).length() < 2.0),
        Sel::Host(_) => {}
        o => panic!("picked {o:?}"),
    }
    let name = g.sim.p(id).full();
    assert!(pass(&ctx, &mut g, vec![]).iter().any(|t| t.0 == name) || pass(&ctx, &mut g, vec![]).iter().any(|t| t.0 == name));
    click(&ctx, &mut g, "Menu");
    assert!(g.mode == Mode::Menu);
    click(&ctx, &mut g, "Back to the land");
    assert!(g.mode == Mode::Play);
}

/// Captains, a rival and a spy, all on the same green: every name can be read and clicked.
#[test]
fn names_of_captains_and_spies_can_be_clicked() {
    let (ctx, mut g) = game();
    g.sim = Sim::new(7, Rivals::Contested);
    let home = g.sim.villages.iter().position(|v| v.realm == PLAYER).unwrap();
    let c = g.sim.villages[home].c;
    let (ours, theirs) = (g.sim.hosts.iter().find(|h| h.realm == PLAYER).unwrap().id, g.sim.hosts.iter().find(|h| h.realm != PLAYER).unwrap().id);
    let two = g.sim.raise_captain(home, PLAYER).unwrap();
    g.sim.villages[home].wares = 100.0;
    let near = g.sim.villages[home].near[0] as usize;
    let spy = g.sim.send_spy(near).expect("nobody could be sent");
    let rival = g.sim.host(theirs).unwrap().captain;
    for h in [ours, two, theirs] {
        g.sim.host_mut(h).unwrap().pos = c;
        let cap = g.sim.host(h).unwrap().captain;
        g.sim.pm(cap).pos = c;
    }
    g.sim.pm(spy).pos = c;
    g.active = Some(ours);
    g.paused = true;
    for dist in [40.0, 90.0, 200.0] {
        g.goal = Camera { at: c, y: 0.0, yaw: 0.5, dist, tilt: 0.0 };
        g.cam = g.goal.clone();
        g.update(0.001);
        pass(&ctx, &mut g, vec![]);
        let want = [Sel::Host(ours), Sel::Host(two), Sel::Person(rival), Sel::Person(spy)];
        for n in want.into_iter().chain(Some(Sel::Village(home)).filter(|_| dist > 60.0)) {
            let (a, b, _) = *g.names.iter().find(|x| x.2 == n).unwrap_or_else(|| panic!("no name for {n:?} from {dist} m"));
            assert!(g.pick((a + b) * 0.5) == n && g.pick(a + 1.0) == n && g.pick(b - 1.0) == n, "{n:?} is hidden from {dist} m");
        }
    }
    // With the right button on a rival's name the chosen captain rides to meet them.
    let (a, b, _) = *g.names.iter().find(|x| x.2 == Sel::Person(rival)).unwrap();
    g.right_click((a + b) * 0.5);
    assert_eq!(g.sim.host(ours).unwrap().order, Order::Attack(theirs));
}

/// Another lord's village shows only what can be seen from outside, until a spy has settled in.
#[test]
fn a_strange_village_keeps_its_secrets() {
    let (ctx, mut g) = game();
    let mut show = |sim: Sim, sel: &dyn Fn(&Sim) -> Sel| {
        g.enter(sim);
        (g.size, g.sel) = (glam::vec2(W, H), sel(&g.sim));
        for _ in 0..5 {
            pass(&ctx, &mut g, vec![]);
        }
        pass(&ctx, &mut g, vec![]).into_iter().map(|s| s.0).collect::<Vec<_>>().join("|")
    };
    let new = || Sim::new(7, Rivals::Contested);
    let of = |s: &Sim, r: u8| s.villages.iter().position(|v| v.realm == r).unwrap();
    let red = |s: &Sim| Sel::Village(of(s, 2));
    let inside = ["children", "away with a captain", "Timber", "Silver", "Trades most", "ouses"];
    // The same seed gives a slightly different land on another system.
    let s = new();
    let n = s.villages[of(&s, 2)].folk.len();
    let l = show(s, &red);
    assert!(l.contains(&format!("{n} people|A spy could tell you more.")) && l.contains("Whom they look to") && inside.iter().all(|w| !l.contains(w)), "{l}");
    // Its barn, and those who are away with the host, give nothing away either.
    let l = show(new(), &|s| Sel::House(*s.villages[of(s, 2)].buildings.iter().find(|&&b| s.buildings[b as usize].kind == BKind::Barn).unwrap()));
    assert!(l.contains("could tell you what is in there") && !l.contains("put by"), "{l}");
    let l = show(new(), &|s| Sel::Person(*s.hosts.iter().find(|h| h.realm == 2).unwrap().members.last().unwrap()));
    assert!(l.contains("Nobody of yours is near enough") && !l.contains("follower") && !l.contains("Away with"), "{l}");
    // A spy who has got there sees it all, and one on the way does not.
    let mut s = new();
    let (home, v) = (of(&s, 1), of(&s, 2));
    s.villages[home].wares = 60.0;
    let id = s.send_spy(v).unwrap();
    assert!(!s.knows(1, v));
    s.watch.spies.iter_mut().for_each(|x| x.there = true);
    s.pm(id).pos = s.villages[v].c;
    let l = show(s, &red);
    assert!(inside.iter().all(|w| l.contains(w)), "{l}");
    // One's own, the free ones, and everybody's where there is no fog, are open.
    for r in [0, 1] {
        let l = show(new(), &|s| Sel::Village(of(s, r)));
        assert!(l.contains("children") && l.contains("Timber"), "{l}");
    }
    assert!(show(Sim::new(7, Rivals::Neighbourly), &red).contains("away with a captain"));
}

#[test]
fn the_retinue_tells_who_is_resting() {
    let (ctx, mut g) = game();
    let home = g.sim.villages.iter().position(|v| v.realm == PLAYER).unwrap();
    let l: Vec<Pid> = g.sim.villages[home].folk.iter().copied().filter(|&p| g.sim.p(p).host.is_none() && g.sim.p(p).age(g.sim.day) > 20.0).take(3).collect();
    g.sim.saga.waiting = l.clone();
    let day = g.sim.day;
    g.sim.toil.beaten.insert(l[1], day);
    for (p, health) in [(l[0], 100.0), (l[1], 100.0), (l[2], 40.0)] {
        g.sim.pm(p).health = health;
    }
    g.sel = Sel::Retinue;
    // The panel takes a few frames to grow to its full height.
    for _ in 0..5 {
        pass(&ctx, &mut g, vec![]);
    }
    let seen: Vec<String> = pass(&ctx, &mut g, vec![]).into_iter().map(|s| s.0).collect();
    let at = |t: &str| seen.iter().position(|s| s == t).unwrap_or_else(|| panic!("no '{t}' in {seen:?}"));
    assert!(at("Waiting for your call") < at(&g.sim.p(l[0]).full()) && at(&g.sim.p(l[0]).full()) < at("Resting at home"));
    assert!(at("Getting over a lost battle, less than two days to go.") > at(&g.sim.p(l[1]).full()) && at("Healing from wounds.") > at(&g.sim.p(l[2]).full()));
}

/// On a very wide screen everything stays in the middle 3:2, on a laptop it uses the full width, and nothing covers anything else.
#[test]
fn panels_keep_to_the_middle_of_a_wide_screen() {
    let (ctx, mut g) = game();
    g.size = glam::vec2(5120.0, 1440.0);
    g.update(0.01);
    let first = g.sim.hosts.iter().find(|h| h.realm == PLAYER).unwrap().clone();
    g.sel = Sel::Person(first.captain);
    for captains in [1, 4] {
        // The second time with a Chronicle that was dragged as tall as it goes.
        g.log = if captains == 4 { 3000.0 } else { 0.0 };
        while g.sim.hosts.iter().filter(|h| h.realm == PLAYER).count() < captains {
            let mut h = first.clone();
            h.id = g.sim.hosts.iter().map(|h| h.id).max().unwrap() + 1;
            g.sim.hosts.push(h);
        }
        let wide = [1.0, 1.1, 1.3, 1.6, 2.0].map(|k| (vec2(5120.0, 1440.0) / k, 1.5));
        // MacBook Airs of 15 and 13 inches, below the notch, and one without.
        let small = [vec2(1710.0, 1073.0), vec2(1470.0, 924.0), vec2(1440.0, 900.0)].map(|s| (s, s.x / s.y));
        for (size, shape) in wide.into_iter().chain(small) {
            for right in [false, true] {
                g.ask = Some((0, glam::vec2(if right { size.x - 5.0 } else { 5.0 }, 400.0)));
                for _ in 0..4 {
                    let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)), ..Default::default() };
                    let _ = ctx.run(input, |c| draw(c, &mut g));
                }
                let at = |n: &'static str| ctx.memory(|m| m.area_rect(n)).unwrap_or_else(|| panic!("no {n}"));
                let (l, r) = (size.x * 0.5 - size.y * shape * 0.5, size.x * 0.5 + size.y * shape * 0.5);
                for n in ["top", "card", "news", "mini", "captains", "ask"] {
                    let q = at(n);
                    assert!(q.left() >= l - 1.0 && q.right() <= r + 1.0 && q.top() >= -1.0 && q.bottom() <= size.y + 1.0, "{n} at {q:?} leaves {l}..{r} on {size:?}");
                }
                assert!(at("card").left() < l + 14.0 && at("mini").right() > r - 14.0, "the sides are not used on {size:?}");
                for (a, b) in [("top", "card"), ("top", "news"), ("card", "news"), ("news", "mini"), ("captains", "mini")] {
                    assert!(!at(a).shrink(1.0).intersects(at(b)), "{a} {:?} covers {b} {:?} on {size:?} with {captains}", at(a), at(b));
                }
            }
        }
    }
}
