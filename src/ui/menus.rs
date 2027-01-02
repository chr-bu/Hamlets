//! The start screen, the menu, the choice of land, and the keys.
use super::*;

const KEYS: &[(&str, &str)] = if MAC { MAC_KEYS } else { PC_KEYS };
const MAC_KEYS: &[(&str, &str)] = &[
    ("Click", "Get to know a person, animal, house or village"),
    ("Two-finger click", "Send the chosen captain there, or against a rival host"),
    ("Two fingers, WASD", "Move over the land"),
    ("Twist, Q, E", "Turn the view"),
    ("Shift + two fingers", "Turn and tilt the view"),
    ("Pinch", "Closer and further away"),
    ("N, V, T, R", "Meet someone, see the wildlife, the trade, your retinue"),
    ("F", "Follow whoever is chosen"),
    ("Tab", "Next captain, or click their box below"),
    ("H", "Back to your first village"),
    ("Space, 1, 2, 3", "Pause and speed"),
    ("B, C", "Borders, chronicle"),
    ("Cmd + S, F, P", "Save, full screen, take a picture"),
];
const PC_KEYS: &[(&str, &str)] = &[
    ("Left click", "Get to know a person, animal, house or village"),
    ("Right click", "Send the chosen captain there, or against a rival host"),
    ("Left drag, WASD", "Move over the land"),
    ("Right drag, Q, E", "Turn and tilt the view"),
    ("Wheel", "Closer and further away"),
    ("N, V, T, R", "Meet someone, see the wildlife, the trade, your retinue"),
    ("F", "Follow whoever is chosen"),
    ("Tab", "Next captain, or click their box below"),
    ("H", "Back to your first village"),
    ("Space, 1, 2, 3", "Pause and speed"),
    ("B, C", "Borders, chronicle"),
    ("+, −", "Larger or smaller text"),
    ("F5, F11, F12", "Save, full screen, take a picture"),
];

pub(super) fn help(ctx: &egui::Context, g: &mut Game) {
    egui::Area::new("help".into()).anchor(Align2::CENTER_CENTER, vec2(0.0, -20.0)).order(egui::Order::Foreground).show(ctx, |ui| {
        frame().inner_margin(Margin::same(26)).show(ui, |ui| {
            ui.set_width(620.0);
            ui.label(RichText::new("Welcome").size(34.0).color(GOLD));
            ui.label("One village looks to you, and a captain is waiting by the fire. Everyone you see has a name, a family and work to do.");
            ui.label("Choose your captain below, then right-click another village to send them there. Win two villages in three and you can sail on to another land with your captains, or stay in peace.");
            if g.sim.chart.on() {
                ui.label(format!("This is the first of {} islands. Win them all to win the campaign. The Retinue page has the sea chart.", g.sim.chart.isles.len()));
            }
            ui.label(if g.sim.deadly() { "This is war: if another lord wins two villages in three before you do, or takes your last hamlet, all is lost." } else { "There is no hurry, and you cannot lose." });
            ui.add_space(8.0);
            egui::Grid::new("keys").num_columns(2).spacing([24.0, 5.0]).show(ui, |ui| {
                for (k, t) in KEYS {
                    ui.label(RichText::new(*k).color(GOLD));
                    ui.label(*t);
                    ui.end_row();
                }
            });
            ui.add_space(10.0);
            if ui.button("Begin").clicked() {
                g.help = false;
                g.paused = false;
            }
        });
    });
}

pub(super) const RIVALS: [(Rivals, &str, &str); 4] = [
    (Rivals::None, "Alone", "No other lords. Every village is free to choose you."),
    (Rivals::Neighbourly, "Neighbours", "Three other lords, who only court free villages."),
    (Rivals::Contested, "Rivals", "Three other lords with plans of their own. They join forces, march on your villages and come to the aid of theirs. You only see their hosts near your own people. Win eight islands to win the campaign."),
    (Rivals::War, "War", "The other lords want the whole land, and do not stop until one of you has won it. An island can be lost. Win all eight to win the campaign."),
];
fn rivals(ui: &mut egui::Ui, g: &mut Game) {
    for (r, n, t) in RIVALS {
        ui.radio_value(&mut g.new_rivals, r, n).on_hover_text(t);
    }
}

/// The lords to choose from, and what they are like when somebody else leads them.
const LORDS: [(u8, &str, &str); 4] = [
    (1, "Hamlet", "Does a little of everything."),
    (2, "Macbeth", "Conquers. Likes the villages of others better than free ones."),
    (3, "Portia", "Settles free villages, and holds on to them."),
    (4, "Iago", "Waits for a village that nobody looks after."),
];
fn lords(ui: &mut egui::Ui, g: &mut Game) {
    for (r, n, t) in LORDS {
        let on = g.new_lord == r;
        let c = realm_col(r).lerp_to_gamma(Color32::WHITE, if on { 0.5 } else { 0.38 });
        let b = egui::Button::new(RichText::new(n).color(c)).stroke(if on { Stroke::new(2.0_f32, GOLD) } else { Stroke::new(1.0_f32, EDGE) });
        if ui.add(b).on_hover_text(format!("Play {n}. When the computer leads this realm: {t}")).clicked() {
            g.new_lord = r;
        }
    }
}

pub(super) fn title(ctx: &egui::Context, g: &mut Game) {
    egui::Area::new("title".into()).anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0)).show(ctx, |ui| {
        frame().inner_margin(Margin::symmetric(56, 34)).show(ui, |ui| {
            ui.set_width(420.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("Hamlets").size(76.0).color(GOLD));
                ui.label(RichText::new(concat!("Version ", env!("CARGO_PKG_VERSION"))).small().color(DIM));
                ui.add_space(12.0);
                if save_path().exists() && ui.add_sized([300.0, 42.0], egui::Button::new(RichText::new("Continue").size(23.0))).clicked() {
                    match Game::load() {
                        Ok(s) => g.enter(s),
                        Err(e) => g.say(format!("Could not open the saved land: {e}")),
                    }
                }
                if ui.add_sized([300.0, 42.0], egui::Button::new(RichText::new("New land").size(23.0))).clicked() {
                    Game::keep_old_save();
                    let s = Sim::led_by(g.new_lord, g.new_seed, g.new_rivals);
                    g.enter(s);
                    g.help = true;
                    g.paused = true;
                }
                ui.horizontal(|ui| {
                    ui.add_space(40.0);
                    rivals(ui, g);
                });
                ui.horizontal(|ui| lords(ui, g));
                ui.horizontal(|ui| {
                    ui.add_space(110.0);
                    ui.label(RichText::new("Land number").color(DIM));
                    ui.add(egui::DragValue::new(&mut g.new_seed));
                });
                ui.label(RichText::new(crate::isle::Shape::of(g.new_seed).title()).small().color(DIM));
                ui.add_space(6.0);
                if ui.add_sized([300.0, 34.0], egui::Button::new("Quit")).clicked() {
                    g.quit = true;
                }
                if let Some((t, _)) = &g.toast {
                    ui.label(t);
                }
            });
        });
    });
}

pub(super) fn menu(ctx: &egui::Context, g: &mut Game) {
    egui::Area::new("menu".into()).anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0)).order(egui::Order::Foreground).show(ctx, |ui| {
        frame().inner_margin(Margin::symmetric(40, 28)).show(ui, |ui| {
            ui.set_width(300.0);
            ui.vertical_centered_justified(|ui| {
                ui.label(RichText::new("Resting").size(34.0).color(GOLD));
                if ui.button("Back to the land").clicked() {
                    g.mode = Mode::Play;
                }
                if g.sim.lost(g.me) && ui.button("Leave this land").clicked() {
                    (g.mode, g.fallen) = (Mode::Play, true);
                }
                if g.sim.won && !g.sim.lost(g.me) && ui.button("Sail for a new land").clicked() {
                    g.mode = Mode::Play;
                    g.plan_voyage();
                }
                if ui.button("Save").clicked() {
                    g.save(true);
                }
                if ui.button("How to play").clicked() {
                    g.help = true;
                    g.mode = Mode::Play;
                }
                ui.checkbox(&mut g.music, "Music");
                ui.checkbox(&mut g.sound, "Sounds of the land");
                ui.checkbox(&mut g.borders, "Borders when seen from high up");
                ui.add_space(6.0);
                let mut pc = (g.sharp * 100.0).round();
                let now = if g.ease && g.sharp_now < g.sharp - 0.01 { format!(" (now {:.0}%)", g.sharp_now * 100.0) } else { String::new() };
                ui.label(format!("Sharpness of the scenery: {pc:.0}%{now}"));
                ui.spacing_mut().slider_width = 300.0;
                ui.visuals_mut().widgets.inactive.bg_fill = Color32::from_rgb(110, 92, 64);
                if ui.add(egui::Slider::new(&mut pc, 40.0..=100.0).step_by(5.0).show_value(false)).changed() {
                    g.sharp = pc / 100.0;
                }
                ui.checkbox(&mut g.ease, "Lower it by itself when slow");
                ui.checkbox(&mut g.light, "Lighter grass, shadows and distance");
                ui.columns(2, |c| {
                    if c[0].button("Smaller text").clicked() {
                        g.scale = (g.scale - 0.1).max(0.6);
                    }
                    if c[1].button("Larger text").clicked() {
                        g.scale = (g.scale + 0.1).min(2.5);
                    }
                });
                ui.add_space(6.0);
                if ui.button("Save and go to the title").clicked() {
                    g.save(true);
                    g.mode = Mode::Title;
                    g.sel = Sel::None;
                    g.follow = false;
                }
                if ui.button("Save and quit").clicked() {
                    g.save(true);
                    g.quit = true;
                }
            });
        });
    });
}
