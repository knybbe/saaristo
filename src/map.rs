//! Archipelago data types, island sizes, coastline outlines, and map validation.

use std::collections::VecDeque;

/// Pre-rasterised character set allowed on the canvas.
pub const VALID_GLYPHS: &str = " !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~äöåÄÖÅ·–−×…‹›";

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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DefenceBonus {
    None,
    RockyShore,
    Fortified,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[repr(u8)]
pub enum IslandSize {
    Skerry = 0,
    Small = 1,
    Medium = 2,
    Large = 3,
}

impl IslandSize {
    #[allow(dead_code)]
    pub const ALL: [IslandSize; 4] = [
        IslandSize::Skerry,
        IslandSize::Small,
        IslandSize::Medium,
        IslandSize::Large,
    ];

    pub fn name(self) -> &'static str {
        match self {
            IslandSize::Skerry => "Skerry",
            IslandSize::Small => "Small",
            IslandSize::Medium => "Medium",
            IslandSize::Large => "Large",
        }
    }

    pub fn production(self) -> i32 {
        match self {
            IslandSize::Skerry => 1,
            IslandSize::Small => 1,
            IslandSize::Medium => 2,
            IslandSize::Large => 3,
        }
    }

    pub fn capacity(self) -> i32 {
        match self {
            IslandSize::Skerry => 4,
            IslandSize::Small => 6,
            IslandSize::Medium => 9,
            IslandSize::Large => 12,
        }
    }

    pub fn island_value(self) -> i32 {
        match self {
            IslandSize::Skerry => 20,
            IslandSize::Small => 40,
            IslandSize::Medium => 70,
            IslandSize::Large => 110,
        }
    }

    pub fn neutral_garrison(self) -> i32 {
        match self {
            IslandSize::Skerry => 1,
            IslandSize::Small => 1,
            IslandSize::Medium => 2,
            IslandSize::Large => 4,
        }
    }

    pub fn defence(self) -> DefenceBonus {
        match self {
            IslandSize::Skerry => DefenceBonus::RockyShore,
            IslandSize::Small => DefenceBonus::None,
            IslandSize::Medium => DefenceBonus::None,
            IslandSize::Large => DefenceBonus::Fortified,
        }
    }

    pub fn visual_scale(self) -> f32 {
        match self {
            IslandSize::Skerry => 0.55,
            IslandSize::Small => 0.80,
            IslandSize::Medium => 1.00,
            IslandSize::Large => 1.40,
        }
    }

    pub fn vertex_count(self) -> usize {
        match self {
            IslandSize::Skerry => 14,
            IslandSize::Small => 22,
            IslandSize::Medium => 30,
            IslandSize::Large => 40,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct IslandDef {
    pub id: usize,
    pub name: String,
    pub short: String,
    pub u: f32,
    pub v: f32,
    pub size: IslandSize,
    pub good: Good,
    pub shape_seed: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum MapId {
    Turku,
    Aland,
    HelsinkiPorvoo,
    Kvarken,
    Porvoo,
    Pettu,
    Random(u32),
}

impl MapId {
    pub fn key(self) -> &'static str {
        match self {
            MapId::Turku => "turku",
            MapId::Aland => "aland",
            MapId::HelsinkiPorvoo => "helsinki",
            MapId::Kvarken => "kvarken",
            MapId::Porvoo => "porvoo",
            MapId::Pettu => "pettu",
            MapId::Random(_) => "random",
        }
    }

    pub fn display(self) -> &'static str {
        match self {
            MapId::Turku => "Turku archipelago",
            MapId::Aland => "Åland",
            MapId::HelsinkiPorvoo => "Helsinki",
            MapId::Kvarken => "Kvarken",
            MapId::Porvoo => "Porvoo",
            MapId::Pettu => "Pettu",
            MapId::Random(_) => "Random",
        }
    }

    pub fn from_key(key: &str, random_seed: u32) -> Option<MapId> {
        if key.eq_ignore_ascii_case("turku") {
            Some(MapId::Turku)
        } else if key.eq_ignore_ascii_case("aland") {
            Some(MapId::Aland)
        } else if key.eq_ignore_ascii_case("helsinki") {
            Some(MapId::HelsinkiPorvoo)
        } else if key.eq_ignore_ascii_case("kvarken") {
            Some(MapId::Kvarken)
        } else if key.eq_ignore_ascii_case("porvoo") {
            Some(MapId::Porvoo)
        } else if key.eq_ignore_ascii_case("pettu") {
            Some(MapId::Pettu)
        } else if key.eq_ignore_ascii_case("random") {
            Some(MapId::Random(random_seed))
        } else {
            None
        }
    }

    pub fn seed(self) -> u32 {
        match self {
            MapId::Random(s) => s,
            _ => 0,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct MapDef {
    pub id: MapId,
    pub islands: Vec<IslandDef>,
    pub lanes: Vec<(usize, usize)>,
    pub starts: [(usize, usize); 4],
    adj: Vec<Vec<usize>>,
}

impl MapDef {
    pub fn new(
        id: MapId,
        islands: Vec<IslandDef>,
        lanes: Vec<(usize, usize)>,
        starts: [(usize, usize); 4],
    ) -> Self {
        let mut adj = vec![Vec::new(); islands.len()];
        let mut clean_lanes = Vec::with_capacity(lanes.len());
        for &(a, b) in &lanes {
            if a < islands.len() && b < islands.len() && a != b && !adj[a].contains(&b) {
                adj[a].push(b);
                adj[b].push(a);
                clean_lanes.push((a, b));
            }
        }
        MapDef {
            id,
            islands,
            lanes: clean_lanes,
            starts,
            adj,
        }
    }

    pub fn len(&self) -> usize {
        self.islands.len()
    }

    #[allow(dead_code)]
    pub fn is_empty(&self) -> bool {
        self.islands.is_empty()
    }

    pub fn are_adjacent(&self, a: usize, b: usize) -> bool {
        a < self.adj.len() && self.adj[a].contains(&b)
    }

    pub fn neighbors(&self, id: usize) -> &[usize] {
        self.adj.get(id).map(|v| v.as_slice()).unwrap_or(&[])
    }

    pub fn domination_target(&self) -> usize {
        (self.len() * 7).div_ceil(10)
    }

    pub fn validate(&self) -> Result<(), String> {
        let n = self.len();
        // (a) n in 12..=22
        if !(12..=22).contains(&n) {
            return Err(format!("island count {n} outside 12..=22"));
        }
        for (i, isl) in self.islands.iter().enumerate() {
            if isl.id != i {
                return Err(format!("island id mismatch at {i}: {}", isl.id));
            }
            if !(0.04..=0.96).contains(&isl.u) || !(0.04..=0.96).contains(&isl.v) {
                return Err(format!("island {} out of normalized bounds: ({}, {})", isl.name, isl.u, isl.v));
            }
        }

        // (b) no two lanes properly intersect (shared endpoints allowed)
        for i in 0..self.lanes.len() {
            let (a0, a1) = self.lanes[i];
            if a0 >= n || a1 >= n || a0 == a1 {
                return Err(format!("invalid lane ({a0}, {a1})"));
            }
            for j in (i + 1)..self.lanes.len() {
                let (b0, b1) = self.lanes[j];
                if (a0 == b0 && a1 == b1) || (a0 == b1 && a1 == b0) {
                    return Err(format!("duplicate lane ({a0}, {a1})"));
                }
                if a0 == b0 || a0 == b1 || a1 == b0 || a1 == b1 {
                    continue;
                }
                let pa0 = (self.islands[a0].u, self.islands[a0].v);
                let pa1 = (self.islands[a1].u, self.islands[a1].v);
                let pb0 = (self.islands[b0].u, self.islands[b0].v);
                let pb1 = (self.islands[b1].u, self.islands[b1].v);
                if segments_intersect(pa0, pa1, pb0, pb1) {
                    return Err(format!("lanes ({a0},{a1}) and ({b0},{b1}) cross"));
                }
            }
        }

        // (c) graph connected
        let mut seen = vec![false; n];
        let mut q = VecDeque::new();
        seen[0] = true;
        q.push_back(0);
        while let Some(u) = q.pop_front() {
            for &v in self.neighbors(u) {
                if !seen[v] {
                    seen[v] = true;
                    q.push_back(v);
                }
            }
        }
        if seen.iter().any(|&s| !s) {
            return Err("map graph is disconnected".into());
        }

        // (d) min degree >= 2, max degree <= 6
        for i in 0..n {
            let deg = self.neighbors(i).len();
            if !(2..=6).contains(&deg) {
                return Err(format!("island {} ({}) has degree {deg}", i, self.islands[i].name));
            }
        }

        // (e) every lane's distance to every non-endpoint island centre >= 0.05
        for &(a, b) in &self.lanes {
            let pa = (self.islands[a].u, self.islands[a].v);
            let pb = (self.islands[b].u, self.islands[b].v);
            for (k, isl) in self.islands.iter().enumerate() {
                if k == a || k == b {
                    continue;
                }
                let d = point_segment_dist((isl.u, isl.v), pa, pb);
                if d < 0.0499 {
                    return Err(format!(
                        "lane ({a},{b}) passes too close ({d:.4}) to island {k} ({})",
                        isl.name
                    ));
                }
            }
        }

        // (f) island centres pairwise >= 0.45 / sqrt(n)
        let min_pair = 0.45 / (n as f32).sqrt();
        for i in 0..n {
            for j in (i + 1)..n {
                let dx = self.islands[i].u - self.islands[j].u;
                let dy = self.islands[i].v - self.islands[j].v;
                let d = (dx * dx + dy * dy).sqrt();
                if d + 1e-4 < min_pair {
                    return Err(format!("islands {i} and {j} too close: {d:.4} < {min_pair:.4}"));
                }
            }
        }

        // (g) & (h) start pairs valid & 8 start islands distinct
        let mut used_starts = Vec::with_capacity(8);
        for (seat, &(main_id, out_id)) in self.starts.iter().enumerate() {
            if main_id >= n || out_id >= n {
                return Err(format!("seat {seat} start out of bounds"));
            }
            if !self.are_adjacent(main_id, out_id) {
                return Err(format!("seat {seat} starts ({main_id}, {out_id}) not adjacent"));
            }
            if self.islands[main_id].size != IslandSize::Medium {
                return Err(format!(
                    "seat {seat} main island {main_id} is {:?}, expected Medium",
                    self.islands[main_id].size
                ));
            }
            if !matches!(self.islands[out_id].size, IslandSize::Small | IslandSize::Skerry) {
                return Err(format!(
                    "seat {seat} outpost {out_id} is {:?}, expected Small or Skerry",
                    self.islands[out_id].size
                ));
            }
            if used_starts.contains(&main_id) || used_starts.contains(&out_id) || main_id == out_id {
                return Err(format!("duplicate start island in seat {seat}"));
            }
            used_starts.push(main_id);
            used_starts.push(out_id);
        }

        // (i) for fixed maps, no lane connects islands of different seats' start pairs
        if !matches!(self.id, MapId::Random(_)) {
            for s1 in 0..4 {
                for s2 in (s1 + 1)..4 {
                    for &a in &[self.starts[s1].0, self.starts[s1].1] {
                        for &b in &[self.starts[s2].0, self.starts[s2].1] {
                            if self.are_adjacent(a, b) {
                                return Err(format!(
                                    "fixed map has lane between seat {s1} island {a} and seat {s2} island {b}"
                                ));
                            }
                        }
                    }
                }
            }
        }

        // (j) start units (4 main, 2 outpost) and neutral garrisons <= capacity
        for &(main_id, out_id) in &self.starts {
            if 4 > self.islands[main_id].size.capacity() {
                return Err("start main exceeds capacity".into());
            }
            if 2 > self.islands[out_id].size.capacity() {
                return Err("start outpost exceeds capacity".into());
            }
        }
        for isl in &self.islands {
            if isl.size.neutral_garrison() > isl.size.capacity() {
                return Err(format!("neutral garrison exceeds capacity for {:?}", isl.size));
            }
        }

        // (k) all three goods present >= 3 times
        let mut gcounts = [0usize; 3];
        for isl in &self.islands {
            gcounts[isl.good.idx()] += 1;
        }
        for (gi, &cnt) in gcounts.iter().enumerate() {
            if cnt < 3 {
                return Err(format!("good {gi} appears only {cnt} times (< 3)"));
            }
        }

        // (l) names unique and every char in VALID_GLYPHS
        for i in 0..n {
            let name = &self.islands[i].name;
            let short = &self.islands[i].short;
            if name.is_empty() || short.is_empty() {
                return Err(format!("island {i} has empty name/short"));
            }
            if let Some(ch) = name.chars().chain(short.chars()).find(|&c| !VALID_GLYPHS.contains(c)) {
                return Err(format!("island {name} contains unsupported glyph '{ch}'"));
            }
            for other in self.islands.iter().skip(i + 1) {
                if other.name == *name {
                    return Err(format!("duplicate island name {name}"));
                }
            }
        }

        Ok(())
    }
}

/// Segment-segment intersection test (excluding shared endpoints handled by caller).
pub fn segments_intersect(a0: (f32, f32), a1: (f32, f32), b0: (f32, f32), b1: (f32, f32)) -> bool {
    fn orient(p: (f32, f32), q: (f32, f32), r: (f32, f32)) -> f32 {
        (q.0 - p.0) * (r.1 - p.1) - (q.1 - p.1) * (r.0 - p.0)
    }
    fn on_seg(p: (f32, f32), q: (f32, f32), r: (f32, f32)) -> bool {
        q.0 >= p.0.min(r.0) - 1e-6
            && q.0 <= p.0.max(r.0) + 1e-6
            && q.1 >= p.1.min(r.1) - 1e-6
            && q.1 <= p.1.max(r.1) + 1e-6
    }

    let o1 = orient(a0, a1, b0);
    let o2 = orient(a0, a1, b1);
    let o3 = orient(b0, b1, a0);
    let o4 = orient(b0, b1, a1);

    if ((o1 > 1e-6 && o2 < -1e-6) || (o1 < -1e-6 && o2 > 1e-6))
        && ((o3 > 1e-6 && o4 < -1e-6) || (o3 < -1e-6 && o4 > 1e-6))
    {
        return true;
    }
    if o1.abs() <= 1e-6 && on_seg(a0, b0, a1) {
        return true;
    }
    if o2.abs() <= 1e-6 && on_seg(a0, b1, a1) {
        return true;
    }
    if o3.abs() <= 1e-6 && on_seg(b0, a0, b1) {
        return true;
    }
    if o4.abs() <= 1e-6 && on_seg(b0, a1, b1) {
        return true;
    }
    false
}

/// Euclidean distance from point `p` to segment `a..b`.
pub fn point_segment_dist(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let vx = b.0 - a.0;
    let vy = b.1 - a.1;
    let wx = p.0 - a.0;
    let wy = p.1 - a.1;
    let len2 = vx * vx + vy * vy;
    let t = if len2 > 1e-9 {
        ((wx * vx + wy * vy) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let dx = p.0 - (a.0 + t * vx);
    let dy = p.1 - (a.1 + t * vy);
    (dx * dx + dy * dy).sqrt()
}

/// Deterministic star-shaped organic coastline polygon around the unit circle.
///
/// Vertex count: Skerry 14, Small 22, Medium 30, Large 40.
/// All vertices have polar radius `rho >= 0.55` at strictly increasing angles in `[0, TAU)`.
pub fn island_outline(seed: u32, size: IslandSize) -> Vec<(f32, f32)> {
    let k = size.vertex_count();
    let mut s = (seed as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xBF58_476D_1CE4_E5B9;
    let mut next_f = || -> f32 {
        s = s.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = s;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        ((z >> 40) as u32) as f32 / ((1u32 << 24) as f32)
    };

    let tau = std::f32::consts::TAU;
    let f1 = (2 + (next_f() * 2.0) as i32) as f32; // 2..=3
    let f2 = (4 + (next_f() * 3.0) as i32) as f32; // 4..=6
    let f3 = (9 + (next_f() * 5.0) as i32) as f32; // 9..=13
    let phi1 = next_f() * tau;
    let phi2 = next_f() * tau;
    let phi3 = next_f() * tau;

    // Glacial NW-SE ridge elongation (typical of the Finnish archipelago).
    let (elong, alpha) = match size {
        IslandSize::Large | IslandSize::Medium => {
            let e = 0.62 + next_f() * 0.26; // [0.62, 0.88]
            let a = std::f32::consts::FRAC_PI_4 + (next_f() - 0.5) * 0.87; // NW-SE +/- 25 deg
            (e, a)
        }
        _ => {
            let e = 0.76 + next_f() * 0.22; // [0.76, 0.98]
            let a = next_f() * tau;
            (e, a)
        }
    };
    let semi_a = 1.0 / elong.sqrt();
    let semi_b = elong.sqrt();

    let n_inlets = if size == IslandSize::Large {
        1 + (next_f() * 2.0) as usize // 1..=2 inlets
    } else {
        0
    };
    let inlet1 = next_f() * tau;
    let inlet2 = (inlet1 + std::f32::consts::PI * (0.65 + next_f() * 0.7)).rem_euclid(tau);

    let mut pts = Vec::with_capacity(k);
    for i in 0..k {
        let theta = (i as f32 / k as f32) * tau;
        let d = theta - alpha;
        let denom = (semi_b * d.cos()).hypot(semi_a * d.sin()).max(0.01);
        let r_ell = (semi_a * semi_b) / denom;

        let wave = 1.0
            + 0.16 * (f1 * theta + phi1).sin()
            + 0.09 * (f2 * theta + phi2).sin()
            + 0.05 * (f3 * theta + phi3).sin();

        let mut inlet_mul = 1.0f32;
        if n_inlets >= 1 {
            let da = wrapped_angle_diff(theta, inlet1);
            inlet_mul *= 1.0 - 0.35 * (-(da / 0.18).powi(2)).exp();
        }
        if n_inlets >= 2 {
            let da = wrapped_angle_diff(theta, inlet2);
            inlet_mul *= 1.0 - 0.32 * (-(da / 0.18).powi(2)).exp();
        }

        let rho = (r_ell * wave * inlet_mul).max(0.55);
        pts.push((rho * theta.cos(), rho * theta.sin()));
    }
    pts
}

fn wrapped_angle_diff(a: f32, b: f32) -> f32 {
    let mut d = (a - b).rem_euclid(std::f32::consts::TAU);
    if d > std::f32::consts::PI {
        d -= std::f32::consts::TAU;
    }
    d.abs()
}

/// Interpolate the star-polygon polar radius `rho` at arbitrary angle `theta` (radians).
pub fn outline_rho_at(outline: &[(f32, f32)], theta: f32) -> f32 {
    if outline.is_empty() {
        return 1.0;
    }
    let k = outline.len();
    let t = theta.rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU * (k as f32);
    let i0 = (t.floor() as usize) % k;
    let i1 = (i0 + 1) % k;
    let frac = t - t.floor();
    let r0 = outline[i0].0.hypot(outline[i0].1);
    let r1 = outline[i1].0.hypot(outline[i1].1);
    r0 + (r1 - r0) * frac
}
