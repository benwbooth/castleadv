//! Item and monster definitions, loaded at runtime from `assets/items.txt` and
//! `assets/monsters.txt` (generated from CASTLE.EXE's DATA tables by
//! tools/gen_assets.py). The game reads these text files, not the binary — edit
//! them to mod the game.
//!
//! items.txt   : NAME | room | glyph | row | col | concealed | treasure | points
//! monsters.txt: NAME | room | glyph | row | col | strength  | blocker

#[derive(Clone, Debug)]
pub struct ItemDef {
    pub name: String,
    pub room: usize, // 1-based
    pub glyph: char,
    pub row: usize,
    pub col: usize,
    pub concealed: bool,
    pub treasure: bool,
    /// Score value when collected (decoded from CASTLE.EXE's endgame loops).
    pub points: i32,
}

#[derive(Clone, Debug)]
pub struct MonsterDef {
    pub name: String,
    pub room: usize, // 1-based; 0 = placed dynamically (FAIRY)
    pub glyph: char,
    pub row: usize,
    pub col: usize,
    pub strength: i32,
    pub blocker: bool,
}

/// Split a data line into trimmed `|`-delimited fields, or None if it's a
/// comment / blank line.
fn fields(line: &str) -> Option<Vec<&str>> {
    let l = line.trim();
    if l.is_empty() || l.starts_with('#') {
        return None;
    }
    Some(l.split('|').map(str::trim).collect())
}

fn glyph_of(field: &str) -> char {
    field.chars().next().unwrap_or('?')
}

/// Object coordinates in the data are 1-based (the game's play area is rows
/// 1..18, cols 1..24); convert to a 0-based grid index. Concealed items store
/// 0 (no position) — keep it 0.
fn coord(field: &str) -> usize {
    field.parse::<usize>().unwrap_or(0).saturating_sub(1)
}

pub fn load_items(text: &str) -> Vec<ItemDef> {
    let mut items = Vec::new();
    for line in text.lines() {
        let Some(f) = fields(line) else { continue };
        if f.len() < 7 {
            continue;
        }
        items.push(ItemDef {
            name: f[0].to_string(),
            room: f[1].parse().unwrap_or(1),
            glyph: glyph_of(f[2]),
            row: coord(f[3]),
            col: coord(f[4]),
            concealed: f[5] != "0",
            treasure: f[6] != "0",
            points: f.get(7).and_then(|s| s.parse().ok()).unwrap_or(0),
        });
    }
    items
}

pub fn load_monsters(text: &str) -> Vec<MonsterDef> {
    let mut mons = Vec::new();
    for line in text.lines() {
        let Some(f) = fields(line) else { continue };
        if f.len() < 7 {
            continue;
        }
        mons.push(MonsterDef {
            name: f[0].to_string(),
            room: f[1].parse().unwrap_or(0),
            glyph: glyph_of(f[2]),
            row: coord(f[3]),
            col: coord(f[4]),
            strength: f[5].parse().unwrap_or(1),
            blocker: f[6] != "0",
        });
    }
    mons
}

#[cfg(test)]
mod tests {
    use super::*;

    const ITEMS_TXT: &str = include_str!("../assets/items.txt");
    const MONSTERS_TXT: &str = include_str!("../assets/monsters.txt");

    #[test]
    fn loads_tables() {
        let items = load_items(ITEMS_TXT);
        let mons = load_monsters(MONSTERS_TXT);
        assert_eq!(items.len(), 22);
        assert_eq!(mons.len(), 10);
        assert!(items.iter().filter(|i| i.treasure).count() >= 12);
        assert!(items.iter().all(|i| (1..=83).contains(&i.room)));
    }
}
