//! The interface, drawn over the land with egui.
mod folk;
mod host;
mod map;
mod menus;
mod nature;
mod sailing;
mod village;

use crate::game::*;
use crate::sim::*;
use egui::{Align, Align2, Color32, CornerRadius, FontId, Frame, Margin, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2, pos2, vec2};
use glam::Vec2 as V2;
use {folk::*, host::*, map::*, menus::*, nature::*, sailing::*, village::*};

const INK: Color32 = Color32::from_rgb(238, 226, 200);
const DIM: Color32 = Color32::from_rgb(178, 162, 134);
const GOLD: Color32 = Color32::from_rgb(230, 188, 104);
const PANEL: Color32 = Color32::from_rgba_premultiplied(26, 21, 17, 224);
const EDGE: Color32 = Color32::from_rgb(98, 78, 50);

pub fn setup(ctx: &egui::Context) {
    let mut f = egui::FontDefinitions::default();
    f.font_data.insert("a".into(), std::sync::Arc::new(egui::FontData::from_static(include_bytes!("../assets/fonts/Alegreya.ttf"))));
    f.families.get_mut(&egui::FontFamily::Proportional).unwrap().insert(0, "a".into());
    ctx.set_fonts(f);
    ctx.set_theme(egui::Theme::Dark);
    ctx.style_mut_of(egui::Theme::Dark, |s| {
        use egui::TextStyle::*;
        s.text_styles = [(Small, 15.0), (Body, 18.0), (Button, 18.0), (Heading, 26.0), (Monospace, 15.0)].into_iter().map(|(t, z)| (t, FontId::proportional(z))).collect();
        s.spacing.item_spacing = vec2(8.0, 5.0);
        s.spacing.button_padding = vec2(11.0, 4.0);
        s.interaction.selectable_labels = false;
        let v = &mut s.visuals;
        v.override_text_color = Some(INK);
        v.panel_fill = PANEL;
        v.window_fill = PANEL;
        v.window_stroke = Stroke::new(1.0_f32, EDGE);
        v.extreme_bg_color = Color32::from_rgb(16, 13, 10);
        v.hyperlink_color = GOLD;
        v.selection.bg_fill = Color32::from_rgb(112, 82, 40);
        v.selection.stroke = Stroke::new(1.0_f32, GOLD);
        for (w, c) in [(&mut v.widgets.inactive, (58, 46, 33)), (&mut v.widgets.hovered, (86, 67, 43)), (&mut v.widgets.active, (112, 84, 48)), (&mut v.widgets.open, (86, 67, 43))] {
            w.weak_bg_fill = Color32::from_rgb(c.0, c.1, c.2);
            w.bg_fill = w.weak_bg_fill;
            w.corner_radius = CornerRadius::same(4);
            w.bg_stroke = Stroke::new(1.0_f32, EDGE);
        }
    });
}

fn frame() -> Frame {
    Frame::new().fill(PANEL).stroke(Stroke::new(1.0_f32, EDGE)).corner_radius(CornerRadius::same(6)).inner_margin(Margin::symmetric(16, 12))
}
fn realm_col(r: u8) -> Color32 {
    let c = REALM_RGB[r as usize];
    Color32::from_rgb(c[0], c[1], c[2])
}
fn link(ui: &mut egui::Ui, s: impl Into<String>) -> bool {
    let r = ui.add(egui::Label::new(RichText::new(s.into()).color(GOLD)).sense(Sense::click()));
    r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}
fn bar(ui: &mut egui::Ui, name: &str, v: f32, c: Color32) {
    ui.horizontal(|ui| {
        let (l, _) = ui.allocate_exact_size(vec2(64.0, 18.0), Sense::hover());
        let font = egui::TextStyle::Small.resolve(ui.style());
        ui.painter().text(l.left_center(), Align2::LEFT_CENTER, name, font, DIM);
        let (r, _) = ui.allocate_exact_size(vec2(200.0, 8.0), Sense::hover());
        ui.painter().rect_filled(r, 3.0, Color32::from_rgb(52, 42, 32));
        ui.painter().rect_filled(Rect::from_min_size(r.min, vec2(200.0 * (v / 100.0).clamp(0.0, 1.0), 8.0)), 3.0, c);
    });
}

/// The part of the screen that holds the interface: 3:2 in the middle, so that nothing sits far out on a wide screen.
/// Laptop screens a touch wider than that are used in full.
fn middle(ctx: &egui::Context) -> Rect {
    let r = ctx.content_rect();
    let w = if r.width() <= r.height() * 1.62 { r.width() } else { r.height() * 1.5 };
    Rect::from_center_size(r.center(), vec2(w, r.height()))
}
/// How far in from the screen's sides, and how far down, the side panels start.
fn sides(ctx: &egui::Context) -> Vec2 {
    let m = middle(ctx);
    // On small screens or with large text they go below the bar at the top instead of beside it.
    let down = if m.width() < 1660.0 { 122.0 } else { 12.0 };
    vec2(m.left() - ctx.content_rect().left() + 12.0, down)
}

pub fn draw(ctx: &egui::Context, g: &mut Game) {
    match g.mode {
        Mode::Title => return title(ctx, g),
        Mode::Menu => menu(ctx, g),
        Mode::Play => {}
    }
    labels(ctx, g);
    top(ctx, g);
    card(ctx, g);
    captains(ctx, g);
    minimap(ctx, g);
    // With very large text there is room for only one of the two side panels.
    if g.news && (g.sel == Sel::None || middle(ctx).width() > 900.0) {
        chronicle(ctx, g);
    }
    ask(ctx, g);
    if g.help {
        help(ctx, g);
    }
    if g.voyage.is_some() && g.sim.chart.on() {
        chart(ctx, g);
    } else if g.voyage.is_some() {
        voyage(ctx, g);
    } else if g.look.is_some() {
        look(ctx, g);
    }
    if g.fallen {
        fallen(ctx, g);
    }
    if let Some((t, left)) = &g.toast {
        egui::Area::new("toast".into()).anchor(Align2::CENTER_TOP, vec2(0.0, 118.0)).interactable(false).show(ctx, |ui| {
            ui.set_opacity(left.min(1.0));
            frame().show(ui, |ui| ui.label(t));
        });
    }
}

fn top(ctx: &egui::Context, g: &mut Game) {
    egui::Area::new("top".into()).anchor(Align2::CENTER_TOP, vec2(0.0, 12.0)).show(ctx, |ui| {
        frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(170.0);
                    let h = g.sim.hour();
                    let part = match h as u32 { 0..=4 => "night", 5..=7 => "early morning", 8..=11 => "morning", 12..=16 => "afternoon", 17..=20 => "evening", _ => "night" };
                    ui.label(RichText::new(g.sim.date(g.sim.day)).size(23.0));
                    let sky = match g.sim.sky { Sky::Clear => "clear", Sky::Cloudy => "cloudy", Sky::Rain => "rain", Sky::Mist => "mist", Sky::Snow => "snow" };
                    let mut c = part.to_string();
                    c[..1].make_ascii_uppercase();
                    match g.sim.reprieve(g.me) {
                        Some(d) => ui.label(RichText::new(format!("No hamlet left. {d:.1} days to win one!")).small().color(GOLD)),
                        None if g.sim.lost(g.me) => ui.label(RichText::new("All is lost").small().color(GOLD)),
                        None => ui.label(RichText::new(format!("{c}, {sky}")).small().color(DIM)),
                    };
                });
                balance(ui, g);
                ui.vertical(|ui| {
                    ui.set_width(270.0);
                    ui.horizontal(|ui| {
                        if ui.selectable_label(g.paused, "Pause").clicked() {
                            g.paused = !g.paused;
                        }
                        for (s, n) in [(1.0, "1×"), (3.0, "3×"), (8.0, "8×")] {
                            if ui.selectable_label(!g.paused && g.speed == s, n).clicked() {
                                g.speed = s;
                                g.paused = false;
                            }
                        }
                        if ui.button("Retinue").on_hover_text("Your captains, and those who are gone (R)").clicked() {
                            g.sel = if g.sel == Sel::Retinue { Sel::None } else { Sel::Retinue };
                        }
                    });
                    ui.horizontal(|ui| {
                        if ui.button("Meet someone").on_hover_text("Follow a villager for a while (N)").clicked() {
                            g.meet_someone();
                        }
                        if ui.button("Wildlife").on_hover_text("How the animals are getting on (V)").clicked() {
                            g.sel = if g.sel == Sel::Wildlife { Sel::None } else { Sel::Wildlife };
                        }
                        if ui.button("Menu").clicked() {
                            g.mode = Mode::Menu;
                        }
                    });
                });
            });
        });
    });
}

/// The scales: your villages against what is needed for peace.
fn balance(ui: &mut egui::Ui, g: &Game) {
    let n = g.sim.villages.len();
    let need = (n * 2).div_ceil(3);
    let mine = g.sim.holdings(g.me);
    let (r, resp) = ui.allocate_exact_size(vec2(212.0, 66.0), Sense::hover());
    let p = ui.painter();
    let c = pos2(r.center().x, r.top() + 13.0);
    let t = (0.24 - 0.48 * mine as f32 / need as f32).max(-0.24);
    let arm = vec2(t.cos(), t.sin()) * 82.0;
    let wood = Stroke::new(3.0_f32, GOLD);
    p.line_segment([c, pos2(c.x, r.bottom() - 4.0)], Stroke::new(4.0_f32, Color32::from_rgb(150, 116, 66)));
    p.line_segment([pos2(c.x - 18.0, r.bottom() - 3.0), pos2(c.x + 18.0, r.bottom() - 3.0)], wood);
    p.line_segment([c - arm, c + arm], wood);
    p.circle_filled(c, 5.0, GOLD);
    for (s, col, k) in [(-1.0, realm_col(g.me), mine), (1.0, Color32::from_rgb(150, 140, 124), n - mine)] {
        let e = c + arm * s;
        let pan = e + vec2(0.0, 24.0);
        for x in [-15.0, 15.0] {
            p.line_segment([e, pan + vec2(x, 0.0)], Stroke::new(1.0_f32, DIM));
        }
        p.rect_filled(Rect::from_center_size(pan + vec2(0.0, 2.0), vec2(38.0, 4.0)), 2.0, GOLD);
        p.text(pan + vec2(0.0, -10.0), Align2::CENTER_CENTER, k.to_string(), FontId::proportional(19.0), col.lerp_to_gamma(Color32::WHITE, 0.35));
    }
    let mut tip = format!("{mine} of {n} villages look to you. At {need} you can sail on, or make peace.");
    if g.sim.deadly() {
        let first = (1..REALMS as u8).filter(|&r| r != g.me).max_by_key(|&r| g.sim.holdings(r)).unwrap();
        tip += &format!(" {} has {}, and wins the land at {need}.", g.sim.lord_name(first), g.sim.holdings(first));
    }
    resp.on_hover_text(tip);
}

fn card(ctx: &egui::Context, g: &mut Game) {
    if g.sel == Sel::None {
        return;
    }
    let mut next = None;
    let mut close = false;
    egui::Area::new("card".into()).anchor(Align2::LEFT_TOP, sides(ctx)).show(ctx, |ui| {
        frame().show(ui, |ui| {
            ui.set_width(390.0);
            match g.sel {
                Sel::Person(p) => person(ui, g, p, &mut next),
                Sel::Village(v) => village(ui, g, v, &mut next),
                Sel::House(b) => house(ui, g, b, &mut next),
                Sel::Host(h) => host(ui, g, h, &mut next),
                Sel::Animal(a) => animal(ui, g, a, &mut next),
                Sel::Shoal(k) => shoal(ui, g, k),
                Sel::Wildlife => wildlife(ui, g, &mut next),
                Sel::Retinue => retinue(ui, g, &mut next),
                Sel::Trade => trade(ui, g, &mut next),
                Sel::None => {}
            }
            ui.add_space(4.0);
            if ui.button("Close").clicked() {
                close = true;
            }
        });
    });
    if close {
        g.sel = Sel::None;
        g.follow = false;
    }
    if let Some(n) = next {
        let was = g.follow;
        g.sel = n;
        match n {
            Sel::Person(p) if g.sim.out_of_sight(g.me, p) => g.follow = false,
            Sel::Person(p) => {
                g.goal.at = g.sim.p(p).pos;
                g.follow = was && g.sim.p(p).dead.is_none();
            }
            Sel::Village(v) => g.look_at(g.sim.villages[v].c, 110.0),
            Sel::Animal(a) => {
                if let Some(a) = g.sim.wild.get(a) {
                    g.goal.at = a.pos;
                    g.goal.dist = g.goal.dist.min(if a.sp == Sp::Whale { 60.0 } else { 24.0 });
                    g.follow = true;
                }
            }
            Sel::Shoal(k) => g.look_at(g.sim.wild.shoals[k].pos, 28.0),
            _ => {}
        }
    }
}

fn chronicle(ctx: &egui::Context, g: &mut Game) {
    let mut go = None;
    let at = sides(ctx);
    let room = (middle(ctx).height() - at.y - 432.0).max(60.0); // leaves room for the map
    let tall = if g.log > 0.0 { g.log.clamp(60.0, room) } else { room.min(330.0) };
    egui::Area::new("news".into()).anchor(Align2::RIGHT_TOP, vec2(-at.x, at.y)).show(ctx, |ui| {
        frame().show(ui, |ui| {
            ui.set_width(400.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Chronicle").size(22.0).color(GOLD));
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    ui.checkbox(&mut g.all_news, "All realms");
                });
            });
            let list = egui::ScrollArea::vertical().max_height(tall).auto_shrink([true, g.log == 0.0]).show(ui, |ui| {
                ui.set_width(395.0);
                for e in g.sim.news(g.me).filter(|e| g.all_news || e.heard.concerns(g.me)).take(200) {
                    let c = match e.what {
                        What::Birth => Color32::from_rgb(196, 214, 150),
                        What::Death => Color32::from_rgb(170, 164, 168),
                        What::Love => Color32::from_rgb(232, 170, 160),
                        What::Rule => Color32::from_rgb(150, 190, 236),
                        What::Clash => Color32::from_rgb(232, 122, 92),
                        What::Feast => GOLD,
                        What::Work => INK,
                        What::Wild => Color32::from_rgb(150, 204, 178),
                    };
                    let r = ui.add(egui::Label::new(RichText::new(&e.text).color(c)).wrap().sense(Sense::click()));
                    if r.on_hover_text(g.sim.date(e.day)).clicked() {
                        go = Some((e.pos, e.who));
                    }
                }
            });
            // A grip along the bottom edge.
            let (r, grip) = ui.allocate_exact_size(vec2(400.0, 12.0), Sense::click_and_drag());
            let c = if grip.hovered() || grip.dragged() { GOLD } else { DIM.gamma_multiply(0.7) };
            for y in [4.0, 8.0] {
                ui.painter().hline(r.center().x - 22.0..=r.center().x + 22.0, r.top() + y, Stroke::new(1.5_f32, c));
            }
            if let Some(p) = grip.interact_pointer_pos().filter(|_| grip.dragged()) {
                g.log = (p.y - list.inner_rect.top() - 12.0).clamp(60.0, room);
            }
            if grip.on_hover_cursor(egui::CursorIcon::ResizeVertical).on_hover_text("Drag to resize. Double-click to fit.").double_clicked() {
                g.log = 0.0;
            }
        });
    });
    if let Some((p, w)) = go {
        // The place where it happened, which says nothing about where they are now.
        g.look_at(p, 45.0);
        if let Some(w) = w {
            g.sel = Sel::Person(w);
        }
    }
}

#[cfg(test)]
mod tests;
