#![cfg_attr(windows, windows_subsystem = "windows")] // no console window beside the game
mod app;
mod audio;
mod falls;
mod game;
mod gfx;
mod isle;
mod save;
mod sim;
mod tools;
mod ui;
mod util;
#[cfg(windows)]
mod windows;
mod world;

use tools::{arg, num};

fn main() {
    #[cfg(windows)]
    windows::prepare();
    let flag = |n: &str| std::env::args().any(|a| a == n);
    let clock = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(7, |d| d.as_secs() as u32 % 100_000);
    if flag("--simulate") {
        return tools::simulate(num("--seed", 7.0) as u32, num("--years", 1.0));
    }
    if flag("--atlas") {
        return tools::atlas(&arg("--atlas").unwrap(), arg("--seed").and_then(|s| s.parse().ok()).unwrap_or(1));
    }
    if flag("--shots") {
        return tools::shots(num("--seed", 7.0) as u32);
    }
    let seed = num("--seed", clock as f32) as u32;
    save::move_in();
    // The title screen shows the land you left, or a fresh one.
    let sim = game::Game::load().unwrap_or_else(|_| sim::Sim::new(seed, sim::Rivals::Contested));
    let mut g = game::Game::new(sim);
    g.new_seed = seed;
    if let Ok(s) = std::fs::read_to_string(app::settings_path()) {
        g.use_settings(&s);
    }
    g.scale = num("--scale", g.scale);
    g.sharp = num("--sharp", g.sharp);
    if flag("--mute") {
        g.music = false;
        g.sound = false;
    }
    let test = arg("--test-seconds").and_then(|s| s.parse().ok());
    app::run(g, flag("--windowed"), test);
}

