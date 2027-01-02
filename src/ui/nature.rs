//! The panels of animals and fish.
use super::*;

pub(super) fn animal(ui: &mut egui::Ui, g: &mut Game, id: u32, next: &mut Option<Sel>) {
    let s = &g.sim;
    let Some(a) = s.wild.get(id).copied() else { return };
    ui.label(RichText::new(s.animal_title(&a)).heading().color(GOLD));
    let age = a.age(s.day);
    let years = age as u32;
    ui.label(RichText::new(if age < 0.6 { "Born this year".into() } else if years == 0 { "Not yet a year old".into() } else { format!("{years} year{} old", if years == 1 { "" } else { "s" }) }).color(DIM));
    ui.add_space(4.0);
    ui.label(s.animal_doing(&a));
    if let Some(o) = a.owner {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Belongs with").color(DIM));
            if link(ui, s.p(o).full()) {
                *next = Some(Sel::Person(o));
            }
        });
    } else if !a.sp.tame() {
        bar(ui, "Fed", a.food, Color32::from_rgb(164, 138, 74));
        let kin: Vec<&Animal> = s.wild.animals.iter().filter(|b| b.herd == a.herd).collect();
        if kin.len() > 1 {
            let young = kin.iter().filter(|b| b.age(s.day) < 0.6).count();
            let word = match a.sp { Sp::Wolf => "pack", Sp::Deer => "herd", Sp::Boar => "sounder", Sp::Seal => "colony", Sp::Dolphin => "pod", Sp::Crow | Sp::Gull | Sp::Duck => "flock", _ => "family" };
            let sp = a.sp.spec();
            ui.label(format!("One of a {word} of {}{}.", kin.len(), if young > 0 { format!(", {young} of them {}", if young == 1 { sp.young.to_string() } else { sp.young.to_string() + "s" }) } else { String::new() }));
        }
        let n = s.wild.count(a.sp);
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("{n} on the whole island.")).color(DIM));
            if link(ui, "All wildlife") {
                *next = Some(Sel::Wildlife);
            }
        });
    }
    ui.checkbox(&mut g.follow, "Follow with the camera");
}

pub(super) fn shoal(ui: &mut egui::Ui, g: &mut Game, k: usize) {
    let s = &g.sim.wild.shoals[k];
    let n = match s.river { Some(_) => ["trout", "salmon"][k % 2], None => ["herring", "mackerel", "cod"][k % 3] };
    ui.label(RichText::new(format!("A shoal of {n}")).heading().color(GOLD));
    let f = s.n / s.room;
    ui.label(if f < 0.3 { "Nearly fished out. It needs to be left alone for a while." } else if f < 0.65 { "Thinned out, but it will grow again." } else { "Thick with fish." });
    bar(ui, "Fish", f * 100.0, Color32::from_rgb(96, 148, 164));
    ui.checkbox(&mut g.follow, "Follow with the camera");
}

pub(super) fn wildlife(ui: &mut egui::Ui, g: &mut Game, next: &mut Option<Sel>) {
    let w = &g.sim.wild;
    ui.label(RichText::new("Wildlife").heading().color(GOLD));
    ui.label(RichText::new("Choose a kind to go and see one.").small().color(DIM));
    ui.add_space(4.0);
    let row = |ui: &mut egui::Ui, name: &str, n: usize, k: usize| -> bool {
        let mut hit = false;
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(100.0, 20.0), Sense::hover());
            let mut u = ui.new_child(egui::UiBuilder::new().max_rect(r));
            hit = link(&mut u, name);
            let (r, _) = ui.allocate_exact_size(vec2(60.0, 20.0), Sense::hover());
            ui.painter().text(r.right_center(), Align2::RIGHT_CENTER, n.to_string(), FontId::proportional(16.0), INK);
            let (r, _) = ui.allocate_exact_size(vec2(190.0, 20.0), Sense::hover());
            let l: Vec<f32> = w.past.iter().filter_map(|p| p.get(k)).map(|&v| v as f32).chain([n as f32]).collect();
            let top = l.iter().fold(1.0f32, |a, &b| a.max(b));
            if l.len() > 1 {
                let q = l.iter().enumerate().map(|(i, v)| pos2(r.left() + 14.0 + i as f32 / (l.len() - 1) as f32 * (r.width() - 14.0), r.bottom() - 3.0 - v / top * (r.height() - 6.0))).collect();
                ui.painter().add(egui::Shape::line(q, Stroke::new(1.5_f32, Color32::from_rgb(150, 204, 178))));
            }
        });
        hit
    };
    let at = g.goal.at;
    for sp in Sp::ALL.into_iter().filter(|s| !s.tame()) {
        let mut name = sp.spec().many.to_string();
        name[..1].make_ascii_uppercase();
        if row(ui, &name, w.count(sp), sp as usize) {
            let a = w.animals.iter().filter(|a| a.sp == sp && a.act != Act::Den).min_by(|a, b| (a.pos - at).length().total_cmp(&(b.pos - at).length()));
            match a {
                Some(a) => *next = Some(Sel::Animal(a.id)),
                None => g.toast = Some((format!("The {} are asleep for the winter.", sp.spec().many), 4.0)),
            }
        }
    }
    if row(ui, "Fish", w.fish() as usize, 16) {
        *next = w.shoal_near(at, 2000.0).map(Sel::Shoal);
    }
}
