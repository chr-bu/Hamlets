//! Hosts and their captains: the panel, the boxes at the bottom, and what to do when something has been clicked.
use super::*;

/// "1 sword", "4 swords"
pub(super) fn count(n: usize, m: Make) -> String {
    format!("{n} {}", if n == 1 { m.spec().one } else { m.spec().many })
}
/// "14 people, 3 bows, 5 swords"
pub(super) fn arms(s: &Sim, h: &Host) -> String {
    let l = Make::ALL.iter().map(|&m| (s.armed(h, m), m)).filter(|a| a.0 > 0).map(|(n, m)| format!(", {}", count(n, m)));
    let old = match s.veterans(h) { 0 => String::new(), n => format!(", {n} seasoned") };
    format!("{} people{old}{}", h.size(), l.collect::<String>())
}

pub(super) fn host(ui: &mut egui::Ui, g: &mut Game, h: u32, next: &mut Option<Sel>) {
    let Some(host) = g.sim.host(h).cloned() else { return };
    ui.label(RichText::new(format!("{}'s host", g.sim.p(host.captain).name)).heading().color(GOLD));
    ui.label(host.describe(&g.sim));
    ui.label(format!("{}, {:.0} food", arms(&g.sim, &host), host.food));
    let spare: Vec<String> = Make::ALL.into_iter().filter(|&m| g.sim.spare(h, m) > 0).map(|m| count(g.sim.spare(h, m) as usize, m)).collect();
    if !spare.is_empty() {
        ui.label(format!("Carries {} to spare", spare.join(" and "))).on_hover_text("Spoils of war that nobody in the host can use. They go to the smithy the next time the host rests in a village of yours.");
    }
    let salve = g.sim.salve(&host);
    if salve > 0.0 {
        ui.label(format!("Honey salve heals {salve:.0} health a day")).on_hover_text(Shop::Salve.spec().tip);
    }
    ui.add_space(4.0);
    ui.label(RichText::new(format!("What {} has learned", g.sim.p(host.captain).name)).color(DIM));
    for k in Knack::ALL {
        let (s, v) = (k.spec(), g.sim.knack(host.captain, k));
        let r = ui.horizontal(|ui| {
            bar(ui, s.name, v * 100.0, GOLD.gamma_multiply(0.8));
            ui.label(RichText::new(crate::sim::captain::rank_name(v)).small().color(DIM));
        });
        r.response.on_hover_text(s.tip);
    }
    ui.separator();
    egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
        ui.set_width(380.0);
        for &p in [host.captain].iter().chain(&host.members) {
            let q = g.sim.p(p);
            ui.horizontal_wrapped(|ui| {
                if link(ui, q.full()) {
                    *next = Some(Sel::Person(p));
                }
                let role = if q.captain { "captain".into() } else { format!("{}, {}", g.sim.grade(p), q.job.title()) };
                let has: Vec<String> = Some(g.sim.wields(p).to_string()).filter(|_| !q.captain || g.sim.gear(p).is_some()).into_iter().chain(g.sim.wears(p)).collect();
                let with = if has.is_empty() { String::new() } else { format!(", with {}", has.join(", ")) };
                ui.label(RichText::new(format!("{role} from {}{with}", g.sim.villages[q.village as usize].name)).small().color(DIM));
            });
        }
    });
    ui.checkbox(&mut g.follow, "Follow with the camera");
}

pub(super) fn captains(ctx: &egui::Context, g: &mut Game) {
    let l: Vec<Host> = g.sim.banners(g.me).cloned().collect();
    if l.is_empty() {
        return;
    }
    // As many side by side as fit left of the map, the rest in rows above; centred when there is room.
    let (each, map) = (372.0, 340.0);
    let m = middle(ctx);
    let per = (((m.width() - 14.0 - map + 8.0) / each) as usize).max(1);
    let row = l.len().min(per) as f32 * each - 8.0;
    let x = (m.width() * 0.5 - map - row * 0.5).min(0.0);
    egui::Area::new("captains".into()).anchor(Align2::CENTER_BOTTOM, vec2(x, -12.0)).show(ctx, |ui| {
        for l in l.chunks(per) {
            ui.horizontal(|ui| {
                for h in l {
                    let on = g.active == Some(h.id);
                    // The whole box chooses the captain, except where there is a button.
                    let whole = egui::UiBuilder::new().id_salt(("captain", h.id)).sense(Sense::click());
                    let pick = ui.scope_builder(whole, |ui| {
                        let edge = if on { Stroke::new(2.0_f32, GOLD) } else if ui.response().contains_pointer() { Stroke::new(2.0_f32, GOLD.gamma_multiply(0.45)) } else { Stroke::new(2.0_f32, EDGE) };
                        frame().stroke(edge).show(ui, |ui| {
                            ui.set_width(330.0);
                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    let name = RichText::new(g.sim.p(h.captain).full()).size(21.0).color(if on { GOLD } else { INK });
                                    let r = ui.add(egui::Label::new(name).sense(Sense::click())).on_hover_cursor(egui::CursorIcon::PointingHand);
                                    if r.on_hover_text("Go to this captain").clicked() {
                                        g.active = Some(h.id);
                                        g.sel = Sel::Host(h.id);
                                        g.look_at(h.pos, 80.0);
                                    }
                                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                                        let low = h.food < h.size() as f32 * 1.5;
                                        ui.label(RichText::new(format!("{} strong, {:.0} food", h.size(), h.food)).small().color(if low { Color32::from_rgb(226, 120, 86) } else { DIM }));
                                    });
                                });
                                // No higher than its text, or it fills the row, which grows with every box.
                                let line = vec2(ui.available_width(), ui.text_style_height(&egui::TextStyle::Small));
                                ui.allocate_ui_with_layout(line, egui::Layout::right_to_left(Align::Min), |ui| {
                                    if let n @ 1.. = g.sim.veterans(h) {
                                        ui.label(RichText::new(format!("{n} seasoned")).small().color(GOLD)).on_hover_text("Soldiers who have been through many battles. They strike harder, are hurt less, and hit more often with a bow.");
                                    }
                                    ui.with_layout(egui::Layout::left_to_right(Align::Min).with_main_wrap(true), |ui| ui.label(RichText::new(h.describe(&g.sim)).small()));
                                });
                                ui.horizontal(|ui| {
                                    // Room for all five side by side.
                                    ui.spacing_mut().item_spacing.x = 4.0;
                                    ui.spacing_mut().button_padding.x = 7.0;
                                    for (p, n, t) in [
                                        (Posture::Gentle, "Gentle", "Ask kindly and take little. Slow, and nobody gets hurt. Gives way to a stronger host, and lets others retreat from a fight."),
                                        (Posture::Firm, "Firm", "Lean on people. Quicker if you outnumber them, but they remember. Rival hosts must leave or fight. Those who retreat are struck as they turn."),
                                        (Posture::Fierce, "Fierce", "Take what you came for. People will fight back, and some will die. Attacks rival hosts on sight, and lets nobody retreat."),
                                    ] {
                                        if ui.selectable_label(h.posture == p, n).on_hover_text(t).clicked() {
                                            g.command(Command::Bearing(h.id, p));
                                            g.active = Some(h.id);
                                        }
                                    }
                                    let forced = g.sim.toil.forced.contains(&h.id);
                                    if ui.selectable_label(forced, "Haste").on_hover_text("Forced march: whenever this host pursues another it goes much faster, but eats three times as much. With little food left it slows down again.").clicked() {
                                        g.command(Command::Force(h.id, !forced));
                                        g.active = Some(h.id);
                                    }
                                    if !h.path.is_empty() && ui.button("Halt").clicked() {
                                        g.give(h.id, Order::Hold);
                                    }
                                });
                            });
                        });
                    });
                    let box_ = pick.response.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Double-click to go there");
                    // Two quick clicks on different captains only choose them.
                    let last = egui::Id::new("last captain clicked");
                    let again = ui.data(|d| d.get_temp::<u32>(last)) == Some(h.id);
                    if box_.clicked() {
                        g.active = Some(h.id);
                        ui.data_mut(|d| d.insert_temp(last, h.id));
                    }
                    if again && (box_.double_clicked() || box_.triple_clicked()) {
                        g.sel = Sel::Host(h.id);
                        g.look_at(h.pos, 80.0);
                    }
                }
            });
        }
    });
}

pub(super) fn ask(ctx: &egui::Context, g: &mut Game) {
    let Some((v, at)) = g.ask else { return };
    let Some(h) = g.active.and_then(|a| g.sim.host(a)) else { return };
    let (id, name, posture) = (h.id, g.sim.p(h.captain).name.clone(), h.posture);
    let vil = &g.sim.villages[v];
    let own = vil.realm == g.me;
    let vn = vil.name.clone();
    let guard = g.sim.guard_might(v).ceil();
    let (shut, holds) = (g.sim.town(v).shut(), !own && g.sim.holds_out(v));
    let inside = holds && g.sim.intrudes(h, v);
    // Walls and gates are no help against those who are past them.
    let bare = g.sim.defence(v) + g.sim.defence(v).min(g.sim.town(v).weapons() as f32) * 0.4;
    let storm = if inside { bare.ceil() } else if shut { g.sim.storm(v).ceil() } else { guard };
    let smith = Make::suited(posture);
    let short = smith.is_some_and(|m| g.sim.town(v).iron < m.spec().iron);
    let foes: Vec<(u32, String, String)> = g.sim.strangers(v, g.me).iter().filter(|f| g.sim.sees_host(g.me, f)).map(|f| (f.id, g.sim.p(f.captain).name.clone(), arms(&g.sim, f))).collect();
    let ours = arms(&g.sim, h);
    let mut attack = None;
    let mut pick = None;
    egui::Area::new("ask".into()).fixed_pos(pt(ctx, at)).constrain_to(middle(ctx)).order(egui::Order::Foreground).show(ctx, |ui| {
        frame().show(ui, |ui| {
            ui.set_width(300.0);
            ui.label(RichText::new(format!("Send {name} to {vn}")).size(21.0).color(GOLD));
            if inside {
                ui.label(format!("{vn} stands by its lord, but {name} is already inside the walls. {}", if posture == Posture::Gentle { "A gentle guest may stay." } else { "They want the host gone, and will take up arms if it stays." }));
            } else if holds {
                ui.label(format!("{vn} stands by its lord and has shut its gates. {}", if posture == Posture::Fierce { "They must be broken down." } else { "Only a fierce captain can get in." }));
            }
            let mut b = |ui: &mut egui::Ui, t: &str, d: Deed, tip: String| {
                if ui.add_sized([300.0, 30.0], egui::Button::new(t)).on_hover_text(tip).clicked() {
                    pick = Some(d);
                }
            };
            if !own {
                b(ui, "Win them over", Deed::WinOver, match posture {
                    Posture::Firm if inside => "They will not be frightened. Be gentle and win their hearts, or fierce and fight them.".into(),
                    Posture::Gentle | Posture::Firm if holds && !inside => "They will be turned away at the gates.".into(),
                    Posture::Gentle => "Stay some days, talk and lend a hand until they choose you.".into(),
                    Posture::Firm => format!("Press them to join. Quicker, but they stay wary for long. Your host must be stronger than their {guard:.0}{}.", if shut { ", walls included. They have little love for their lord, and may open the gates rather than fight" } else { "" }),
                    Posture::Fierce => format!("Take the village by force against a strength of about {storm:.0}. They will be sullen, and may rise when you leave.{}", if shut && !inside { " The gates are shut and must be broken down first, under fire from the walls. If half your host falls there, the captain gives up." } else { "" }),
                });
            }
            b(ui, "Ask for followers", Deed::Muster, "More people join if you are less gentle, but the village sours.".into());
            b(ui, "Ask for food", Deed::Provision, "Fill the packs from their barn.".into());
            b(ui, "Give food", Deed::Gift, "A gift goes a long way towards winning hearts.".into());
            b(ui, "Just visit", Deed::Visit, if own { "Walk there and rest by the fire." } else { "Walk there and rest by the fire. A host that stays wins them over in time, whatever it came for, and harms nobody." }.into());
            if own {
                match smith {
                    Some(m) => b(ui, &format!("Have {} made", m.spec().many), Deed::Smithy, format!("A {} captain asks the smith for {}{}{} {ARMING}", if m == Make::Bows { "firm" } else { "fierce" }, m.spec().many, if m == Make::Bows { ": your people shoot before the lines meet. No more than half a host carries bows." } else { ": your people strike harder." }, if short { " There is no iron here yet; traders bring it from villages with a mine." } else { "" })),
                    None if g.sim.town(v).order.is_some() => b(ui, "No more weapons", Deed::Smithy, "The smith goes back to ploughs, tools and household wares. A firm captain would ask for bows, a fierce one for swords.".into()),
                    None => {}
                }
                b(ui, "Send everyone home", Deed::Settle, "The host breaks up and its people go back to their families.".into());
            }
            for (f, n, k) in &foes {
                let t = RichText::new(format!("Attack {n}'s host")).color(Color32::from_rgb(232, 122, 92));
                if ui.add_sized([300.0, 30.0], egui::Button::new(t)).on_hover_text(format!("Yours: {ours}. Theirs: {k}. Some may be hurt or killed.")).clicked() {
                    attack = Some(*f);
                }
            }
            if ui.button("Never mind").clicked() {
                g.ask = None;
            }
        });
    });
    if let Some(f) = attack {
        g.ask = None;
        g.give(id, Order::Attack(f));
    }
    if let Some(d) = pick {
        g.ask = None;
        g.give(id, Order::Village(v as u16, d));
    }
}
