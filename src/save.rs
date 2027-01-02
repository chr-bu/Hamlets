//! How a land is written down, and how older ones are read.
use crate::sim::*;
use std::path::{Path, PathBuf};

/// Something that saves did not always have: the field at the end of `Sim`, and what it is where there was none yet.
struct Part {
    #[cfg_attr(not(test), allow(dead_code))]
    name: &'static str,
    none: fn() -> postcard::Result<Vec<u8>>,
    #[cfg(test)]
    of: fn(&Sim) -> postcard::Result<Vec<u8>>,
}
macro_rules! parts {
    ($($field:ident: $none:expr,)*) => {
        [$(Part {
            name: stringify!($field),
            none: || postcard::to_stdvec(&$none),
            #[cfg(test)]
            of: |s| postcard::to_stdvec(&s.$field),
        }),*]
    };
}
/// In the order they came, which is their order in `Sim`. A new one goes last in both, and that is all a new version
/// needs: the number of a version says how many of these it has.
const PARTS: [Part; 13] = parts![
    wild: Wild::default(),
    craft: Craft::default(),
    skills: std::collections::BTreeMap::<Pid, Vec<f32>>::new(),
    saga: Saga::default(),
    market: Market::default(),
    watch: Watch::default(),
    played: alone(),
    toil: Toil::default(),
    fate: Fate::default(),
    band: Band::default(),
    shops: Shops::default(),
    spoils: Spoils::default(),
    chart: Chart::default(),
];

/// The first bytes of a save that has this many of the parts. The very first version, 01, had none.
fn mark(parts: usize) -> [u8; 8] {
    let n = parts as u8 + 1;
    [b'W', b'A', b'R', b'L', b'R', b'D', b'0' + n / 10, b'0' + n % 10]
}

pub fn save_path() -> PathBuf {
    #[cfg(windows)]
    if let Ok(d) = std::env::var("APPDATA") {
        return PathBuf::from(d).join("Hamlets").join("land.save");
    }
    let base = std::env::var("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from(std::env::var("HOME").unwrap_or(".".into())).join(".local/share"));
    base.join("hamlets/land.save")
}

/// The game was called Warlords once. The first time it runs as Hamlets it brings the lands and settings along, and leaves
/// the old ones where they were.
pub fn move_in() {
    let new = save_path();
    let Some(new) = new.parent() else { return };
    let old = new.with_file_name(if cfg!(windows) { "Warlords" } else { "warlords" });
    if let Err(e) = bring_over(&old, new) {
        eprintln!("could not bring the saved land along from {}: {e}", old.display());
    }
}
pub fn bring_over(old: &Path, new: &Path) -> std::io::Result<()> {
    if new.exists() || !old.exists() {
        return Ok(());
    }
    // All or nothing: the new folder gets its name when everything is in it.
    let part = new.with_extension("part");
    std::fs::create_dir_all(&part)?;
    for f in ["land.save", "land.previous", "settings.txt"] {
        if old.join(f).exists() {
            std::fs::copy(old.join(f), part.join(f))?;
        }
    }
    std::fs::rename(part, new)
}

pub fn encode(s: &Sim) -> Result<Vec<u8>, String> {
    let mut v = mark(PARTS.len()).to_vec();
    v.extend(postcard::to_stdvec(s).map_err(|e| e.to_string())?);
    Ok(v)
}
/// A land as it was written down before there was this part.
#[cfg(test)]
pub fn encode_before(s: &Sim, part: &str) -> Vec<u8> {
    let had = PARTS.iter().position(|p| p.name == part).unwrap();
    let mut v = encode(s).unwrap();
    v.truncate(v.len() - PARTS[had..].iter().map(|p| (p.of)(s).unwrap().len()).sum::<usize>());
    v[..8].copy_from_slice(&mark(had));
    v
}
pub fn decode(b: &[u8]) -> Result<Sim, String> {
    // Older saves have the same layout with the last parts missing: add those empty, then fill them.
    let had = (0..=PARTS.len()).find(|&n| b.starts_with(&mark(n))).ok_or("this save is from another version of the game")?;
    let mut v = b[8..].to_vec();
    for p in &PARTS[had..] {
        v.extend((p.none)().map_err(|e| e.to_string())?);
    }
    let mut s: Sim = postcard::from_bytes(&v).map_err(|e| e.to_string())?;
    if s.played.is_empty() || s.played.iter().any(|&r| r == 0 || r as usize >= REALMS) {
        return Err("this save does not say who leads the realm".into());
    }
    if s.wild.animals.is_empty() {
        s.release_wild();
    }
    if s.craft.towns.is_empty() {
        s.open_mines();
    }
    if s.market.stalls.is_empty() {
        s.open_market();
    }
    if s.shops.carpenters.is_empty() {
        s.open_shops();
    }
    // Up to 0.1.15 ploughs were made to order, and there were no other tools.
    if s.craft.towns.iter().all(|t| t.stock.len() < Make::ALL.len()) {
        s.stock_tools();
        s.craft.towns.iter_mut().for_each(|t| t.order = t.order.filter(|m| m.weapon()));
    }
    if s.world.make_falls() {
        s.settle_fish();
    }
    if had < PARTS.len() {
        s.draw_chart();
    }
    s.near_pastures();
    s.swear_all();
    s.move_graves();
    s.find_lost_captains();
    s.buildings_dirty = true;
    s.craft.stale = true;
    Ok(s)
}
