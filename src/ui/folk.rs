//! The panels of a person, of spies, and of the retinue.
use super::*;

pub(super) fn retinue(ui: &mut egui::Ui, g: &mut Game, next: &mut Option<Sel>) {
    let s = &g.sim;
    ui.label(RichText::new("Your retinue").heading().color(GOLD));
    let n = s.saga.isles.len();
    match s.chart.isle() {
        Some(i) => {
            ui.label(RichText::new(format!("On {}. {} of {} islands are yours.", i.name, s.chart.held(), s.chart.isles.len())).small().color(DIM));
            if link(ui, "See the sea chart") {
                g.look = Some(s.chart.here as usize);
            }
        }
        None => {
            ui.label(RichText::new(match n { 0 => "On your first island.".into(), n => format!("On your {} island.", nth(n + 1)) }).small().color(DIM));
        }
    }
    egui::ScrollArea::vertical().max_height(520.0).show(ui, |ui| {
        ui.set_width(380.0);
        let head = |ui: &mut egui::Ui, t: &str| {
            ui.add_space(6.0);
            ui.label(RichText::new(t).color(DIM));
        };
        let mut one = |ui: &mut egui::Ui, c: Pid| {
            if link(ui, s.p(c).full()) {
                *next = Some(Sel::Person(c));
            }
            ui.label(RichText::new(format!("{}, {}", s.p(c).age(s.day) as u32, s.repute(c))).small());
            let old = s.followers(c);
            if !old.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 7.0;
                    ui.label(RichText::new("Veterans").small().color(DIM)).on_hover_text(format!("Renowned soldiers. They come when this captain is called, and up to {} sail along to a new island.", crate::sim::FOLLOW));
                    for m in old {
                        if link(ui, s.p(m).full()) {
                            *next = Some(Sel::Person(m));
                        }
                    }
                });
            }
        };
        head(ui, "In command");
        for h in s.banners(g.me) {
            one(ui, h.captain);
        }
        let (ready, unfit): (Vec<Pid>, Vec<Pid>) = s.saga.waiting.iter().partition(|&&c| s.fit_to_lead(c));
        if !ready.is_empty() {
            head(ui, "Waiting for your call");
            for c in ready {
                one(ui, c);
            }
            ui.label(RichText::new("Call them from a village that is loyal to you.").small().color(DIM));
        }
        if !unfit.is_empty() {
            head(ui, "Resting at home");
            for c in unfit {
                one(ui, c);
                if let Some(a) = s.ailment(c) {
                    let mut a = a + ".";
                    a[..1].make_ascii_uppercase();
                    ui.label(RichText::new(a).small().color(GOLD));
                }
            }
        }
        if !s.watch.spies.is_empty() {
            head(ui, "Spies");
            for x in &s.watch.spies {
                if link(ui, s.p(x.id).full()) {
                    *next = Some(Sel::Person(x.id));
                }
                ui.label(RichText::new(s.doing(g.me, x.id)).small());
            }
        }
        if !s.saga.roll.is_empty() {
            head(ui, "Roll of honour");
            for l in s.saga.roll.iter().rev() {
                ui.label(RichText::new(&l.name).color(INK));
                let how = match l.end { End::Fell => "Fell in battle at", End::Died => "Died at", End::Settled => "Settled at", End::Steward => "Stayed as steward at" };
                let place = if l.isle as usize == n { String::new() } else { format!(" on the {} island", nth(l.isle as usize + 1)) };
                let mut what = l.what.clone();
                what[..1].make_ascii_uppercase();
                ui.label(RichText::new(format!("{what}. {how} {}{place}, aged {}.", l.place, l.age)).small().color(DIM));
            }
        }
        if n > 0 {
            head(ui, "Lands you have left");
            for i in &s.saga.isles {
                ui.label(RichText::new(format!("The land of {}, after {:.1} years", i.home, i.years)).small());
            }
        }
    });
}
fn nth(n: usize) -> String {
    ["first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth", "tenth"].get(n - 1).map_or(format!("{n}th"), |s| s.to_string())
}

/// What one of our spies has to tell, and where they could go from here.
fn spy_orders(ui: &mut egui::Ui, s: &Sim, id: Pid, next: &mut Option<Sel>) -> Option<Post> {
    let spy = s.spy(id)?;
    let mut post = None;
    ui.add_space(4.0);
    ui.label(RichText::new("Your spy").color(GOLD));
    bar(ui, "Cunning", spy.craft * 100.0, Color32::from_rgb(120, 130, 170));
    let l = s.within_reach(id);
    if spy.there && l.is_empty() {
        ui.label("No hosts about.");
    }
    for h in l.into_iter().filter_map(|h| s.host(h)).filter(|_| spy.there) {
        let n = &s.p(h.captain).name;
        ui.horizontal(|ui| {
            if link(ui, format!("{n}'s host")) {
                *next = Some(Sel::Person(h.captain));
            }
            ui.label(RichText::new(s.realm_name(h.realm)).small().color(realm_col(h.realm).lerp_to_gamma(Color32::WHITE, 0.3)));
        });
        ui.label(format!("{}, {:.0} food", arms(s, h), h.food));
        if spy.post == Post::Host(h.id) {
            ui.label(h.describe(s));
        } else if ui.button(format!("Join {n}'s host")).on_hover_text("You will see it wherever it goes, and hear where it is going. The risk of being found out is greater.").clicked() {
            post = Some(Post::Host(h.id));
        }
    }
    if spy.post != Post::Home && ui.button("Call home").clicked() {
        post = Some(Post::Home);
    }
    ui.separator();
    post
}

pub(super) fn person(ui: &mut egui::Ui, g: &mut Game, id: Pid, next: &mut Option<Sel>) {
    let s = &g.sim;
    let p = s.p(id);
    let v = p.village as usize;
    ui.label(RichText::new(p.full()).heading().color(GOLD));
    let hidden = s.stranger(g.me, id);
    let role = if p.captain { "captain" } else if p.host.is_some() && !hidden { "follower" } else { p.job.title() };
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        ui.label(format!("{}, {role} of", p.age(s.day) as u32));
        if link(ui, &s.villages[v].name) {
            *next = Some(Sel::Village(v));
        }
    });
    let mut t = p.traits[0].word().to_string();
    t[..1].make_ascii_uppercase();
    ui.label(RichText::new(format!("{t} and {}", p.traits[1].word())).color(DIM));
    ui.add_space(4.0);
    ui.label(if hidden { "Nobody of yours is near enough to know what they are doing.".into() } else { s.doing(g.me, id) });
    if p.host.is_some() && p.dead.is_none() && (!p.captain || s.gear(id).is_some()) && !s.out_of_sight(g.me, id) {
        ui.label(format!("Carries {}.", s.wields(id)));
    }
    if let Some(w) = s.wears(id).filter(|_| p.dead.is_none() && p.host.is_some() && !s.out_of_sight(g.me, id)) {
        ui.label(format!("Has {w}."));
    }
    if let Some(d) = s.resting(id).filter(|_| p.dead.is_none()) {
        ui.label(RichText::new(format!("Beaten in battle. Fit to lead again in {}.", if d > 1.0 { "two days" } else { "a day" })).color(DIM));
    }
    let post = spy_orders(ui, s, id, next);
    if p.dead.is_none() && !hidden {
        ui.label(RichText::new(format!("“{}”", s.thought(id))).italics().color(Color32::from_rgb(214, 204, 178)));
        ui.add_space(4.0);
        bar(ui, "Mood", p.mood, Color32::from_rgb(206, 164, 78));
        bar(ui, "Health", p.health, Color32::from_rgb(164, 88, 70));
        bar(ui, "Skill", p.skill * 100.0, Color32::from_rgb(106, 142, 104));
        for k in Knack::SOLDIER.into_iter().filter(|&k| s.knack(id, k) >= 0.01) {
            let v = s.knack(id, k);
            let r = ui.horizontal(|ui| {
                bar(ui, k.spec().name, v * 100.0, GOLD.gamma_multiply(0.8));
                ui.label(RichText::new(crate::sim::captain::rank_name(v)).small().color(DIM));
            });
            r.response.on_hover_text(k.spec().tip);
        }
    }
    ui.add_space(4.0);
    let mut pet = None;
    let mut kin = |ui: &mut egui::Ui, title: &str, l: Vec<Pid>| {
        if l.is_empty() {
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 7.0;
            ui.label(RichText::new(title).color(DIM));
            for q in l {
                let o = s.p(q);
                let n = if o.dead.is_some() { format!("{} †", o.name) } else { o.name.clone() };
                if link(ui, n) {
                    *next = Some(Sel::Person(q));
                }
            }
        });
    };
    for a in s.wild.animals.iter().filter(|a| a.owner == Some(id)) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Looked up to by").color(DIM));
            let t = s.animal_title(a);
            if link(ui, t.replacen("A ", "a ", 1)) {
                pet = Some(a.id);
            }
        });
    }
    kin(ui, "Married to", p.spouse.into_iter().collect());
    let mut ps: Vec<Pid> = p.parents.into_iter().flatten().collect();
    ps.dedup();
    kin(ui, "Child of", ps);
    kin(ui, "Children", p.children.clone());
    let mut b: Vec<_> = p.bonds.iter().filter(|b| b.1 > 18.0 && Some(b.0) != p.spouse && s.p(b.0).dead.is_none()).collect();
    b.sort_by(|a, b| b.1.total_cmp(&a.1));
    kin(ui, "Friends", b.iter().take(5).map(|b| b.0).collect());
    if let Some(a) = pet {
        *next = Some(Sel::Animal(a));
    }
    if !p.log.is_empty() && !hidden {
        ui.add_space(4.0);
        ui.separator();
        egui::ScrollArea::vertical().max_height(230.0).show(ui, |ui| {
            for (d, l) in p.log.iter().rev() {
                ui.label(RichText::new(s.date(*d)).small().color(DIM));
                ui.label(l);
            }
        });
    }
    let alive = p.dead.is_none();
    let foe = p.host.and_then(|h| s.host(h)).filter(|h| h.realm != g.me).map(|h| (h.id, s.p(h.captain).name.clone(), if s.sees_host(g.me, h) { arms(s, h) } else { "nobody knows how many".into() }));
    if alive {
        ui.checkbox(&mut g.follow, "Follow with the camera");
    }
    if let (Some((f, n, k)), Some(a)) = (foe, g.active) {
        if let Some((mine, ours)) = g.sim.host(a).map(|h| (g.sim.p(h.captain).name.clone(), arms(&g.sim, h))) {
            let t = RichText::new(format!("Send {mine} to attack {n}'s host")).color(Color32::from_rgb(232, 122, 92));
            if ui.button(t).on_hover_text(format!("Yours: {ours}. Theirs: {k}. Some may be hurt or killed.")).clicked() {
                g.give(a, Order::Attack(f));
            }
        }
    }
    if let Some(p) = post {
        g.command(Command::PostSpy(id, p));
    }
}
