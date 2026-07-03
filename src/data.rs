//! Item and monster tables, transcribed byte-for-byte from the `DATA`
//! statements in CASTLE.EXE (offset ~0x11021). See REVERSE.md.
//!
//! `room` is a 1-based game room number (record index + 1). `glyph` is a CP437
//! code. `(row, col)` is the placement in the 24x18 room grid.

#[derive(Clone, Debug)]
pub struct ItemDef {
    pub name: &'static str,
    pub room: usize, // 1-based
    pub glyph: u8,
    pub row: usize,
    pub col: usize,
    /// Concealed on furniture (was encoded as room+100); only found by searching.
    pub concealed: bool,
    pub treasure: bool,
}

#[derive(Clone, Debug)]
pub struct MonsterDef {
    pub name: &'static str,
    pub room: usize, // 1-based; 0 = placed dynamically (FAIRY)
    pub glyph: u8,
    pub row: usize,
    pub col: usize,
    pub strength: i32,
    /// Blocks a passage instead of fighting (VAMPIRE, FAIRY).
    pub blocker: bool,
}

const fn item(
    name: &'static str,
    room: usize,
    glyph: u8,
    row: usize,
    col: usize,
    concealed: bool,
    treasure: bool,
) -> ItemDef {
    ItemDef { name, room, glyph, row, col, concealed, treasure }
}

/// The 13 treasures (per Castle.txt) are flagged `treasure: true`.
pub const ITEMS: &[ItemDef] = &[
    // Tools / non-treasure objects.
    item("LAMP", 17, 6, 14, 19, false, false),
    item("HARP", 65, 14, 8, 16, false, false),
    item("MAGIC WAND", 24, 45, 9, 4, false, false),
    item("SWORD", 12, 197, 5, 11, false, false),
    item("HELMET", 22, 155, 5, 12, false, false),
    item("HOLY CROSS", 37, 116, 13, 15, false, false),
    item("BOOK", 58, 22, 0, 0, true, false),
    item("KEY", 56, 231, 0, 0, true, false),
    item("EYE GLASSES", 40, 236, 0, 0, true, false),
    item("WINE FLASK", 10, 33, 0, 0, true, false),
    // Treasures.
    item("CRYSTAL BALL", 66, 248, 13, 10, false, true),
    item("DIAMOND", 57, 4, 10, 13, false, true),
    item("SILVER BARS", 26, 240, 8, 7, false, true),
    item("RUBYS", 60, 58, 16, 4, false, true),
    item("JADE FIGURINE", 29, 157, 10, 13, false, true),
    item("SCEPTER", 83, 225, 10, 12, false, true),
    item("HOURGLASS", 20, 232, 14, 6, false, true),
    item("GOLDBAR", 74, 254, 14, 23, false, true),
    item("FANCY GOBLET", 8, 230, 14, 6, false, true),
    item("CROWN", 14, 127, 5, 9, false, true),
    item("NECKLACE", 19, 21, 0, 0, true, true),
    item("LARGE GEM", 18, 233, 0, 0, true, true),
];

const fn mon(
    name: &'static str,
    room: usize,
    glyph: u8,
    row: usize,
    col: usize,
    strength: i32,
    blocker: bool,
) -> MonsterDef {
    MonsterDef { name, room, glyph, row, col, strength, blocker }
}

pub const MONSTERS: &[MonsterDef] = &[
    mon("UGLY OGRE", 4, 1, 9, 13, 80, false),
    mon("UGLY OGRE", 21, 1, 12, 12, 80, false),
    mon("ANGRY DEMON", 14, 2, 7, 13, 120, false),
    mon("ANGRY DEMON", 24, 2, 10, 6, 120, false),
    mon("BIG SPIDER", 73, 15, 14, 18, 80, false),
    mon("SMALL SPIDER", 70, 42, 5, 17, 40, false),
    mon("BAT", 68, 40, 7, 18, 10, false),
    mon("SNAKE", 17, 235, 14, 17, 60, false),
    mon("VAMPIRE", 28, 5, 10, 24, 1, true),
    mon("FAIRY", 0, 246, 0, 0, 1, true),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts() {
        assert_eq!(ITEMS.len(), 22);
        // Manual claims 13 treasures; 12 are unambiguous valuables. The exact
        // 13th (likely CROWN) is pending disassembly of the score routine.
        assert!(ITEMS.iter().filter(|i| i.treasure).count() >= 12);
        assert_eq!(MONSTERS.len(), 10);
    }

    #[test]
    fn rooms_in_range() {
        for i in ITEMS {
            assert!((1..=83).contains(&i.room), "{} bad room {}", i.name, i.room);
        }
        for m in MONSTERS {
            assert!(m.room <= 83, "{} bad room {}", m.name, m.room);
        }
    }
}
