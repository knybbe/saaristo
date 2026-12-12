//! Map catalogue: 6 hand-crafted Finnish archipelago areas plus a deterministic random generator.

use std::collections::VecDeque;

use crate::map::{
    point_segment_dist, segments_intersect, Good, IslandDef, IslandSize, MapDef, MapId,
};
use crate::sim::Rng;

pub fn build_map(id: MapId) -> MapDef {
    match id {
        MapId::Turku => build_turku(),
        MapId::Aland => build_aland(),
        MapId::HelsinkiPorvoo => build_helsinki(),
        MapId::Kvarken => build_kvarken(),
        MapId::Porvoo => build_porvoo(),
        MapId::Pettu => build_pettu(),
        MapId::Random(seed) => random_map(seed),
    }
}

fn short_for(name: &str) -> String {
    match name {
        "Fasta Åland" => "Åland",
        "Stora Fjäderägg" => "Fjäderägg",
        "Sydostbrotten" => "Sydost",
        "Mickelsörarna" => "Mickelsör",
        "Molpehällorna" => "Molpe",
        "Södra Vallgrund" => "Vallgrund",
        "Suomenlinna" => "Linna",
        "Santahamina" => "Santa",
        "Kaunissaari" => "Kaunis",
        "Pirttisaari" => "Pirtti",
        "Katajaluoto" => "Katajal.",
        "Vartiosaari" => "Vartio",
        "Lauttasaari" => "Lautta",
        "Kuivasaari" => "Kuiva",
        "Vähä-Pellinki" => "Vähä-P.",
        "Suur-Pellinki" => "Suur-P.",
        "Tunnholmen" => "Tunnholm",
        "Björnholmen" => "Björnh.",
        "Bockholmen" => "Bockholm",
        "Baggholmen" => "Baggholm",
        "Grytholmen" => "Grytholm",
        "Björnholma" => "Björnh.",
        "Lammholmen" => "Lammholm",
        "Kråkholmen" => "Kråkholm",
        "Svartholmen" => "Svarth.",
        "Tallholmen" => "Tallholm",
        "Norrholmen" => "Norrholm",
        "Storholmen" => "Storholm",
        "Valsörarna" => "Valsör",
        "Signilskär" => "Signil",
        "Lumparland" => "Lumpar",
        "Hiittinen" => "Hiitti",
        "Gullkrona" => "Gullkr",
        "Rymättylä" => "Rymätt",
        "Holmögadd" => "Holmögd",
        "Fjärdgrund" => "Fjärdgr",
        other => other,
    }
    .to_string()
}

fn make_fixed_islands(
    map_index: u32,
    raw: &[(&str, f32, f32, IslandSize, Good)],
) -> Vec<IslandDef> {
    raw.iter()
        .enumerate()
        .map(|(i, &(name, u, v, size, good))| IslandDef {
            id: i,
            name: name.to_string(),
            short: short_for(name),
            u,
            v,
            size,
            good,
            shape_seed: 1000 * map_index + 101 * (i as u32 + 1),
        })
        .collect()
}

fn build_turku() -> MapDef {
    use Good::*;
    use IslandSize::*;
    let islands = make_fixed_islands(
        0,
        &[
            ("Iniö", 0.20, 0.12, Medium, Timber),
            ("Kustavi", 0.45, 0.08, Small, Tar),
            ("Velkua", 0.66, 0.20, Small, Tar),
            ("Rymättylä", 0.86, 0.14, Medium, Fish),
            ("Houtskär", 0.12, 0.38, Medium, Tar),
            ("Korpo", 0.34, 0.42, Large, Timber),
            ("Nauvo", 0.60, 0.40, Medium, Tar),
            ("Pargas", 0.86, 0.38, Large, Timber),
            ("Berghamn", 0.10, 0.62, Medium, Fish),
            ("Nötö", 0.40, 0.65, Small, Fish),
            ("Gullkrona", 0.62, 0.62, Small, Timber),
            ("Kimito", 0.86, 0.62, Large, Tar),
            ("Utö", 0.20, 0.90, Skerry, Tar),
            ("Jurmo", 0.40, 0.88, Skerry, Fish),
            ("Rosala", 0.64, 0.86, Small, Timber),
            ("Hiittinen", 0.86, 0.86, Medium, Fish),
        ],
    );
    let lanes = vec![
        (0, 1), (2, 3), (4, 5), (5, 6), (6, 7), (8, 9), (9, 10), (10, 11),
        (12, 13), (13, 14), (14, 15), (0, 4), (4, 8), (8, 12), (1, 5), (5, 9),
        (9, 13), (2, 6), (6, 10), (10, 14), (3, 7), (7, 11), (11, 15), (0, 5),
        (2, 7), (5, 10), (9, 12), (10, 15),
    ];
    let starts = [(8, 12), (3, 2), (0, 1), (15, 14)];
    MapDef::new(MapId::Turku, islands, lanes, starts)
}

fn build_aland() -> MapDef {
    use Good::*;
    use IslandSize::*;
    let islands = make_fixed_islands(
        1,
        &[
            ("Signilskär", 0.06, 0.42, Skerry, Tar),
            ("Eckerö", 0.16, 0.26, Medium, Fish),
            ("Fasta Åland", 0.32, 0.38, Large, Timber),
            ("Simskäla", 0.48, 0.10, Skerry, Fish),
            ("Vårdö", 0.52, 0.28, Small, Tar),
            ("Lumparland", 0.50, 0.50, Small, Timber),
            ("Lemland", 0.32, 0.64, Medium, Tar),
            ("Lågskär", 0.20, 0.88, Skerry, Fish),
            ("Föglö", 0.58, 0.70, Medium, Fish),
            ("Sottunga", 0.72, 0.56, Small, Tar),
            ("Kökar", 0.74, 0.88, Medium, Fish),
            ("Kumlinge", 0.70, 0.34, Medium, Timber),
            ("Seglinge", 0.66, 0.12, Skerry, Tar),
            ("Enklinge", 0.84, 0.24, Skerry, Fish),
            ("Brändö", 0.90, 0.08, Medium, Timber),
            ("Lappo", 0.92, 0.42, Small, Fish),
            ("Husö", 0.90, 0.66, Small, Timber),
            ("Rödhamn", 0.44, 0.86, Skerry, Tar),
        ],
    );
    let lanes = vec![
        (0, 1), (0, 2), (1, 2), (2, 3), (2, 4), (2, 5), (2, 6), (6, 7),
        (5, 6), (6, 17), (7, 17), (5, 8), (4, 5), (3, 4), (3, 12), (4, 11),
        (11, 12), (12, 14), (12, 13), (13, 14), (11, 13), (13, 15), (11, 15), (9, 11),
        (5, 9), (8, 9), (8, 17), (8, 10), (10, 17), (9, 16), (10, 16), (15, 16),
        (5, 11),
    ];
    let starts = [(6, 7), (14, 13), (1, 0), (10, 16)];
    MapDef::new(MapId::Aland, islands, lanes, starts)
}

fn build_helsinki() -> MapDef {
    use Good::*;
    use IslandSize::*;
    let islands = make_fixed_islands(
        2,
        &[
            ("Harmaja", 0.08, 0.80, Skerry, Fish),
            ("Suomenlinna", 0.16, 0.56, Medium, Tar),
            ("Vallisaari", 0.28, 0.72, Small, Timber),
            ("Santahamina", 0.36, 0.48, Medium, Timber),
            ("Laajasalo", 0.28, 0.20, Large, Tar),
            ("Isosaari", 0.42, 0.88, Small, Tar),
            ("Villinki", 0.50, 0.30, Small, Fish),
            ("Kaunissaari", 0.58, 0.64, Medium, Fish),
            ("Kulosaari", 0.64, 0.14, Medium, Timber),
            ("Katajaluoto", 0.68, 0.88, Skerry, Tar),
            ("Vartiosaari", 0.76, 0.46, Small, Timber),
            ("Lauttasaari", 0.88, 0.22, Large, Fish),
            ("Melkki", 0.90, 0.62, Medium, Tar),
            ("Kuivasaari", 0.92, 0.88, Skerry, Fish),
        ],
    );
    let lanes = vec![
        (0, 1), (0, 2), (1, 2), (1, 3), (1, 4), (2, 3), (2, 5), (3, 4),
        (3, 6), (4, 6), (3, 7), (2, 7), (5, 7), (6, 8), (7, 9), (5, 9),
        (7, 10), (6, 10), (8, 10), (8, 11), (10, 11), (10, 12), (11, 12), (12, 13),
        (9, 13), (4, 8),
    ];
    let starts = [(1, 0), (12, 13), (8, 6), (7, 5)];
    MapDef::new(MapId::HelsinkiPorvoo, islands, lanes, starts)
}

fn build_kvarken() -> MapDef {
    use Good::*;
    use IslandSize::*;
    let islands = make_fixed_islands(
        3,
        &[
            ("Holmögadd", 0.06, 0.74, Skerry, Fish),
            ("Holmön", 0.14, 0.48, Medium, Timber),
            ("Ängesön", 0.10, 0.20, Small, Tar),
            ("Stora Fjäderägg", 0.26, 0.30, Skerry, Fish),
            ("Sydostbrotten", 0.30, 0.62, Skerry, Tar),
            ("Fjärdgrund", 0.26, 0.88, Skerry, Fish),
            ("Norrskär", 0.42, 0.10, Skerry, Fish),
            ("Valsörarna", 0.44, 0.42, Small, Fish),
            ("Rönnskär", 0.46, 0.74, Medium, Timber),
            ("Mickelsörarna", 0.58, 0.24, Small, Tar),
            ("Molpehällorna", 0.60, 0.56, Skerry, Timber),
            ("Bredskär", 0.62, 0.90, Skerry, Tar),
            ("Björkö", 0.72, 0.40, Medium, Fish),
            ("Södra Vallgrund", 0.74, 0.70, Medium, Timber),
            ("Köklot", 0.74, 0.12, Small, Fish),
            ("Replot", 0.90, 0.48, Large, Tar),
            ("Bergö", 0.84, 0.90, Medium, Fish),
            ("Panike", 0.92, 0.28, Small, Timber),
            ("Österö", 0.94, 0.70, Small, Tar),
            ("Maxmo", 0.92, 0.08, Medium, Timber),
        ],
    );
    let lanes = vec![
        (0, 1), (0, 4), (0, 5), (1, 2), (1, 3), (1, 4), (2, 3), (2, 6),
        (3, 6), (3, 7), (3, 4), (4, 7), (4, 5), (5, 8), (6, 7), (6, 9),
        (7, 9), (7, 10), (7, 8), (8, 10), (8, 11), (5, 11), (9, 14), (9, 12),
        (9, 10), (10, 12), (10, 13), (11, 13), (12, 14), (12, 15), (12, 13), (13, 15),
        (13, 16), (14, 19), (14, 17), (12, 17), (17, 19), (15, 17), (15, 18), (13, 18),
        (16, 18),
    ];
    let starts = [(1, 4), (19, 14), (16, 18), (8, 11)];
    MapDef::new(MapId::Kvarken, islands, lanes, starts)
}

fn build_porvoo() -> MapDef {
    use Good::*;
    use IslandSize::*;
    let islands = make_fixed_islands(
        5,
        &[
            ("Emäsalo", 0.10, 0.20, Large, Timber),
            ("Kråkö", 0.30, 0.08, Large, Tar),
            ("Sarvisalo", 0.78, 0.10, Large, Timber),
            ("Onas", 0.08, 0.52, Medium, Fish),
            ("Vessöö", 0.40, 0.26, Medium, Tar),
            ("Tirmo", 0.64, 0.30, Small, Fish),
            ("Vähä-Pellinki", 0.86, 0.40, Large, Tar),
            ("Suur-Pellinki", 0.50, 0.52, Large, Timber),
            ("Tunnholmen", 0.22, 0.72, Small, Fish),
            ("Söderskär", 0.40, 0.88, Skerry, Tar),
            ("Lökön", 0.72, 0.58, Medium, Timber),
            ("Granön", 0.90, 0.26, Medium, Fish),
            ("Björnholmen", 0.64, 0.66, Skerry, Fish),
            ("Bockholmen", 0.86, 0.80, Skerry, Tar),
            ("Baggholmen", 0.62, 0.86, Skerry, Timber),
            ("Kivisaari", 0.30, 0.46, Small, Tar),
        ],
    );
    let lanes = vec![
        (0, 1), (0, 3), (0, 4), (0, 15), (1, 4), (2, 5), (2, 11), (3, 8),
        (4, 7), (4, 15), (5, 6), (5, 7), (5, 11), (6, 10), (6, 11), (6, 13),
        (7, 10), (7, 12), (7, 15), (8, 9), (9, 12), (9, 14), (10, 12), (10, 13),
        (12, 13), (12, 14), (13, 14),
    ];
    let starts = [(3, 8), (4, 15), (10, 12), (11, 5)];
    MapDef::new(MapId::Porvoo, islands, lanes, starts)
}

fn build_pettu() -> MapDef {
    use Good::*;
    use IslandSize::*;
    let islands = make_fixed_islands(
        6,
        &[
            ("Pettu", 0.62, 0.50, Large, Timber),
            ("Ulkoluoto", 0.50, 0.22, Medium, Tar),
            ("Siksalo", 0.36, 0.46, Medium, Fish),
            ("Ramsö", 0.10, 0.30, Medium, Timber),
            ("Grytholmen", 0.22, 0.36, Small, Tar),
            ("Träskö", 0.12, 0.10, Small, Fish),
            ("Niksaari", 0.30, 0.06, Small, Timber),
            ("Björnholma", 0.54, 0.08, Small, Fish),
            ("Vähämaa", 0.40, 0.16, Skerry, Tar),
            ("Storön", 0.90, 0.88, Medium, Fish),
            ("Lammholmen", 0.78, 0.80, Skerry, Tar),
            ("Kråkholmen", 0.80, 0.62, Skerry, Timber),
            ("Svartholmen", 0.46, 0.64, Small, Fish),
            ("Tallholmen", 0.68, 0.88, Small, Tar),
            ("Norrholmen", 0.46, 0.80, Skerry, Timber),
            ("Storholmen", 0.40, 0.28, Skerry, Fish),
        ],
    );
    let lanes = vec![
        (0, 11), (0, 12), (1, 7), (1, 8), (1, 15), (2, 4), (2, 12), (2, 15),
        (3, 4), (3, 5), (4, 15), (5, 6), (6, 8), (7, 8), (8, 15), (9, 10),
        (9, 13), (10, 11), (10, 13), (12, 14), (13, 14),
    ];
    let starts = [(1, 8), (2, 12), (3, 5), (9, 10)];
    MapDef::new(MapId::Pettu, islands, lanes, starts)
}

const RANDOM_NAMES: [&str; 40] = [
    "Airisto",
    "Askö",
    "Bjärnö",
    "Brunskär",
    "Dalsbruk",
    "Fiskö",
    "Granholm",
    "Hanka",
    "Högsåra",
    "Innamo",
    "Kasnäs",
    "Keistiö",
    "Kirjais",
    "Lillmälö",
    "Mossala",
    "Norrskata",
    "Pensar",
    "Sandö",
    "Själö",
    "Stenskär",
    "Storön",
    "Sorpo",
    "Taalintehdas",
    "Trunsö",
    "Vänö",
    "Ytterö",
    "Örö",
    "Hellsö",
    "Ängsö",
    "Lökholm",
    "Kuggö",
    "Jungfruskär",
    "Holma",
    "Saverkeit",
    "Heisala",
    "Ahvensaari",
    "Kaitainen",
    "Lövö",
    "Pähkinäinen",
    "Rönnö",
];

fn shuffle<T>(slice: &mut [T], rng: &mut Rng) {
    for i in (1..slice.len()).rev() {
        let j = (rng.next_u64() as usize) % (i + 1);
        slice.swap(i, j);
    }
}

fn rand_f32(rng: &mut Rng, lo: f32, hi: f32) -> f32 {
    let f = ((rng.next_u64() >> 40) as u32) as f32 / ((1u32 << 24) as f32);
    lo + f * (hi - lo)
}

/// Seeded planar random map generator (`12..=22` islands).
pub fn random_map(seed: u32) -> MapDef {
    let mut rng = Rng::new((seed as u64) ^ 0xA5A5_5A5A);
    let n = 12 + (rng.next_u64() % 11) as usize;

    // Retry layout loop if an extreme point config cannot give every island degree >= 2 with 0.05 clearance.
    for _layout_try in 0..16 {
        if let Some(map) = try_generate_random(seed, n, &mut rng) {
            return map;
        }
    }
    unreachable!("random_map failed to find planar degree>=2 layout")
}

fn try_generate_random(seed: u32, n: usize, rng: &mut Rng) -> Option<MapDef> {
    // 1. Dart-throwing Poisson disk in [0.07, 0.93]^2
    let mut d = 0.62 / (n as f32).sqrt();
    let mut pts: Vec<(f32, f32)> = Vec::with_capacity(n);
    for restart in 0..=4 {
        pts.clear();
        let tries_per_isl = if restart == 4 { 300 } else { 60 };
        for _ in 0..n {
            let mut placed = false;
            for _ in 0..tries_per_isl {
                let u = rand_f32(rng, 0.07, 0.93);
                let v = rand_f32(rng, 0.07, 0.93);
                if pts.iter().all(|&(pu, pv)| (u - pu).hypot(v - pv) >= d) {
                    pts.push((u, v));
                    placed = true;
                    break;
                }
            }
            if !placed {
                break;
            }
        }
        if pts.len() == n {
            break;
        }
        d *= 0.95;
    }
    if pts.len() != n {
        return None;
    }

    // 2. Lanes: Kruskal Euclidean MST + planar clearance edges
    let mut all_edges: Vec<(usize, usize, f32)> = Vec::with_capacity(n * (n - 1) / 2);
    for i in 0..n {
        for j in (i + 1)..n {
            let len = (pts[i].0 - pts[j].0).hypot(pts[i].1 - pts[j].1);
            all_edges.push((i, j, len));
        }
    }
    all_edges.sort_by(|a, b| a.2.partial_cmp(&b.2).unwrap());

    let edge_valid = |a: usize, b: usize, lanes: &[(usize, usize)]| -> bool {
        let pa = pts[a];
        let pb = pts[b];
        for (k, &pk) in pts.iter().enumerate() {
            if k != a && k != b && point_segment_dist(pk, pa, pb) < 0.0505 {
                return false;
            }
        }
        for &(x, y) in lanes {
            if (x == a && y == b) || (x == b && y == a) {
                return false;
            }
            if x == a || x == b || y == a || y == b {
                continue;
            }
            if segments_intersect(pa, pb, pts[x], pts[y]) {
                return false;
            }
        }
        true
    };

    let mut parent: Vec<usize> = (0..n).collect();
    fn find(p: &mut [usize], x: usize) -> usize {
        let mut r = x;
        while p[r] != r {
            r = p[r];
        }
        let mut c = x;
        while p[c] != r {
            let nxt = p[c];
            p[c] = r;
            c = nxt;
        }
        r
    }

    let mut lanes: Vec<(usize, usize)> = Vec::new();
    let mut deg = vec![0usize; n];
    let mut mst_lens: Vec<f32> = Vec::with_capacity(n - 1);

    for &(a, b, len) in &all_edges {
        let ra = find(&mut parent, a);
        let rb = find(&mut parent, b);
        if ra != rb && deg[a] < 5 && deg[b] < 5 && edge_valid(a, b, &lanes) {
            parent[ra] = rb;
            lanes.push((a, b));
            deg[a] += 1;
            deg[b] += 1;
            mst_lens.push(len);
            if mst_lens.len() == n - 1 {
                break;
            }
        }
    }
    if mst_lens.len() != n - 1 {
        return None;
    }

    mst_lens.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let median_mst = mst_lens[mst_lens.len() / 2];

    // Pass 1: len <= 1.7 * median(MST), both degrees < 5
    for &(a, b, len) in &all_edges {
        if len > 1.7 * median_mst {
            break;
        }
        if deg[a] < 5 && deg[b] < 5 && edge_valid(a, b, &lanes) {
            lanes.push((a, b));
            deg[a] += 1;
            deg[b] += 1;
        }
    }

    // Pass 2: len <= 2.2 * median(MST) until every island has degree >= 2 (degrees < 5)
    for &(a, b, len) in &all_edges {
        if deg.iter().all(|&d| d >= 2) {
            break;
        }
        if len > 2.2 * median_mst {
            break;
        }
        if (deg[a] < 2 || deg[b] < 2) && deg[a] < 5 && deg[b] < 5 && edge_valid(a, b, &lanes) {
            lanes.push((a, b));
            deg[a] += 1;
            deg[b] += 1;
        }
    }

    // Pass 3: rescue any remaining degree < 2 island allowing neighbor degree < 6
    for &(a, b, _len) in &all_edges {
        if deg.iter().all(|&d| d >= 2) {
            break;
        }
        if (deg[a] < 2 || deg[b] < 2) && deg[a] < 6 && deg[b] < 6 && edge_valid(a, b, &lanes) {
            lanes.push((a, b));
            deg[a] += 1;
            deg[b] += 1;
        }
    }
    if deg.iter().any(|&d| d < 2) {
        return None;
    }

    let mut adj = vec![Vec::new(); n];
    for &(a, b) in &lanes {
        adj[a].push(b);
        adj[b].push(a);
    }

    // 3. Sizes: ~25% Skerry, 30% Small, 30% Medium, 15% Large, >= 1 Large (use >= 2 so outpost conversion never removes the last Large), >= 4 Medium (use >= 5 on n>=14)
    let n_large = ((n as f32 * 0.15).round() as usize).max(2);
    let n_med = ((n as f32 * 0.30).round() as usize).max(if n >= 14 { 5 } else { 4 });
    let rem = n - n_large - n_med;
    let n_small = ((n as f32 * 0.30).round() as usize).min(rem);
    let n_skerry = rem - n_small;

    let mut sizes = Vec::with_capacity(n);
    sizes.extend(std::iter::repeat_n(IslandSize::Large, n_large));
    sizes.extend(std::iter::repeat_n(IslandSize::Medium, n_med));
    sizes.extend(std::iter::repeat_n(IslandSize::Small, n_small));
    sizes.extend(std::iter::repeat_n(IslandSize::Skerry, n_skerry));
    shuffle(&mut sizes, rng);

    // 4. Goods: round-robin Tar, Fish, Timber over a shuffled order
    let mut order: Vec<usize> = (0..n).collect();
    shuffle(&mut order, rng);
    let mut goods = vec![Good::Tar; n];
    for (k, &isl_idx) in order.iter().enumerate() {
        goods[isl_idx] = Good::ALL[k % 3];
    }

    // 5. Starts: 4 seats, (main=Medium, outpost=adjacent Small/Skerry), 8 distinct islands
    let bfs_dists = |sources: &[usize]| -> Vec<u8> {
        let mut dist = vec![u8::MAX; n];
        let mut q = VecDeque::new();
        for &s in sources {
            dist[s] = 0;
            q.push_back(s);
        }
        while let Some(u) = q.pop_front() {
            let du = dist[u];
            for &v in &adj[u] {
                if dist[v] == u8::MAX {
                    dist[v] = du.saturating_add(1);
                    q.push_back(v);
                }
            }
        }
        dist
    };

    let mut starts = [(0usize, 0usize); 4];
    let mut used = vec![false; n];

    for (seat, start_slot) in starts.iter_mut().enumerate() {
        let seats_left_after = 3 - seat;
        let used_list: Vec<usize> = (0..n).filter(|&i| used[i]).collect();
        let dists = if used_list.is_empty() {
            vec![10u8; n]
        } else {
            bfs_dists(&used_list)
        };

        // Pick main Medium island with >= 1 unused neighbor (without starving remaining seats of Medium islands).
        let total_unused_meds = (0..n)
            .filter(|&i| !used[i] && sizes[i] == IslandSize::Medium)
            .count();

        let mut best_main: Option<usize> = None;
        for i in 0..n {
            if used[i] || sizes[i] != IslandSize::Medium {
                continue;
            }
            let has_valid_nb = adj[i].iter().any(|&nb| {
                if used[nb] {
                    return false;
                }
                if sizes[nb] == IslandSize::Medium && total_unused_meds <= seats_left_after + 1 {
                    return false;
                }
                true
            });
            if !has_valid_nb {
                continue;
            }
            let better = match best_main {
                None => true,
                Some(prev) => {
                    if seat == 0 {
                        (pts[i].1 - pts[i].0) > (pts[prev].1 - pts[prev].0)
                    } else {
                        (dists[i], ((pts[i].1 - pts[i].0) * 1000.0) as i32)
                            > (dists[prev], ((pts[prev].1 - pts[prev].0) * 1000.0) as i32)
                    }
                }
            };
            if better {
                best_main = Some(i);
            }
        }
        let main_id = best_main?;
        used[main_id] = true;

        let remaining_unused_meds = (0..n)
            .filter(|&i| !used[i] && sizes[i] == IslandSize::Medium)
            .count();

        // Pick outpost: adjacent Small/Skerry with different good if possible, else any Small/Skerry, else convert smallest neighbor to Small.
        let mut cands: Vec<usize> = adj[main_id]
            .iter()
            .copied()
            .filter(|&nb| !used[nb])
            .collect();
        if cands.is_empty() {
            return None;
        }
        cands.sort_by_key(|&nb| {
            let is_small_skerry = matches!(sizes[nb], IslandSize::Small | IslandSize::Skerry);
            let diff_good = goods[nb] != goods[main_id];
            let starves_med =
                sizes[nb] == IslandSize::Medium && remaining_unused_meds <= seats_left_after;
            let large_cnt = sizes.iter().filter(|&&s| s == IslandSize::Large).count();
            let kills_last_large = sizes[nb] == IslandSize::Large && large_cnt <= 1;
            (
                kills_last_large,
                starves_med,
                !is_small_skerry,
                !diff_good,
                sizes[nb] as u8,
                std::cmp::Reverse(dists[nb]),
            )
        });
        let out_id = cands[0];
        if !matches!(sizes[out_id], IslandSize::Small | IslandSize::Skerry) {
            if sizes[out_id] == IslandSize::Medium && remaining_unused_meds <= seats_left_after {
                return None;
            }
            if sizes[out_id] == IslandSize::Large
                && sizes.iter().filter(|&&s| s == IslandSize::Large).count() <= 1
            {
                return None;
            }
            sizes[out_id] = IslandSize::Small;
        }
        used[out_id] = true;
        *start_slot = (main_id, out_id);
    }

    // 6. Names: shuffle RANDOM_NAMES and take n
    let mut name_pool = RANDOM_NAMES.to_vec();
    shuffle(&mut name_pool, rng);

    let islands: Vec<IslandDef> = (0..n)
        .map(|i| {
            let name = name_pool[i].to_string();
            let short = if name.chars().count() <= 9 {
                name.clone()
            } else {
                let prefix: String = name.chars().take(8).collect();
                format!("{prefix}…")
            };
            let h = (seed.wrapping_mul(0x9E37_79B9) ^ ((i as u32 + 1).wrapping_mul(0x85EB_CA6B)))
                .max(1);
            IslandDef {
                id: i,
                name,
                short,
                u: pts[i].0,
                v: pts[i].1,
                size: sizes[i],
                good: goods[i],
                shape_seed: h,
            }
        })
        .collect();

    let map = MapDef::new(MapId::Random(seed), islands, lanes, starts);
    if map.validate().is_ok() {
        Some(map)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_u_m1_fixed_maps_validate() {
        let cases = [
            (MapId::Turku, 16, 12),
            (MapId::Aland, 18, 13),
            (MapId::HelsinkiPorvoo, 14, 10),
            (MapId::Kvarken, 20, 14),
            (MapId::Porvoo, 16, 12),
            (MapId::Pettu, 16, 12),
        ];
        for (id, want_n, want_dom) in cases {
            let m = build_map(id);
            m.validate().unwrap_or_else(|e| panic!("{id:?} failed validate: {e}"));
            assert_eq!(m.len(), want_n);
            assert_eq!(m.domination_target(), want_dom);
        }
        assert_eq!(MapId::HelsinkiPorvoo.display(), "Helsinki");
        let hel = build_map(MapId::HelsinkiPorvoo);
        for (idx, want_name) in [
            (8, "Kulosaari"),
            (9, "Katajaluoto"),
            (10, "Vartiosaari"),
            (11, "Lauttasaari"),
            (12, "Melkki"),
            (13, "Kuivasaari"),
        ] {
            assert_eq!(hel.islands[idx].name, want_name);
        }
    }

    #[test]
    fn test_u_m2_random_maps_0_to_300_validate() {
        let mut seed_with_22 = None;
        for s in 0..300u32 {
            let m = random_map(s);
            m.validate().unwrap_or_else(|e| panic!("random_map({s}) failed validate: {e}"));
            assert!((12..=22).contains(&m.len()));
            assert_eq!(m.domination_target(), (m.len() * 7).div_ceil(10));
            if m.len() == 22 && seed_with_22.is_none() {
                seed_with_22 = Some(s);
            }
        }
        assert!(seed_with_22.is_some(), "expected at least one 22-island random map in 0..300");
        println!("RANDOM_22_SEED={}", seed_with_22.unwrap());
    }

    #[test]
    fn test_u_m3_random_map_determinism() {
        for s in [0u32, 1, 7, 4821] {
            assert_eq!(random_map(s), random_map(s));
        }
        assert_ne!(random_map(1), random_map(2));
    }

    #[test]
    fn test_u_m4_planarity_checker_sanity() {
        // Crossing X segments
        assert!(segments_intersect((0.1, 0.1), (0.9, 0.9), (0.1, 0.9), (0.9, 0.1)));
        // Disjoint parallel segments
        assert!(!segments_intersect((0.1, 0.1), (0.9, 0.1), (0.1, 0.5), (0.9, 0.5)));

        // Inject a crossing lane into Turku and verify MapDef::validate rejects it
        let mut bad = build_map(MapId::Turku);
        // (1, 4) crosses (0, 5) on Turku
        bad.lanes.push((1, 4));
        let err = bad.validate().expect_err("crossing lane must fail validate");
        assert!(err.contains("cross"), "unexpected error: {err}");

        // Shared-endpoint lanes in valid Turku do not trigger crossing
        assert!(build_map(MapId::Turku).validate().is_ok());
    }

    #[test]
    fn test_u_m5_sizes_and_equal_start_production() {
        for id in [
            MapId::Turku,
            MapId::Aland,
            MapId::HelsinkiPorvoo,
            MapId::Kvarken,
            MapId::Porvoo,
            MapId::Pettu,
        ] {
            let m = build_map(id);
            for sz in IslandSize::ALL {
                assert!(
                    m.islands.iter().any(|i| i.size == sz),
                    "{id:?} missing size {sz:?}"
                );
            }
            for &(main_id, out_id) in &m.starts {
                let prod = m.islands[main_id].size.production() + m.islands[out_id].size.production();
                assert_eq!(prod, 3, "{id:?} start production != 3");
            }
        }
        for s in 0..50u32 {
            let m = random_map(s);
            assert!(m.islands.iter().any(|i| i.size == IslandSize::Large));
            for &(main_id, out_id) in &m.starts {
                let prod = m.islands[main_id].size.production() + m.islands[out_id].size.production();
                assert_eq!(prod, 3);
            }
        }
    }

    #[test]
    fn test_u_m6_map_id_round_trip() {
        for id in [
            MapId::Turku,
            MapId::Aland,
            MapId::HelsinkiPorvoo,
            MapId::Kvarken,
            MapId::Porvoo,
            MapId::Pettu,
            MapId::Random(4821),
        ] {
            assert_eq!(MapId::from_key(id.key(), id.seed()), Some(id));
        }
        assert_eq!(MapId::from_key("unknown", 0), None);
    }
}
