//! Names over the land, and the small map with its compass.
use super::*;

pub(super) fn pt(ctx: &egui::Context, p: V2) -> Pos2 {
    let k = ctx.pixels_per_point();
    pos2(p.x / k, p.y / k)
}

pub(super) fn labels(ctx: &egui::Context, g: &mut Game) {
    let mut names: Vec<(V2, V2, Sel)> = vec![];
    let mut taken: Vec<Rect> = vec![];
    let over = ctx.pointer_hover_pos().filter(|_| g.mode == Mode::Play && !ctx.is_pointer_over_area());
    let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, "labels".into()));
    let ring = |c: V2, r: f32, col: Color32, w: f32| {
        let pts: Vec<Pos2> = (0..=40).filter_map(|k| {
            let q = c + V2::from_angle(k as f32 * 0.15708) * r;
            g.project(g.on_ground(q) + glam::Vec3::Y * 0.08).map(|q| pt(ctx, q))
        }).collect();
        if pts.len() == 41 {
            p.add(egui::Shape::line(pts, Stroke::new(w, col)));
        }
    };
    if let Some(h) = g.active.and_then(|a| g.sim.host(a)) {
        ring(h.pos, 3.2, realm_col(g.me).gamma_multiply(0.75), 2.0);
        for k in h.path.iter().step_by(3) {
            if let Some(q) = g.project(g.on_ground(*k) + glam::Vec3::Y * 0.2) {
                p.circle_filled(pt(ctx, q), 2.5, GOLD.gamma_multiply(0.7));
            }
        }
    }
    match g.sel {
        Sel::Person(i) if !g.sim.p(i).inside || g.sim.p(i).dead.is_some() => ring(g.sim.p(i).pos, 0.8, GOLD, 2.0),
        Sel::Person(i) if g.sim.p(i).dead.is_none() => ring(g.sim.buildings[g.sim.p(i).home as usize].p, 4.0, GOLD, 2.0),
        Sel::House(b) => {
            let b = &g.sim.buildings[b as usize];
            ring(b.p, b.kind.half().length() + 0.5, GOLD, 2.0)
        }
        _ => {}
    }
    if let Some((c, t)) = g.ping {
        ring(c, 0.6 + (1.2 - t) * 2.5, GOLD.gamma_multiply(t / 1.2), 2.5);
    }
    // Names that would slide in under a panel are left out.
    let panels: Vec<Rect> = ctx.memory(|m| {
        let ids = ["top", "card", "news", "mini", "captains"].map(egui::Id::new);
        ids.into_iter().filter(|&i| m.areas().is_visible(&egui::LayerId::new(egui::Order::Middle, i))).filter_map(|i| m.area_rect(i)).collect()
    });
    // What a click on the name selects goes with it.
    let mut tag = |at: Pos2, s: &str, size: f32, r: u8, a: f32, link: Option<Sel>| {
        let ga = p.layout_no_wrap(s.into(), FontId::proportional(size), INK.gamma_multiply(a));
        let mut rect = Rect::from_center_size(at, ga.size() + vec2(24.0, 5.0));
        // Names in the same place are stacked, so that none is hidden behind another.
        for _ in 0..12 {
            let Some(t) = taken.iter().find(|t| t.intersects(rect)) else { break };
            rect = rect.translate(vec2(0.0, t.min.y - 2.0 - rect.max.y));
        }
        if panels.iter().any(|p| p.intersects(rect)) {
            return;
        }
        taken.push(rect);
        let edge = if link.is_some() && over.is_some_and(|o| rect.contains(o)) {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            GOLD
        } else {
            EDGE
        };
        p.rect(rect, 4.0, PANEL.gamma_multiply(a * 0.85), Stroke::new(1.0_f32, edge.gamma_multiply(a)), StrokeKind::Inside);
        p.rect_filled(Rect::from_min_size(rect.min, vec2(6.0, rect.height())), 3.0, realm_col(r).gamma_multiply(a));
        p.galley(rect.min + vec2(15.0, 2.5), ga, INK);
        if let Some(n) = link {
            let k = ctx.pixels_per_point();
            names.push((V2::new(rect.min.x, rect.min.y) * k, V2::new(rect.max.x, rect.max.y) * k, n));
        }
    };
    if g.cam.dist > 45.0 {
        let a = ((g.cam.dist - 45.0) / 30.0).clamp(0.0, 1.0);
        for (i, v) in g.sim.villages.iter().enumerate() {
            if let Some(q) = g.project(g.on_ground(v.c) + glam::Vec3::Y * 14.0) {
                tag(pt(ctx, q), &v.name, 19.0, v.realm, a, (a > 0.3).then_some(Sel::Village(i)));
            }
        }
    }
    let unseen = g.sim.unseen(g.me);
    for h in &g.sim.hosts {
        if h.militia.is_some() || unseen.contains(&h.id) || (h.realm != g.me && g.cam.dist > 380.0) {
            continue;
        }
        if let Some(q) = g.project(g.on_ground(g.sim.p(h.captain).pos) + glam::Vec3::Y * 4.4) {
            tag(pt(ctx, q), &format!("{} · {}", g.sim.p(h.captain).name, h.size()), 16.0, h.realm, 1.0, Some(if h.realm == g.me { Sel::Host(h.id) } else { Sel::Person(h.captain) }));
        }
    }
    for s in &g.sim.watch.spies {
        if let Some(q) = g.project(g.on_ground(g.sim.p(s.id).pos) + glam::Vec3::Y * 3.2) {
            tag(pt(ctx, q), &format!("{}, your spy", g.sim.p(s.id).name), 14.0, g.me, 0.9, Some(Sel::Person(s.id)));
        }
    }
    g.names = names;
}

/// A soft glow that fades towards its edge.
fn halo(p: &egui::Painter, c: Pos2, r: f32, col: Color32) {
    const N: u32 = 32;
    let mut m = egui::Mesh::default();
    m.colored_vertex(c, col);
    for (ring, (far, glow)) in [(0.4, 0.8), (0.65, 0.35), (1.0, 0.0)].into_iter().enumerate() {
        let first = 1 + ring as u32 * N;
        for i in 0..N {
            m.colored_vertex(c + Vec2::angled(i as f32 / N as f32 * std::f32::consts::TAU) * r * far, col.gamma_multiply(glow));
            let (a, b) = (first + i, first + (i + 1) % N);
            if ring == 0 {
                m.add_triangle(0, a, b);
            } else {
                m.add_triangle(a - N, a, b);
                m.add_triangle(a - N, b, b - N);
            }
        }
    }
    p.add(m);
}

/// North is up, as on the map. The needle points the way the camera looks.
fn compass(p: &egui::Painter, c: Pos2, yaw: f32) {
    p.circle(c, 22.0, PANEL, Stroke::new(1.0_f32, GOLD.gamma_multiply(0.6)));
    for d in [vec2(1.0, 0.0), vec2(0.0, 1.0), vec2(-1.0, 0.0)] {
        p.line_segment([c + d * 16.0, c + d * 19.0], Stroke::new(1.5_f32, DIM));
    }
    p.text(c - vec2(0.0, 15.5), Align2::CENTER_CENTER, "N", FontId::proportional(12.0), INK);
    let ahead = vec2(-yaw.sin(), -yaw.cos());
    let side = ahead.rot90() * 4.0;
    for (tip, col) in [(ahead * -8.0, DIM), (ahead * 11.0, GOLD)] {
        p.add(egui::Shape::convex_polygon(vec![c + tip, c + side, c - side], col, Stroke::NONE));
    }
}

pub(super) fn minimap(ctx: &egui::Context, g: &mut Game) {
    if g.mini.is_none() {
        let n = 320usize;
        let w = &g.sim.world;
        let mut im = egui::ColorImage::filled([n, n], Color32::BLACK);
        for z in 0..n {
            for x in 0..n {
                let p = glam::vec2(x as f32 + 0.5, z as f32 + 0.5) * (1024.0 / n as f32);
                let h = w.h(p);
                let lit = 1.0 + (w.h(p + glam::vec2(2.0, 2.0)) - h) * 0.12;
                let c: [f32; 3] = if h < 0.0 {
                    let k = (h / -14.0).clamp(0.0, 1.0);
                    [70.0 - 44.0 * k, 122.0 - 60.0 * k, 138.0 - 48.0 * k]
                } else if w.river_at(p) > -900.0 {
                    [78.0, 132.0, 150.0]
                } else if h < 1.1 {
                    [196.0, 176.0, 128.0]
                } else if w.wear_at(p) > 0.3 {
                    [190.0, 164.0, 116.0]
                } else {
                    let k = (h / 34.0).clamp(0.0, 1.0);
                    [104.0 + 60.0 * k, 126.0 + 14.0 * k, 66.0 + 72.0 * k].map(|v| v * lit.clamp(0.6, 1.4))
                };
                im.pixels[z * n + x] = Color32::from_rgb(c[0] as u8, c[1] as u8, c[2] as u8);
            }
        }
        for t in &w.trees {
            let i = (t.p.y / 1024.0 * n as f32) as usize * n + (t.p.x / 1024.0 * n as f32) as usize;
            im.pixels[i] = Color32::from_rgb(58, 84, 46);
        }
        g.mini = Some(ctx.load_texture("mini", im, egui::TextureOptions::LINEAR));
    }
    let tex = g.mini.as_ref().unwrap().id();
    egui::Area::new("mini".into()).anchor(Align2::RIGHT_BOTTOM, vec2(-sides(ctx).x, -12.0)).show(ctx, |ui| {
        Frame::new().fill(PANEL).stroke(Stroke::new(1.0_f32, EDGE)).corner_radius(6).inner_margin(Margin::same(6)).show(ui, |ui| {
            let (r, resp) = ui.allocate_exact_size(Vec2::splat(300.0), Sense::click_and_drag());
            let p = ui.painter_at(r);
            p.image(tex, r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            let at = |w: V2| r.min + vec2(w.x, w.y) / 1024.0 * r.width();
            let chosen = g.active.and_then(|a| g.sim.host(a));
            if g.sim.foggy() {
                // Duller where nobody of ours can see.
                const Q: usize = 50;
                let k = r.width() / Q as f32;
                let mut m = egui::Mesh::default();
                for i in 0..Q * Q {
                    let c = vec2((i % Q) as f32, (i / Q) as f32);
                    if !g.sim.in_sight(g.me, (V2::new(c.x, c.y) + 0.5) * (1024.0 / Q as f32)) {
                        m.add_colored_rect(Rect::from_min_size(r.min + c * k, Vec2::splat(k)), Color32::from_black_alpha(95));
                    }
                }
                p.add(egui::Shape::mesh(m));
            }
            if let Some(h) = chosen {
                // Swells and fades about every three seconds.
                let k = 0.5 + 0.5 * (ui.input(|i| i.time) * 2.1).sin() as f32;
                halo(&p, at(h.pos), 17.0 + 4.0 * k, Color32::from_rgb(255, 226, 140).gamma_multiply(0.75 + 0.25 * k));
            }
            for v in &g.sim.villages {
                p.rect(Rect::from_center_size(at(v.c), Vec2::splat(9.0)), 2.0, realm_col(v.realm), Stroke::new(1.5_f32, Color32::from_rgb(30, 24, 18)), StrokeKind::Outside);
            }
            // The chosen captain goes last, on top of any others in the same place.
            let unseen = g.sim.unseen(g.me);
            for q in g.sim.watch.seen.iter().filter(|q| unseen.contains(&q.host)) {
                // Seen here a while ago.
                p.circle(at(q.pos), 3.5, realm_col(q.realm).gamma_multiply(0.35), Stroke::new(1.0_f32, Color32::WHITE.gamma_multiply(0.7 * (1.0 - (g.sim.day - q.day)).clamp(0.2, 1.0))));
            }
            for x in &g.sim.watch.spies {
                p.circle(at(g.sim.p(x.id).pos), 2.8, Color32::from_rgb(20, 20, 26), Stroke::new(1.5_f32, realm_col(g.me).lerp_to_gamma(Color32::WHITE, 0.5)));
            }
            let others = g.sim.hosts.iter().filter(|h| h.regular() && Some(h.id) != g.active && !unseen.contains(&h.id));
            for h in others.chain(chosen) {
                p.circle(at(h.pos), 4.0, realm_col(h.realm), Stroke::new(1.5_f32, Color32::WHITE));
            }
            // The part of the land in view.
            let k = |x: f32, y: f32| g.ground_at(g.size * glam::vec2(x, y));
            let q: Vec<Pos2> = [(0.0, 0.12), (1.0, 0.12), (1.0, 1.0), (0.0, 1.0)].iter().filter_map(|&(x, y)| k(x, y)).map(at).collect();
            if q.len() == 4 {
                p.add(egui::Shape::closed_line(q, Stroke::new(1.5_f32, INK)));
            } else {
                p.circle_stroke(at(g.cam.at), 7.0, Stroke::new(1.5_f32, INK));
            }
            compass(&p, r.min + Vec2::splat(28.0), g.cam.yaw);
            if let Some(m) = resp.interact_pointer_pos().filter(|_| resp.dragged() || resp.clicked()) {
                let w = (m - r.min) / r.width() * 1024.0;
                g.goal.at = glam::vec2(w.x, w.y);
                g.follow = false;
            }
        });
    });
}
