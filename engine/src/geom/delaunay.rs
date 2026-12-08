//! Triangles between scattered points.

use super::Point;

/// The triangles between `pts` that have no other point inside the
/// circle through their corners (Delaunay's, by Bowyer and Watson's way),
/// each as the places of its three corners in `pts`.
///
/// Each point's are looked for from the last point's, not among them
/// all: where the points come one near the last, many take no longer
/// each than few.
pub fn triangles(pts: &[Point]) -> Vec<[usize; 3]> {
    const NONE: u32 = u32::MAX;
    /// Its corners (in the order [`Point::cross`] has positive), the
    /// triangle across each side (from that corner to the next), and the
    /// circle through its corners.
    struct Tri {
        v: [u32; 3],
        next: [u32; 3],
        c: Point,
        r2: f64,
        live: bool,
    }
    let n = pts.len();
    if n < 3 {
        return Vec::new();
    }
    let (mut lo, mut hi) = (pts[0], pts[0]);
    for p in pts {
        lo = Point::new(lo.x.min(p.x), lo.y.min(p.y));
        hi = Point::new(hi.x.max(p.x), hi.y.max(p.y));
    }
    // (A triangle round them all, to start from.)
    let span = (hi.x - lo.x).max(hi.y - lo.y).max(1.0) * 20.0;
    let mid = lo.lerp(hi, 0.5);
    let mut all: Vec<Point> = pts.to_vec();
    all.push(Point::new(mid.x - span, mid.y - span));
    all.push(Point::new(mid.x + span, mid.y - span));
    all.push(Point::new(mid.x, mid.y + span));
    let make = |v: [u32; 3], next: [u32; 3]| -> Tri {
        let (a, b, c) = (all[v[0] as usize], all[v[1] as usize], all[v[2] as usize]);
        let d = 2.0 * (a.x * (b.y - c.y) + b.x * (c.y - a.y) + c.x * (a.y - b.y));
        if d.abs() < 1e-12 {
            return Tri {
                v,
                next,
                c: a,
                r2: f64::INFINITY,
                live: true,
            };
        }
        let (a2, b2, c2) = (a.dot(a), b.dot(b), c.dot(c));
        let ux = (a2 * (b.y - c.y) + b2 * (c.y - a.y) + c2 * (a.y - b.y)) / d;
        let uy = (a2 * (c.x - b.x) + b2 * (a.x - c.x) + c2 * (b.x - a.x)) / d;
        let u = Point::new(ux, uy);
        Tri {
            v,
            next,
            c: u,
            r2: u.distance(a).powi(2),
            live: true,
        }
    };
    let holds = |t: &Tri, p: Point| t.live && t.c.distance(p).powi(2) < t.r2 * (1.0 + 1e-9);
    let mut tris: Vec<Tri> = Vec::with_capacity(n * 2 + 1);
    tris.push(make([n as u32, n as u32 + 1, n as u32 + 2], [NONE; 3]));
    let mut last = 0u32;
    // (Which triangles are the new point's to replace, marked by its number.)
    let mut marked: Vec<u32> = vec![NONE; n * 2 + 1];
    let mut bad: Vec<u32> = Vec::new();
    let mut rim: Vec<(u32, u32, u32)> = Vec::new();
    let mut made: Vec<(u32, u32)> = Vec::new();
    let mut spare: Vec<u32> = Vec::new();
    for (i, &p) in pts.iter().enumerate() {
        // The triangle the point is in: from the last one made, across
        // whichever side the point is beyond.
        let mut at = last;
        let mut steps = 0usize;
        'walk: while steps <= tris.len() {
            let t = &tris[at as usize];
            for e in 0..3 {
                let (a, b) = (all[t.v[e] as usize], all[t.v[(e + 1) % 3] as usize]);
                if t.next[e] != NONE && (b - a).cross(p - a) < 0.0 {
                    at = t.next[e];
                    steps += 1;
                    continue 'walk;
                }
            }
            break;
        }
        if !holds(&tris[at as usize], p) {
            // (Lost its way, where points are in a line: any that has it.)
            match tris.iter().position(|t| holds(t, p)) {
                Some(k) => at = k as u32,
                None => continue,
            }
        }
        // Every triangle whose circle the point is in, out from that one.
        let mark = i as u32;
        bad.clear();
        bad.push(at);
        marked[at as usize] = mark;
        let mut k = 0;
        while k < bad.len() {
            let next = tris[bad[k] as usize].next;
            k += 1;
            for u in next {
                if u != NONE && marked[u as usize] != mark && holds(&tris[u as usize], p) {
                    marked[u as usize] = mark;
                    bad.push(u);
                }
            }
        }
        // Their rim: each side with what's across it, outside them.
        rim.clear();
        for &t in &bad {
            let t = &tris[t as usize];
            for e in 0..3 {
                let u = t.next[e];
                if u == NONE || marked[u as usize] != mark {
                    rim.push((t.v[e], t.v[(e + 1) % 3], u));
                }
            }
        }
        spare.extend(bad.iter().copied());
        for &t in &bad {
            tris[t as usize].live = false;
        }
        // A new triangle from each side of the rim to the point.
        made.clear();
        for &(a, b, across) in &rim {
            let t = make([a, b, i as u32], [across, NONE, NONE]);
            let k = match spare.pop() {
                Some(k) => {
                    tris[k as usize] = t;
                    k
                }
                None => {
                    tris.push(t);
                    marked.push(NONE);
                    tris.len() as u32 - 1
                }
            };
            marked[k as usize] = NONE;
            if across != NONE {
                let other = &mut tris[across as usize];
                if let Some(e) = (0..3).find(|&e| other.v[e] == b && other.v[(e + 1) % 3] == a) {
                    other.next[e] = k;
                }
            }
            made.push((a, k));
            last = k;
        }
        // And each new one to the next round the rim.
        for j in 0..made.len() {
            let (_, t) = made[j];
            let b = tris[t as usize].v[1];
            if let Some(&(_, u)) = made.iter().find(|(a, _)| *a == b) {
                tris[t as usize].next[1] = u;
                tris[u as usize].next[2] = t;
            }
        }
    }
    tris.into_iter()
        .filter(|t| t.live && t.v.iter().all(|&v| (v as usize) < n))
        .map(|t| t.v.map(|v| v as usize))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::pt;

    #[test]
    fn the_triangles_between_points_have_no_other_point_in_their_circle() {
        // Points one near the last, as along an outline, and points in no order at all.
        let round: Vec<Point> = (0..700)
            .map(|k| Point::from_angle(k as f64 * 0.37) * (5.0 + k as f64 * 0.05))
            .collect();
        let mut seed = 9u64;
        let mut unit = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 11) as f64 / (1u64 << 53) as f64
        };
        let anyhow: Vec<Point> = (0..1500).map(|_| pt(unit() * 100.0, unit() * 60.0)).collect();
        for pts in [round, anyhow] {
            let tris = triangles(&pts);
            // (Every point is a corner of some, and they cover the points'
            // hull once: 2n − 2 − h of them, for h points on the hull.)
            let mut used = vec![false; pts.len()];
            for t in &tris {
                t.iter().for_each(|&v| used[v] = true);
            }
            assert!(used.iter().all(|&u| u));
            let mut sides: std::collections::HashMap<(usize, usize), usize> = std::collections::HashMap::new();
            for t in &tris {
                for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                    *sides.entry((a.min(b), a.max(b))).or_default() += 1;
                }
            }
            let hull = sides.values().filter(|&&n| n == 1).count();
            assert!(sides.values().all(|&n| n <= 2));
            assert_eq!(tris.len(), 2 * pts.len() - 2 - hull);
            for t in &tris {
                let (a, b, c) = (pts[t[0]], pts[t[1]], pts[t[2]]);
                let d = 2.0 * (a.x * (b.y - c.y) + b.x * (c.y - a.y) + c.x * (a.y - b.y));
                let (a2, b2, c2) = (a.dot(a), b.dot(b), c.dot(c));
                let u = pt(
                    (a2 * (b.y - c.y) + b2 * (c.y - a.y) + c2 * (a.y - b.y)) / d,
                    (a2 * (c.x - b.x) + b2 * (a.x - c.x) + c2 * (b.x - a.x)) / d,
                );
                let r = u.distance(a);
                assert!(
                    pts.iter().all(|p| u.distance(*p) > r * (1.0 - 1e-7)),
                    "a point inside {t:?}'s circle"
                );
            }
        }
        // Too few to make one, or all in a line: none, and no harm.
        assert!(triangles(&[pt(0.0, 0.0), pt(1.0, 0.0)]).is_empty());
        let _ = triangles(&(0..50).map(|k| pt(k as f64, 0.0)).collect::<Vec<_>>());
        let _ = triangles(
            &(0..400)
                .map(|k| pt((k % 20) as f64, (k / 20) as f64))
                .collect::<Vec<_>>(),
        );
    }
}
