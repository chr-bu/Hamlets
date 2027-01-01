//! How a land is written down, and how older ones are read.
use crate::sim::*;
use std::path::{Path, PathBuf};

pub const MAGIC: &[u8; 8] = b"WARLRD14";
pub const BEFORE_CHART: &[u8; 8] = b"WARLRD13";
pub const BEFORE_SPOILS: &[u8; 8] = b"WARLRD12";
pub const BEFORE_SHOPS: &[u8; 8] = b"WARLRD11";
pub const BEFORE_BANDS: &[u8; 8] = b"WARLRD10";
pub const BEFORE_WAR: &[u8; 8] = b"WARLRD09";
pub const BEFORE_HASTE: &[u8; 8] = b"WARLRD08";
pub const BEFORE_LORDS: &[u8; 8] = b"WARLRD07";
pub const BEFORE_FOG: &[u8; 8] = b"WARLRD06";
pub const BEFORE_TRADE: &[u8; 8] = b"WARLRD05";
pub const BEFORE_SAGA: &[u8; 8] = b"WARLRD04";
pub const BEFORE_SKILLS: &[u8; 8] = b"WARLRD03";
pub const BEFORE_CRAFTS: &[u8; 8] = b"WARLRD02";
pub const BEFORE_WILDLIFE: &[u8; 8] = b"WARLRD01";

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
    let mut v = MAGIC.to_vec();
    v.extend(postcard::to_stdvec(s).map_err(|e| e.to_string())?);
    Ok(v)
}
pub fn decode(b: &[u8]) -> Result<Sim, String> {
    // Older saves have the same layout with the last parts missing: add those empty, then fill them.
    let missing = match b.get(..8) {
        Some(m) if m == MAGIC => 0,
        Some(m) if m == BEFORE_CHART => 1,
        Some(m) if m == BEFORE_SPOILS => 2,
        Some(m) if m == BEFORE_SHOPS => 3,
        Some(m) if m == BEFORE_BANDS => 4,
        Some(m) if m == BEFORE_WAR => 5,
        Some(m) if m == BEFORE_HASTE => 6,
        Some(m) if m == BEFORE_LORDS => 7,
        Some(m) if m == BEFORE_FOG => 8,
        Some(m) if m == BEFORE_TRADE => 9,
        Some(m) if m == BEFORE_SAGA => 10,
        Some(m) if m == BEFORE_SKILLS => 11,
        Some(m) if m == BEFORE_CRAFTS => 12,
        Some(m) if m == BEFORE_WILDLIFE => 13,
        _ => return Err("this save is from another version of the game".into()),
    };
    let mut v = b[8..].to_vec();
    if missing > 12 {
        v.extend(postcard::to_stdvec(&Wild::default()).map_err(|e| e.to_string())?);
    }
    if missing > 11 {
        v.extend(postcard::to_stdvec(&Craft::default()).map_err(|e| e.to_string())?);
    }
    if missing > 10 {
        v.push(0); // nobody has learned anything
    }
    if missing > 9 {
        v.extend(postcard::to_stdvec(&Saga::default()).map_err(|e| e.to_string())?);
    }
    if missing > 8 {
        v.extend(postcard::to_stdvec(&Market::default()).map_err(|e| e.to_string())?);
    }
    if missing > 7 {
        v.extend(postcard::to_stdvec(&Watch::default()).map_err(|e| e.to_string())?);
    }
    if missing > 6 {
        v.extend(postcard::to_stdvec(&alone()).map_err(|e| e.to_string())?);
    }
    if missing > 5 {
        v.extend(postcard::to_stdvec(&Toil::default()).map_err(|e| e.to_string())?);
    }
    if missing > 4 {
        v.extend(postcard::to_stdvec(&Fate::default()).map_err(|e| e.to_string())?);
    }
    if missing > 3 {
        v.extend(postcard::to_stdvec(&Band::default()).map_err(|e| e.to_string())?);
    }
    if missing > 2 {
        v.extend(postcard::to_stdvec(&Shops::default()).map_err(|e| e.to_string())?);
    }
    if missing > 1 {
        v.extend(postcard::to_stdvec(&Spoils::default()).map_err(|e| e.to_string())?);
    }
    if missing > 0 {
        v.extend(postcard::to_stdvec(&Chart::default()).map_err(|e| e.to_string())?);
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
    if missing > 0 {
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
