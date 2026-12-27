//! Sun, moon, sky, weather and the colours of the season.
use super::*;

pub(super) fn globals(s: &Sim, d: &Decor, cam: &Camera, size: (u32, u32), vp: Mat4, eye: Vec3, x: &Extra) -> Globals {
    let aspect = size.0 as f32 / size.1 as f32;
    let f = |v: Vec3, w: f32| vec4(v.x, v.y, v.z, w);
    let t = d.time;
    let (sd, el) = sun_at(s.day);
    let dayl = sstep(-0.10, 0.22, el);
    let golden = sstep(-0.12, 0.02, el) * (1.0 - sstep(0.10, 0.50, el));
    let gloom = s.cloud * 0.75;
    let night = 1.0 - sstep(-0.12, 0.14, el);
    let sunny = mix3(vec3(1.0, 0.93, 0.80), vec3(1.0, 0.56, 0.26), golden) * dayl * (1.0 - gloom * 0.72) * 1.85;
    let moon = vec3(0.34, 0.46, 0.78) * night * 0.56 * (1.0 - gloom * 0.5);
    let day_sky = mix3(vec3(0.20, 0.40, 0.74), vec3(0.50, 0.55, 0.60), gloom);
    let zen = mix3(vec3(0.034, 0.054, 0.115), day_sky, dayl) + vec3(0.05, 0.02, 0.025) * golden;
    let day_hor = mix3(vec3(0.62, 0.74, 0.86), vec3(0.66, 0.69, 0.72), gloom);
    let hor = mix3(vec3(0.045, 0.065, 0.13), day_hor, dayl) + vec3(0.42, 0.18, 0.06) * golden * (1.0 - gloom * 0.7);
    let dir = if el > -0.03 { sd } else { vec3(-0.45, 0.72, 0.5).normalize() };
    let dir = vec3(dir.x, dir.y.max(0.10), dir.z).normalize();
    let lightc = if el > -0.03 { sunny + moon * 0.3 } else { moon };
    let fade = if el > -0.03 { sstep(-0.03, 0.05, el).max(0.05) } else { sstep(-0.03, -0.09, el) };

    // Season colours, blended through the eight days of the year.
    let y = s.day % YEAR;
    let ring = |c: [Vec3; 8]| {
        let k = y - 0.5;
        let i = k.floor();
        let a = c[i.rem_euclid(8.0) as usize];
        a.lerp(c[(i + 1.0).rem_euclid(8.0) as usize], sstep(0.0, 1.0, k - i))
    };
    let c = |r: f32, g: f32, b: f32| vec3(r, g, b);
    let g1 = ring([c(0.17, 0.25, 0.07), c(0.15, 0.28, 0.065), c(0.16, 0.27, 0.06), c(0.20, 0.26, 0.07), c(0.25, 0.24, 0.075), c(0.25, 0.21, 0.085), c(0.21, 0.19, 0.10), c(0.17, 0.18, 0.09)]);
    let g2 = ring([c(0.24, 0.30, 0.10), c(0.22, 0.34, 0.08), c(0.26, 0.33, 0.085), c(0.33, 0.33, 0.11), c(0.36, 0.30, 0.12), c(0.33, 0.27, 0.14), c(0.27, 0.23, 0.14), c(0.22, 0.22, 0.12)]);
    let l1 = ring([c(0.17, 0.28, 0.07), c(0.12, 0.25, 0.055), c(0.085, 0.19, 0.045), c(0.09, 0.18, 0.045), c(0.42, 0.24, 0.05), c(0.42, 0.13, 0.035), c(0.25, 0.12, 0.05), c(0.20, 0.16, 0.06)]);
    let l2 = ring([c(0.25, 0.36, 0.10), c(0.17, 0.32, 0.07), c(0.13, 0.25, 0.06), c(0.15, 0.24, 0.06), c(0.58, 0.40, 0.07), c(0.60, 0.26, 0.05), c(0.30, 0.17, 0.07), c(0.24, 0.22, 0.08)]);
    let cr = ring([c(0.22, 0.34, 0.08), c(0.20, 0.38, 0.08), c(0.30, 0.42, 0.10), c(0.62, 0.50, 0.16), c(0.76, 0.56, 0.18), c(0.70, 0.50, 0.17), c(0.45, 0.36, 0.18), c(0.3, 0.3, 0.12)]);
    // Leaves on the trees, flowers in the grass.
    let leaf = ring([c(0.93, 0.75, 0.), c(1.2, 1.0, 0.), c(1.2, 1.0, 0.), c(1.15, 0.8, 0.), c(1.0, 0.25, 0.), c(0.62, 0., 0.), c(0.03, 0., 0.), c(0.08, 0., 0.)]);

    let mist = if s.sky == Sky::Mist { 1.0 } else { 0.0 } * sstep(0.02, 0.1, s.wet);
    // Thinner from high up, so that the whole land stays readable.
    let fog = (0.00055 + 0.0009 * s.wet + 0.006 * mist + 0.0004 * golden + 0.0004 * night) * lerp(1.0, 0.35, sstep(120.0, 420.0, cam.dist));
    let focus = vec3(cam.at.x, cam.y, cam.at.y);
    let r0 = (cam.dist * 0.62).clamp(16.0, 300.0) * (aspect / 1.78).clamp(1.0, 1.5);
    let radii = [r0, r0 * 2.7, (r0 * 7.5).min(900.0)];
    let sh = radii.map(|r| {
        let v = look_at(Vec3::ZERO, -dir, if dir.y > 0.98 { Vec3::X } else { Vec3::Y });
        let mut q = v.transform_point3(focus);
        let texel = 2.0 * r / SHADOW as f32;
        q = (q / texel).floor() * texel;
        let deep = r * 1.5 + 160.0;
        ortho(q.x - r, q.x + r, q.y - r, q.y + r, -q.z - deep, -q.z + deep) * v
    });
    Globals {
        vp,
        ivp: vp.inverse(),
        sh,
        cam: f(eye, t % 7200.0),
        focus: f(focus, cam.dist),
        sun: f(dir, fade),
        sunc: f(lightc, night),
        skyc: f(zen * 0.66, s.snow),
        horc: f(hor * 0.66, s.wet),
        ambg: f(mix3(vec3(0.03, 0.035, 0.05), vec3(0.20, 0.19, 0.14), dayl), s.cloud),
        fog: vec4(fog, 0.035, leaf.x, d.wind),
        grass1: f(g1, x.borders),
        grass2: f(g2, 0.0),
        leaf1: f(l1, 0.0),
        leaf2: f(l2, leaf.y),
        crop: f(cr, d.blown),
        misc: vec4(radii[0], radii[1], radii[2], if s.sky == Sky::Snow { 2.0 } else if s.sky == Sky::Rain { 1.0 } else { 0.0 }),
        screen: vec4(size.0 as f32, size.1 as f32, 0.0, el),
        realms: REALM_RGB.map(|c| vec4(c[0] as f32, c[1] as f32, c[2] as f32, 255.0) / 255.0).map(|c| vec4(c.x.powf(2.2), c.y.powf(2.2), c.z.powf(2.2), 1.0)),
        lights: [[Vec4::ZERO; 2]; 32],
    }
}
