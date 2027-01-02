//! The panels of a village, its households, its houses and its trade.
use super::*;

/// What is only known of a village of one's own, a free one, or one with a spy in it.
fn household(ui: &mut egui::Ui, s: &Sim, v: usize, next: &mut Option<Sel>) {
    let vil = &s.villages[v];
    let n = vil.folk.len();
    let kids = vil.folk.iter().filter(|&&p| s.p(p).age(s.day) < 14.0).count();
    let away = vil.folk.iter().filter(|&&p| s.p(p).host.is_some()).count();
    ui.label(format!("{n} people, {kids} of them children"));
    if away > 0 {
        ui.label(format!("{away} away with a captain"));
    }
    if let Some((d, k)) = vil.feast.filter(|f| f.0 >= s.day as u32) {
        let when = if d == s.day as u32 { "today" } else { "tomorrow" };
        let what = match k {
            FeastKind::SpringFair => "The Spring Fair is".into(),
            FeastKind::Midsummer => "Midsummer is".into(),
            FeastKind::HarvestHome => "Harvest Home is".into(),
            FeastKind::Yule => "Yule is".into(),
            FeastKind::Wedding(a, b) => format!("The wedding of {} and {} is", s.p(a).name, s.p(b).name),
        };
        ui.label(RichText::new(format!("{what} {when}.")).color(GOLD));
    }
    let beds = s.beds(v);
    if s.elbow_room(v) < 1.0 {
        let why = s.no_house(v).map_or(String::new(), |w| format!(" {w}"));
        ui.label(RichText::new(format!("Crowded: the houses have room for {beds}.{why}")).color(GOLD)).on_hover_text("Fewer children are born, and people are less cheerful, until there are more houses. The village builds them by itself when it has the timber.");
    } else {
        ui.label(format!("Houses for {beds}, with room for more children")).on_hover_text("The village builds another house by itself before it gets crowded, if it has the timber.");
    }
    ui.add_space(4.0);
    let days = vil.food / (s.mouths(v) as f32 * 0.9 + 0.1);
    ui.label(format!("Food {:.0} (lasts {days:.0} {})   Timber {:.0}   Wares {:.0}", vil.food, if days.round() == 1.0 { "day" } else { "days" }, vil.wood, vil.wares));
    let t = s.town(v);
    let made: Vec<String> = Make::ALL.iter().filter(|&&m| m.weapon() && t.has(m) > 0).map(|&m| count(t.has(m) as usize, m)).collect();
    if t.iron >= 1.0 || t.mine.is_some() || !made.is_empty() {
        let mine = if t.mine.is_some() { " (from its own mine)" } else { "" };
        ui.label(format!("Iron {:.0}{mine}{}{}", t.iron, if made.is_empty() { "" } else { "   At the smithy: " }, made.join(", ")));
    }
    let m = &s.market.stalls[v];
    let foreign: Vec<&str> = Good::ALL.into_iter().filter(|&k| k.special() && k != m.craft && s.store(v, k) >= 1.0).map(|k| k.spec().name).collect();
    ui.label(format!("Known for its {}. Silver {:.0}.", m.craft.spec().name, m.silver));
    let shops = s.shops(v);
    let bring: Vec<&str> = shops.iter().filter(|&&k| k != Shop::Pots).map(|k| k.spec().gives).collect();
    let tips = shops.iter().map(|k| k.spec().tip).collect::<Vec<_>>().join("\n");
    if !bring.is_empty() {
        ui.label(format!("Its soldiers bring {}.", market::listing(&bring))).on_hover_text(&tips);
    }
    if shops.contains(&Shop::Pots) {
        ui.label("Throws fire pots from its walls.").on_hover_text(&tips);
    }
    if !foreign.is_empty() {
        ui.label(format!("From elsewhere: {}.", market::listing(&foreign)));
    }
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 7.0;
        ui.label(RichText::new("Trades most with").color(DIM));
        for (o, _) in s.partners(v).into_iter().take(3) {
            if link(ui, &s.villages[o].name) {
                *next = Some(Sel::Village(o));
            }
        }
        if m.partners.is_empty() {
            ui.label("nobody yet");
        }
        if link(ui, "(all trade)") {
            *next = Some(Sel::Trade);
        }
    });
}

pub(super) fn village(ui: &mut egui::Ui, g: &mut Game, v: usize, next: &mut Option<Sel>) {
    let s = &g.sim;
    let vil = &s.villages[v];
    ui.label(RichText::new(&vil.name).heading().color(GOLD));
    ui.label(RichText::new(s.realm_name(vil.realm)).color(realm_col(vil.realm).lerp_to_gamma(Color32::WHITE, 0.3)));
    let n = vil.folk.len();
    let known = s.knows(g.me, v);
    if known {
        household(ui, s, v, next);
    } else {
        ui.label(format!("{n} people"));
        ui.label(RichText::new("A spy could tell you more.").color(DIM));
    }
    let t = s.town(v);
    if s.alarm(v).is_some() && (known || s.in_sight(g.me, vil.c)) {
        ui.label(RichText::new("The bell has rung. They are getting ready for an attack.").color(Color32::from_rgb(232, 122, 92)));
    }
    if let Some(w) = &t.wall {
        ui.label(match (w.whole(), w.gate < 1.0) {
            (false, _) => format!("Walls {:.0} % built", w.share() * 100.0),
            (_, true) => format!("Walled, with its gates {:.0} % whole", w.gate * 100.0),
            _ => "Walled all round, with a watch at the gates".into(),
        });
    }
    let mut stop = false;
    let mut guard = None;
    if vil.realm == g.me {
        if let Some(m) = t.order {
            ui.horizontal(|ui| {
                let wants = match s.forge_wants(v) {
                    Some(w) => format!(", when there is {w}"),
                    None if !s.arming(v) => ". The rack is full".into(),
                    None => String::new(),
                };
                ui.label(format!("The smith makes {}{wants}.", m.spec().many)).on_hover_text(ARMING);
                stop = ui.small_button("Stop").on_hover_text("Back to ploughs, tools and household wares.").clicked();
            });
            if s.forge_wants(v) == Some("iron") {
                ui.label(RichText::new(iron_about(s, g.me, v)).color(DIM));
            }
        }
        let (text, tip) = if t.guard {
            ("Stop building the wall", "Everybody goes back to other work. What has been built stays, and can be finished later.")
        } else if t.wall.is_some() {
            ("Finish the wall", "They go on with the wall round their homes, which leaves fewer hands for other work.")
        } else {
            ("Build a wall", "They fell trees and raise a palisade with gates round their homes, which leaves fewer hands for other work. Once it stands they keep watch, and hosts of other lords must break the gates to get in, as long as the village is not sullen.")
        };
        if !t.walled() && ui.button(text).on_hover_text(tip).clicked() {
            guard = Some(!t.guard);
        }
    }
    ui.add_space(4.0);
    if vil.realm == g.me {
        let l = s.loyalty(v);
        ui.label(if l >= loyal::LOYAL {
            RichText::new("Loyal to you.").color(DIM)
        } else if l >= loyal::SULLEN {
            RichText::new("Still getting used to you. No followers yet.").color(GOLD)
        } else {
            RichText::new("Sullen. They may rise unless a captain stays.").color(Color32::from_rgb(232, 122, 92))
        });
    }
    ui.label(RichText::new("Whom they look to").color(DIM));
    for r in 0..REALMS {
        if vil.hearts[r] > 1.0 && (r > 0 || vil.realm == 0) {
            bar(ui, if r as u8 == g.me { "You" } else { ["Themselves", "Hamlet", "Macbeth", "Portia", "Iago"][r] }, vil.hearts[r], realm_col(r as u8));
        }
    }
    ui.add_space(4.0);
    let folk = if known { vil.folk.clone() } else { vec![] };
    if known {
        ui.separator();
    }
    egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
        ui.set_width(380.0);
        for p in folk {
            let q = s.p(p);
            ui.horizontal(|ui| {
                if link(ui, q.full()) {
                    *next = Some(Sel::Person(p));
                }
                let role = if q.host.is_some() { "away" } else { q.job.title() };
                ui.label(RichText::new(format!("{}, {role}", q.age(s.day) as u32)).small().color(DIM));
            });
        }
    });
    let ours = vil.realm == g.me;
    let mut send = false;
    if !ours && s.foggy() {
        let from = s.spymaster(v);
        let r = ui.add_enabled(from.is_ok(), egui::Button::new(format!("Send a spy ({:.0} wares)", crate::sim::watch::FEE)));
        send = match from {
            Ok(f) => r.on_hover_text(format!("Somebody from {} walks there dressed as a trader, and tells you of every host in the place, what the village has and who is away. Now and then one is found out.", s.villages[f].name)).clicked(),
            Err(e) => {
                r.on_disabled_hover_text(e);
                false
            }
        };
        for x in s.watch.spies.iter().filter(|x| x.post == Post::Village(v as u16) && x.there) {
            ui.horizontal(|ui| {
                if link(ui, s.p(x.id).full()) {
                    *next = Some(Sel::Person(x.id));
                }
                ui.label(RichText::new("is here for you").small().color(DIM));
            });
        }
    }
    if send {
        if let Answer::Person(id) = g.command(Command::SendSpy(v as u16)) {
            *next = Some(Sel::Person(id));
        }
    }
    if stop {
        g.command(Command::RestSmith(v as u16));
    }
    if let Some(on) = guard {
        g.command(Command::Wall(v as u16, on));
    }
    let s = &g.sim;
    if ours {
        let (have, lim) = (s.captains(g.me), s.captain_limit(g.me));
        let ready = have < lim && s.loyal(v);
        let mut call = None;
        for &c in &s.saga.waiting {
            let hurt = if s.fit_to_lead(c) { "" } else { ", resting" };
            if ui.add_enabled(ready && s.fit_to_lead(c), egui::Button::new(format!("Call on {}, {}{hurt}", s.p(c).name, s.repute(c)))).on_disabled_hover_text("Every second village that is loyal to you gives room for another captain.").clicked() {
                call = Some(c);
            }
        }
        let r = ui.add_enabled(ready, egui::Button::new("Name a new captain")).on_disabled_hover_text("Every second village that is loyal to you lets you name another captain.");
        if call.is_some() || r.clicked() {
            if let Answer::Host(h) = g.command(Command::Captain(v as u16, call)) {
                g.active = Some(h);
                g.sel = Sel::Host(h);
            }
        }
    }
}

/// What it costs a village to make weapons.
pub(super) const ARMING: &str = "While weapons are made one in four of those who work the fields, the woods and the boats has to help, no household wares are made, and tools that wear out are not replaced.";

/// Where the iron that a smith waits for could come from.
fn iron_about(s: &Sim, me: u8, v: usize) -> String {
    let l: Vec<String> = s.iron_about(me, v).iter().take(3).map(|&(o, n)| format!("{} ({n:.0})", s.villages[o].name)).collect();
    if l.is_empty() {
        "No village you know of has iron to spare.".into()
    } else {
        format!("Traders can fetch it from {}.", market::listing(&l.iter().map(|l| l.as_str()).collect::<Vec<_>>()))
    }
}

pub(super) fn house(ui: &mut egui::Ui, g: &mut Game, b: u32, next: &mut Option<Sel>) {
    let s = &g.sim;
    let h = &s.buildings[b as usize];
    ui.label(RichText::new(h.kind.title()).heading().color(GOLD));
    if link(ui, &s.villages[h.village as usize].name) {
        *next = Some(Sel::Village(h.village as usize));
    }
    if h.built < 1.0 {
        bar(ui, "Built", h.built * 100.0, GOLD);
    }
    let vil = &s.villages[h.village as usize];
    let known = s.knows(g.me, h.village as usize);
    match h.kind {
        BKind::Barn | BKind::Smithy | BKind::Mine if !known => { ui.label(RichText::new("A spy in the village could tell you what is in there.").color(DIM)); }
        BKind::Barn => { ui.label(format!("{:.0} food put by.", vil.food)); }
        BKind::Smithy => {
            let t = s.town(h.village as usize);
            ui.label(format!("{:.0} timber, {:.0} iron and {:.0} wares.", vil.wood, t.iron, vil.wares));
            let v = h.village as usize;
            if let (Some(m), Some(w)) = (t.order, s.forge_wants(v)) {
                let (need, have) = if w == "iron" { (m.spec().iron, t.iron) } else { (m.spec().wood, vil.wood) };
                ui.label(RichText::new(format!("Waiting for {w} to make {}: each takes {need:.0}, and there is {have:.1}.", m.spec().many)).color(GOLD));
                if w == "iron" {
                    ui.label(iron_about(s, g.me, v));
                }
            }
            match s.making(v) {
                Some(m) if m.weapon() => ui.label(format!("Making {}.", m.spec().many)).on_hover_text(ARMING),
                Some(m) => ui.label(format!("Making {}, as the village needs them.{}", m.spec().many, if t.order.is_none() { " A captain can ask for weapons." } else { "" })),
                None => ui.label("Making household wares, since there are tools enough. A captain can ask for weapons."),
            };
            for m in Make::ALL.into_iter() {
                if m.weapon() && t.has(m) > 0 {
                    ui.label(format!("{} ready.", count(t.has(m) as usize, m)));
                } else if !m.weapon() {
                    ui.label(format!("{} of the {} it needs.", count(t.has(m) as usize, m), s.needed(v, m))).on_hover_text(if m == Make::Ploughs { "Fields give more with a plough for each. They wear out, and the smith makes new ones." } else { "With good tools people fell, fish, dig and build faster. They wear out, and the smith makes new ones." });
                }
            }
        }
        BKind::Mine => {
            ui.label(format!("{:.0} iron at the smithy.", s.town(h.village as usize).iron));
            ui.label("Traders carry iron on to villages that have none.");
        }
        BKind::Hall => { ui.label("Where the village meets and the stories are kept."); }
        BKind::Monument => {
            if let Some(&p) = h.folk.first() {
                let q = s.p(p);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    ui.label("In memory of");
                    if link(ui, q.full()) {
                        *next = Some(Sel::Person(p));
                    }
                });
                ui.label(format!("Renowned {}. Fell in battle in {}, aged {}.", s.renown(p).unwrap_or("captain".into()), s.date(q.dead.unwrap_or(s.day)).to_lowercase(), q.age(s.day) as u32));
            }
        }
        BKind::Mill => { ui.label("Turns when there is wind and grain."); }
        BKind::Jetty => { ui.label("The boats go out from here every morning."); }
        k if k.is_home() && h.folk.is_empty() => { ui.label("Nobody lives here yet."); }
        _ => {}
    }
    for &p in h.folk.iter().filter(|_| h.kind != BKind::Monument) {
        let q = s.p(p);
        ui.horizontal(|ui| {
            if link(ui, q.full()) {
                *next = Some(Sel::Person(p));
            }
            ui.label(RichText::new(format!("{}, {}{}", q.age(s.day) as u32, q.job.title(), if q.inside && known { ", at home" } else { "" })).small().color(DIM));
        });
    }
}

/// How every kind of animal is getting on, with a line for the last few years.
/// What is made where, where it is dear, and who deals with whom.
pub(super) fn trade(ui: &mut egui::Ui, g: &mut Game, next: &mut Option<Sel>) {
    let s = &g.sim;
    let n = s.villages.len();
    ui.label(RichText::new("Trade").heading().color(GOLD));
    let road = s.market.carts.len();
    ui.label(RichText::new(format!("{road} trader{} on the road. Villages with the same lord rather deal with each other.", if road == 1 { "" } else { "s" })).small().color(DIM));
    ui.add_space(4.0);
    egui::ScrollArea::vertical().max_height(560.0).show(ui, |ui| {
        ui.set_width(380.0);
        egui::Grid::new("goods").num_columns(3).spacing([12.0, 5.0]).show(ui, |ui| {
            for t in ["", "Cheapest", "Dearest"] {
                ui.label(RichText::new(t).small().color(DIM));
            }
            ui.end_row();
            for k in Good::ALL {
                let by = |a: &usize, b: &usize| s.worth(*a, k).total_cmp(&s.worth(*b, k));
                let (lo, hi) = ((0..n).min_by(by).unwrap(), (0..n).max_by(by).unwrap());
                let mut name = k.spec().name.to_string();
                name[..1].make_ascii_uppercase();
                ui.label(name);
                for v in [lo, hi] {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        if link(ui, &s.villages[v].name) {
                            *next = Some(Sel::Village(v));
                        }
                        ui.label(RichText::new(format!("{:.1}", s.worth(v, k))).small().color(DIM));
                    });
                }
                ui.end_row();
            }
        });
        let mut roads: Vec<(f32, usize, usize)> = (0..n).flat_map(|v| s.partners(v).into_iter().filter(move |p| p.0 > v).map(move |(o, k)| (k, v, o))).collect();
        roads.sort_by(|a, b| b.0.total_cmp(&a.0));
        if !roads.is_empty() {
            ui.add_space(8.0);
            ui.label(RichText::new("Busiest lately").color(DIM));
        }
        for (_, a, b) in roads.into_iter().take(6) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                if link(ui, &s.villages[a].name) {
                    *next = Some(Sel::Village(a));
                }
                ui.label("and");
                if link(ui, &s.villages[b].name) {
                    *next = Some(Sel::Village(b));
                }
            });
        }
    });
}
