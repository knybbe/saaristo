//! Stylized Finnish archipelago map: 16 islands connected by planar sea lanes.

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[repr(u8)]
pub enum Good {
    Tar = 0,
    Fish = 1,
    Timber = 2,
}

impl Good {
    pub const ALL: [Good; 3] = [Good::Tar, Good::Fish, Good::Timber];

    pub fn idx(self) -> usize {
        self as usize
    }

    pub fn from_idx(i: usize) -> Option<Good> {
        match i {
            0 => Some(Good::Tar),
            1 => Some(Good::Fish),
            2 => Some(Good::Timber),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Good::Tar => "Tar",
            Good::Fish => "Fish",
            Good::Timber => "Timber",
        }
    }

    pub fn base_price(self) -> i32 {
        match self {
            Good::Tar => 8,
            Good::Fish => 6,
            Good::Timber => 7,
        }
    }

    pub fn min_price(self) -> i32 {
        match self {
            Good::Tar => 3,
            Good::Fish => 2,
            Good::Timber => 3,
        }
    }

    pub fn max_price(self) -> i32 {
        match self {
            Good::Tar => 20,
            Good::Fish => 16,
            Good::Timber => 18,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct IslandDef {
    #[allow(dead_code)]
    pub id: usize,
    pub name: &'static str,
    /// Normalized map position in [0.0..1.0].
    pub u: f32,
    pub v: f32,
    /// 1 = skerry, 2 = island, 3 = main island. Determines production yield & wealth.
    pub size: u8,
    pub good: Good,
    /// Default neutral garrison if not assigned to a starting player.
    pub neutral_units: i32,
    /// Seed for deterministic stylized coastline polygon.
    pub shape_seed: u32,
}

pub const ISLAND_COUNT: usize = 16;

pub const ISLANDS: [IslandDef; ISLAND_COUNT] = [
    // Row 0 (North)
    IslandDef { id: 0,  name: "Iniö",      u: 0.14, v: 0.15, size: 2, good: Good::Timber, neutral_units: 2, shape_seed: 101 },
    IslandDef { id: 1,  name: "Kustavi",   u: 0.38, v: 0.12, size: 1, good: Good::Tar,    neutral_units: 1, shape_seed: 202 },
    IslandDef { id: 2,  name: "Velkua",    u: 0.63, v: 0.16, size: 2, good: Good::Fish,   neutral_units: 1, shape_seed: 303 },
    IslandDef { id: 3,  name: "Rymättylä", u: 0.86, v: 0.13, size: 1, good: Good::Fish,   neutral_units: 1, shape_seed: 404 },
    // Row 1 (North-Central)
    IslandDef { id: 4,  name: "Houtskär",  u: 0.13, v: 0.41, size: 2, good: Good::Tar,    neutral_units: 1, shape_seed: 505 },
    IslandDef { id: 5,  name: "Korpo",     u: 0.36, v: 0.39, size: 3, good: Good::Timber, neutral_units: 2, shape_seed: 606 },
    IslandDef { id: 6,  name: "Nauvo",     u: 0.62, v: 0.39, size: 3, good: Good::Tar,    neutral_units: 3, shape_seed: 707 },
    IslandDef { id: 7,  name: "Pargas",    u: 0.87, v: 0.37, size: 2, good: Good::Timber, neutral_units: 2, shape_seed: 808 },
    // Row 2 (South-Central)
    IslandDef { id: 8,  name: "Kökar",     u: 0.13, v: 0.66, size: 2, good: Good::Fish,   neutral_units: 2, shape_seed: 909 },
    IslandDef { id: 9,  name: "Nötö",      u: 0.37, v: 0.64, size: 2, good: Good::Fish,   neutral_units: 2, shape_seed: 1010 },
    IslandDef { id: 10, name: "Gullkrona", u: 0.63, v: 0.63, size: 2, good: Good::Timber, neutral_units: 2, shape_seed: 1111 },
    IslandDef { id: 11, name: "Kimito",    u: 0.87, v: 0.64, size: 2, good: Good::Tar,    neutral_units: 2, shape_seed: 1212 },
    // Row 3 (Outer South)
    IslandDef { id: 12, name: "Utö",       u: 0.17, v: 0.89, size: 1, good: Good::Tar,    neutral_units: 1, shape_seed: 1313 },
    IslandDef { id: 13, name: "Jurmo",     u: 0.41, v: 0.88, size: 2, good: Good::Fish,   neutral_units: 1, shape_seed: 1414 },
    IslandDef { id: 14, name: "Rosala",    u: 0.64, v: 0.87, size: 2, good: Good::Timber, neutral_units: 2, shape_seed: 1515 },
    IslandDef { id: 15, name: "Hiittinen", u: 0.86, v: 0.87, size: 1, good: Good::Fish,   neutral_units: 1, shape_seed: 1616 },
];

/// Planar undirected sea lanes connecting the 16 islands.
pub const SEA_LANES: &[(usize, usize)] = &[
    // Horizontal
    (0, 1), (1, 2), (2, 3),
    (4, 5), (5, 6), (6, 7),
    (8, 9), (9, 10), (10, 11),
    (12, 13), (13, 14), (14, 15),
    // Vertical
    (0, 4), (4, 8), (8, 12),
    (1, 5), (5, 9), (9, 13),
    (2, 6), (6, 10), (10, 14),
    (3, 7), (7, 11), (11, 15),
    // Non-crossing tactical diagonals
    (1, 4),
    (2, 7),
    (5, 10),
    (8, 13),
    (10, 15),
];

/// Starting islands per seat (up to 4 seats): (main_island, outpost_island).
pub const START_PAIRS: [(usize, usize); 4] = [
    (8, 12), // Seat 0 (Human): Kökar (Fish 2) + Utö (Tar 1)
    (7, 3),  // Seat 1 (AI 1):  Pargas (Timber 2) + Rymättylä (Fish 1)
    (0, 1),  // Seat 2 (AI 2):  Iniö (Timber 2) + Kustavi (Tar 1)
    (11, 15), // Seat 3 (AI 3): Kimito (Tar 2) + Hiittinen (Fish 1)
];

pub fn are_adjacent(a: usize, b: usize) -> bool {
    if a == b || a >= ISLAND_COUNT || b >= ISLAND_COUNT {
        return false;
    }
    SEA_LANES.iter().any(|&(x, y)| (x == a && y == b) || (x == b && y == a))
}

pub fn neighbors(id: usize) -> Vec<usize> {
    let mut out = Vec::new();
    for &(x, y) in SEA_LANES {
        if x == id {
            out.push(y);
        } else if y == id {
            out.push(x);
        }
    }
    out
}

/// Deterministic 8-point coastline offsets around unit circle for stylized island rendering.
pub fn island_outline(seed: u32) -> [(f32, f32); 8] {
    let mut pts = [(0.0f32, 0.0f32); 8];
    let mut s = seed.wrapping_mul(0x9E37_79B9) ^ 0x517C_C1B7;
    for (i, p) in pts.iter_mut().enumerate() {
        s = s.wrapping_mul(1664525).wrapping_add(1013904223);
        let jitter = ((s >> 16) & 0xFF) as f32 / 255.0;
        let angle = (i as f32 / 8.0) * std::f32::consts::TAU + (jitter - 0.5) * 0.18;
        let radius = 0.78 + jitter * 0.28;
        // Slightly wider horizontally like Baltic granite ridges.
        *p = (angle.cos() * radius * 1.12, angle.sin() * radius * 0.90);
    }
    pts
}
