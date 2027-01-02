//! The end of an island and the way to the next: the sea chart, who sails along, and defeat.
use super::*;

/// "Gorm Fairbank, 41, renowned fighter, with 3 of the family"
fn mate(s: &Sim, c: Pid) -> String {
    let home = s.household(c).len();
    let kin = match home { 0 => String::new(), n => format!(", and {n} of the family") };
    let old = match s.sail_along(c).len() { 0 => String::new(), 1 => ", with a veteran".into(), n => format!(", with {n} veterans") };
    format!("{}, {}, {}{kin}{old}", s.p(c).full(), s.p(c).age(s.day) as u32, s.repute(c))
}

pub(super) fn voyage(ctx: &egui::Context, g: &mut Game) {
    let Some(mut v) = g.voyage else { return };
    let (go, stay) = g.sim.retinue();
    let peace = g.sim.saga.peace || g.sim.rivals == Rivals::None;
    let (mut sail, mut rest) = (false, false);
    egui::Area::new("voyage".into()).anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0)).order(egui::Order::Foreground).show(ctx, |ui| {
        frame().fill(PANEL.to_opaque()).inner_margin(Margin::symmetric(40, 26)).show(ui, |ui| {
            ui.set_width(520.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("The balance has tipped").size(38.0).color(GOLD));
                ui.label("Most of this land looks to you. Beyond the horizon lies another.");
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Next land:").color(DIM));
                ui.label(crate::isle::Shape::of(v.seed).title());
                if ui.button("Another course").clicked() {
                    v.tack += 1;
                    v.seed = g.sim.course(v.tack);
                }
            });
            ui.horizontal(|ui| {
                for (r, n, t) in RIVALS {
                    ui.radio_value(&mut v.rivals, r, n).on_hover_text(t);
                }
            });
            ui.add_space(8.0);
            ui.label(RichText::new("Who goes ashore first?").color(DIM));
            for &c in &go {
                ui.radio_value(&mut v.lead, Some(c), mate(&g.sim, c));
            }
            if !stay.is_empty() {
                ui.add_space(4.0);
                ui.label(RichText::new("Staying here to grow old in peace").color(DIM));
                for &c in &stay {
                    ui.label(format!("{}, {}, {}", g.sim.p(c).full(), g.sim.p(c).age(g.sim.day) as u32, g.sim.repute(c)));
                }
            }
            ui.add_space(12.0);
            ui.vertical_centered(|ui| {
                sail = ui.add_sized([340.0, 40.0], egui::Button::new(RichText::new("Sail on").size(22.0))).clicked();
                rest = ui.add_sized([340.0, 34.0], egui::Button::new(if peace { "Stay a while" } else { "Stay a while, and make peace" })).on_hover_text("You can sail later from the menu.").clicked();
            });
        });
    });
    g.voyage = Some(v);
    if rest {
        g.stay();
    }
    if sail {
        // The land as it was left is kept beside the save.
        g.save(true);
        Game::keep_old_save();
        g.sail();
        g.save(false);
    }
}

/// What is known of an island before anybody sets foot on it, or what has become of it.
fn about(ui: &mut egui::Ui, s: &Sim, i: usize) {
    let c = &s.chart;
    let isle = &c.isles[i];
    let here = i == c.here as usize;
    ui.horizontal(|ui| {
        ui.label(RichText::new(&isle.name).size(24.0).color(GOLD));
        ui.label(RichText::new(crate::isle::Shape::of(isle.seed).title()).color(DIM));
    });
    let names: Vec<String> = c.lords(i).into_iter().map(|l| s.lord_name(l)).collect();
    let all = match names.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        Some((last, _)) => last.clone(),
        None => String::new(),
    };
    let gift = |k| isle.boon.words(isle.boon.amount(k));
    if isle.won {
        let who = match &isle.steward {
            _ if here => "Yours. You are here.".into(),
            Some(w) => format!("Yours. {}, {}, looks after it, and sends {} to every landing.", w.name, w.what, gift(Some(w.skill))),
            None => format!("Yours, but nobody was left in charge. It sends {} to every landing.", gift(None)),
        };
        ui.label(who);
        return;
    }
    ui.label(match isle.hold {
        _ if names.is_empty() => "No lord has a footing here any more. The people are free to choose you.".into(),
        Hold::Home(_) => format!("{all} is from here, and holds most of what there is, with walled villages and captains of renown. Win it, and {all} is out of the campaign."),
        Hold::Free => format!("Mostly free folk. {all} has a single village."),
        Hold::Contested => format!("{all} contend for it."),
    });
    ui.horizontal(|ui| {
        ui.label(RichText::new(if here { "You are here." } else { ["Nobody stands in the way.", "An easy landing.", "A fair fight.", "A hard fight.", "The hardest there is."][c.might(i)] }).color(INK));
        ui.label(RichText::new(format!("Once yours it sends up to {} to every landing.", gift(Some(1.0)))).color(DIM));
    });
    if !here && !c.in_reach(i) {
        ui.label(RichText::new("Too far to sail from any island of yours.").color(DIM));
    }
}

/// The archipelago. Returns the island that was clicked.
fn sea(ui: &mut egui::Ui, s: &Sim, chosen: usize, width: f32) -> Option<usize> {
    let c = &s.chart;
    let (rect, _) = ui.allocate_exact_size(vec2(width, width / 1.7), Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 4.0, Color32::from_rgb(38, 62, 74));
    let at = |i: usize| rect.min + vec2(c.isles[i].at.x * rect.width(), c.isles[i].at.y * rect.height());
    let r = (rect.height() * 0.44 / (c.isles.len() as f32).sqrt()).min(64.0);
    for (i, isle) in c.isles.iter().enumerate() {
        for &n in isle.near.iter().filter(|&&n| (n as usize) > i) {
            // Ways that can be sailed stand out from those that cannot yet.
            let open = isle.won || c.isles[n as usize].won;
            let col = if open { INK.gamma_multiply(0.55) } else { DIM.gamma_multiply(0.25) };
            p.extend(egui::Shape::dashed_line(&[at(i), at(n as usize)], Stroke::new(1.5_f32, col), 5.0, 6.0));
        }
    }
    let mut hit = None;
    for (i, isle) in c.isles.iter().enumerate() {
        let mid = at(i);
        let lords = c.lords(i);
        let owner = if isle.won { Some(s.first()) } else if let Hold::Home(l) = isle.hold { Some(l) } else { None };
        let shape = crate::isle::Isle::new(isle.seed);
        const N: usize = 44;
        let mut mesh = egui::Mesh::default();
        // Shallows in the colour of whoever holds it, and the land on top of them.
        for (from, to, col) in [(-0.16, 0.02, owner.map_or(Color32::from_rgb(92, 124, 128), realm_col)), (0.0, 0.05, if owner.is_none() || isle.won { Color32::from_rgb(132, 150, 84) } else { Color32::from_rgb(150, 138, 92) })] {
            let first = mesh.vertices.len() as u32;
            for k in 0..(N + 1) * (N + 1) {
                let q = V2::new((k % (N + 1)) as f32, (k / (N + 1)) as f32) / N as f32 * 2.3 - 1.15;
                // The silhouette alone would be too smooth for a coast.
                let wave = |f: f32, o: f32| ((q.x * f + o).sin() + (q.y * f * 1.13 + o * 2.0).cos()) * 0.5;
                let o = isle.seed as f32;
                let rough = wave(7.0, o) * 0.05 + wave(15.0, o * 1.7) * 0.03;
                mesh.colored_vertex(mid + vec2(q.x, q.y) * r, col.gamma_multiply(crate::util::sstep(from, to, shape.inland(q) + rough)));
            }
            for k in (0..N * (N + 1)).filter(|k| k % (N + 1) < N) {
                let (a, w) = (first + k as u32, N as u32 + 1);
                mesh.add_triangle(a, a + 1, a + w);
                mesh.add_triangle(a + 1, a + w + 1, a + w);
            }
        }
        p.add(mesh);
        let area = Rect::from_center_size(mid, vec2(r * 2.0, r * 2.0));
        let resp = ui.interact(area, ui.id().with(("isle", i)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        if resp.clicked() {
            hit = Some(i);
        }
        if i == chosen || resp.hovered() {
            p.circle_stroke(mid, r * 1.02, Stroke::new(if i == chosen { 2.5_f32 } else { 1.0 }, GOLD));
        }
        let name = if i == c.here as usize { format!("{} (here)", isle.name) } else { isle.name.clone() };
        let ga = p.layout_no_wrap(name, FontId::proportional(16.0), INK);
        let w = ga.size().x;
        let x = (mid.x - w * 0.5).clamp(rect.left() + 6.0, rect.right() - w - 6.0);
        let box_ = Rect::from_min_size(pos2(x, mid.y + r * 0.72), ga.size());
        p.rect_filled(box_.expand2(vec2(5.0, 1.0)), 3.0, PANEL.gamma_multiply(0.8));
        p.galley(box_.min, ga, INK);
        // The banners of the lords who are there.
        let flags = if isle.won { vec![s.first()] } else { lords };
        for (k, l) in flags.iter().enumerate() {
            let q = mid + vec2((k as f32 - (flags.len() as f32 - 1.0) * 0.5) * 17.0, -4.0);
            p.line_segment([q, q - vec2(0.0, 19.0)], Stroke::new(2.0_f32, INK));
            p.add(egui::Shape::convex_polygon(vec![q - vec2(-1.0, 19.0), q - vec2(-13.0, 15.0), q - vec2(-1.0, 10.0)], realm_col(*l), Stroke::new(1.0_f32, PANEL.to_opaque())));
        }
    }
    hit
}

/// Just looking: how the campaign stands.
pub(super) fn look(ctx: &egui::Context, g: &mut Game) {
    let Some(mut i) = g.look else { return };
    let mut shut = false;
    let wide = (middle(ctx).width() - 120.0).min(760.0);
    egui::Area::new("chart".into()).anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0)).order(egui::Order::Foreground).show(ctx, |ui| {
        frame().fill(PANEL.to_opaque()).inner_margin(Margin::symmetric(26, 20)).show(ui, |ui| {
            ui.set_width(wide);
            ui.label(RichText::new(format!("{} of {} islands are yours", g.sim.chart.held(), g.sim.chart.isles.len())).heading().color(GOLD));
            i = sea(ui, &g.sim, i, wide).unwrap_or(i);
            about(ui, &g.sim, i);
            ui.add_space(8.0);
            ui.vertical_centered(|ui| shut = ui.add_sized([240.0, 34.0], egui::Button::new("Back to the land")).clicked());
        });
    });
    g.look = (!shut).then_some(i);
}

/// An island is won: where to next, who leads the landing, and who stays. Or the whole campaign is.
pub(super) fn chart(ctx: &egui::Context, g: &mut Game) {
    let Some(mut v) = g.voyage else { return };
    let (go, stay) = g.sim.retinue();
    let c = &g.sim.chart;
    let (Some(now), done) = (c.isle().cloned(), c.complete()) else { return };
    let mut show = g.look.or(v.to).unwrap_or(c.here as usize);
    let (mut sail, mut rest, mut anew) = (false, false, false);
    let peace = g.sim.saga.peace;
    let m = middle(ctx);
    let wide = ((m.width() - 130.0) * 0.56).min(700.0);
    let side = (m.width() - 130.0 - wide).min(430.0);
    egui::Area::new("voyage".into()).anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0)).order(egui::Order::Foreground).show(ctx, |ui| {
        frame().fill(PANEL.to_opaque()).inner_margin(Margin::symmetric(26, 20)).show(ui, |ui| {
            ui.set_width(wide + side + 24.0);
            if done {
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("All the islands are yours").size(38.0).color(GOLD));
                    let years = g.sim.saga.isles.iter().map(|i| i.years).sum::<f32>() + g.sim.day / YEAR;
                    let fell = g.sim.saga.roll.iter().filter(|l| l.end == End::Fell).count();
                    ui.label(format!("The campaign is won, after {years:.0} years on {} islands. {}", c.isles.len(), match fell { 0 => "None of your captains fell.".into(), 1 => "One captain fell on the way.".into(), n => format!("{n} captains fell on the way.") }));
                });
            } else {
                ui.label(RichText::new(format!("{} is yours", now.name)).size(34.0).color(GOLD));
            }
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(wide);
                    if let Some(i) = sea(ui, &g.sim, show, wide) {
                        show = i;
                    }
                    about(ui, &g.sim, show);
                });
                ui.add_space(8.0);
                ui.vertical(|ui| {
                    ui.set_width(side);
                    if done {
                        ui.label(RichText::new("Who was there at the end").color(DIM));
                        go.iter().chain(&stay).for_each(|&x| { ui.label(mate(&g.sim, x)); });
                        return;
                    }
                    ui.label(RichText::new("Who leads the landing, and who stays?").color(DIM));
                    egui::ScrollArea::vertical().max_height((m.height() - 330.0).max(160.0)).show(ui, |ui| {
                        for (&x, sails) in go.iter().map(|x| (x, true)).chain(stay.iter().map(|x| (x, false))) {
                            ui.label(mate(&g.sim, x));
                            ui.horizontal(|ui| {
                                ui.add_space(12.0);
                                if sails && ui.radio(v.lead == Some(x), "Leads").clicked() {
                                    v.lead = Some(x);
                                    v.steward = v.steward.filter(|&w| w != x);
                                }
                                if ui.radio(v.steward == Some(x), "Steward here").clicked() && (!sails || go.len() > 1) {
                                    v.steward = Some(x);
                                    if v.lead == Some(x) {
                                        v.lead = go.iter().copied().find(|&o| o != x);
                                    }
                                }
                                if !sails {
                                    ui.label(RichText::new("stays either way").small().color(DIM));
                                }
                            });
                        }
                    });
                    if ui.radio(v.steward.is_none(), "No steward here").clicked() {
                        v.steward = None;
                    }
                    let n = now.boon.amount(v.steward.map(|w| g.sim.stewardship(w)));
                    ui.add_space(4.0);
                    ui.label(RichText::new(format!("{} will send {} to every landing. The more its steward has learned, the more it sends.", now.name, now.boon.words(n))).small().color(GOLD));
                });
            });
            ui.add_space(10.0);
            ui.vertical_centered(|ui| {
                if done {
                    anew = ui.add_sized([340.0, 40.0], egui::Button::new(RichText::new("Begin another campaign").size(22.0))).clicked();
                } else {
                    let to = v.to.map(|i| c.isles[i].name.clone());
                    let text = to.as_ref().map_or("Choose an island on the chart".into(), |t| format!("Sail for {t}"));
                    sail = ui.add_enabled_ui(to.is_some(), |ui| ui.add_sized([340.0, 40.0], egui::Button::new(RichText::new(text).size(22.0))).clicked()).inner;
                }
                rest = ui.add_sized([340.0, 34.0], egui::Button::new(if peace || done { "Stay a while" } else { "Stay a while, and make peace" })).on_hover_text("You can open this again from the menu.").clicked();
            });
        });
    });
    // Islands that cannot be reached may be looked at, but not sailed to.
    v.to = g.sim.chart.in_reach(show).then_some(show);
    g.look = Some(show);
    g.voyage = Some(v);
    if rest {
        g.stay();
    }
    if anew {
        g.save(true);
        (g.voyage, g.mode, g.sel, g.follow) = (None, Mode::Title, Sel::None, false);
    }
    if sail {
        // The land as it was left is kept beside the save.
        g.save(true);
        Game::keep_old_save();
        g.sail();
        g.save(false);
    }
}

/// All is lost: what now?
pub(super) fn fallen(ctx: &egui::Context, g: &mut Game) {
    let isles = g.sim.saga.isles.len();
    let (mut again, mut back, mut new, mut watch) = (false, false, false, false);
    egui::Area::new("fallen".into()).anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0)).order(egui::Order::Foreground).show(ctx, |ui| {
        frame().fill(PANEL.to_opaque()).inner_margin(Margin::symmetric(40, 26)).show(ui, |ui| {
            ui.set_width(440.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("All is lost").size(38.0).color(GOLD));
                let years = g.sim.day / YEAR;
                let time = if years < 1.0 { "less than a year".to_string() } else { format!("{} year{}", years as u32, if years < 2.0 { "" } else { "s" }) };
                ui.label(match g.sim.victor() {
                    Some(w) if w != g.me => format!("Most of the land looks to {}, after {time}. The people go on without you.", g.sim.lord_name(w)),
                    _ => format!("Your last hamlet has fallen, after {time} on this land. The people go on without you."),
                });
                ui.add_space(12.0);
                let big = |ui: &mut egui::Ui, t: &str| ui.add_sized([340.0, 40.0], egui::Button::new(RichText::new(t).size(20.0))).clicked();
                if isles == 0 {
                    again = big(ui, "Try this land again");
                } else {
                    back = big(ui, "Return to the last island");
                }
                new = big(ui, "Choose another land");
                watch = ui.add_sized([340.0, 34.0], egui::Button::new("Watch what becomes of it")).clicked();
            });
        });
    });
    if watch || new {
        g.fallen = false;
    }
    if new {
        (g.mode, g.sel, g.follow) = (Mode::Title, Sel::None, false);
    }
    if again {
        g.try_again();
    }
    if back {
        match g.turn_back() {
            // From there they can set out again.
            Ok(()) => g.plan_voyage(),
            Err(e) => g.say(format!("The last island cannot be opened: {e}")),
        }
    }
}
