//! Laying parts out on plates, and sharing the tool heads out among their
//! colors.

use std::collections::BTreeMap;

/// Around a plate's parts.
const PLATE_MARGIN: f64 = 3.0;

/// Orders to try packing a group's parts in.
const PACK_TRIES: usize = 300;

/// A part on a plate: which of the group it is, where its box's front left
/// corner goes on the bed, and whether it's turned a quarter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Spot {
    pub part: usize,
    pub x: f64,
    pub y: f64,
    pub turned: bool,
}

/// Numbers to shuffle by, the same every time: the same design lays out the
/// same.
struct Shuffle(u64);

impl Shuffle {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }

    fn of(&mut self, n: usize) -> Vec<usize> {
        let mut order: Vec<usize> = (0..n).collect();
        for i in (1..n).rev() {
            order.swap(i, self.below(i + 1));
        }
        order
    }
}

/// Lays parts of these sizes out on as few plates as it can, `gap` apart.
///
/// A part is turned only where it fits on a plate no other way. The best of
/// many orders: biggest first, then shuffled ones. Fails for a part too big
/// for the bed, with which it is.
pub(crate) fn pack(sizes: &[[f64; 2]], bed: [f64; 2], gap: f64) -> Result<Vec<Vec<Spot>>, usize> {
    let by = |key: &dyn Fn(usize) -> f64| {
        let mut order: Vec<usize> = (0..sizes.len()).collect();
        order.sort_by(|&a, &b| key(b).total_cmp(&key(a)));
        order
    };
    let mut shuffle = Shuffle(0x9E3779B97F4A7C15);
    let mut orders = vec![
        by(&|p| sizes[p][0].max(sizes[p][1])),
        by(&|p| sizes[p][0] * sizes[p][1]),
    ];
    orders.extend((0..PACK_TRIES).map(|_| shuffle.of(sizes.len())));
    let mut best: Option<Vec<Vec<Spot>>> = None;
    for order in orders {
        let packed = pack_in_order(&order, sizes, bed, gap)?;
        if best.as_ref().is_none_or(|b| packed.len() < b.len()) {
            best = Some(packed);
        }
    }
    Ok(best.unwrap_or_default())
}

/// A free rectangle of a plate: x, y, width, height.
type Free = [f64; 4];

/// Lays parts out in the order given, each on the first plate with room,
/// where it leaves the least of the free rectangle it best fits (MaxRects):
/// as it is, if it fits that way, and turned only if not.
fn pack_in_order(
    order: &[usize],
    sizes: &[[f64; 2]],
    bed: [f64; 2],
    gap: f64,
) -> Result<Vec<Vec<Spot>>, usize> {
    let room = [0, 1].map(|k| bed[k] - 2.0 * PLATE_MARGIN + gap);
    // Each plate's free rectangles, and its parts.
    let mut plates: Vec<(Vec<Free>, Vec<Spot>)> = Vec::new();
    for &part in order {
        let [w, h] = sizes[part].map(|v| v + gap);
        let ways = [(w, h, false), (h, w, true)];
        if !ways.iter().any(|&(a, b, _)| a <= room[0] && b <= room[1]) {
            return Err(part);
        }
        // The first plate it fits, and the way it fits best there: by what
        // it leaves of the rectangle's shorter side.
        let mut found = None;
        let mut n = 0;
        while found.is_none() {
            if n == plates.len() {
                plates.push((vec![[0.0, 0.0, room[0], room[1]]], Vec::new()));
            }
            for (a, b, turned) in ways {
                found = plates[n]
                    .0
                    .iter()
                    .filter(|f| a <= f[2] + 1e-6 && b <= f[3] + 1e-6)
                    .map(|f| ((f[2] - a).min(f[3] - b), f[0], f[1], a, b, turned))
                    .min_by(|p, q| {
                        (p.0, p.1, p.2)
                            .partial_cmp(&(q.0, q.1, q.2))
                            .expect("sizes are numbers")
                    });
                if found.is_some() {
                    break;
                }
            }
            n += 1;
        }
        let (_, x, y, a, b, turned) = found.expect("the loop ends on one");
        let (free, placed) = &mut plates[n - 1];
        placed.push(Spot { part, x, y, turned });
        // Cut what it covers out of every free rectangle, and drop those
        // inside others.
        let mut cut: Vec<Free> = Vec::new();
        for &[fx, fy, fw, fh] in free.iter() {
            if x >= fx + fw || x + a <= fx || y >= fy + fh || y + b <= fy {
                cut.push([fx, fy, fw, fh]);
                continue;
            }
            if x > fx {
                cut.push([fx, fy, x - fx, fh]);
            }
            if x + a < fx + fw {
                cut.push([x + a, fy, fx + fw - x - a, fh]);
            }
            if y > fy {
                cut.push([fx, fy, fw, y - fy]);
            }
            if y + b < fy + fh {
                cut.push([fx, y + b, fw, fy + fh - y - b]);
            }
        }
        let inside = |r: &Free, o: &Free| {
            o[0] <= r[0] && o[1] <= r[1] && o[0] + o[2] >= r[0] + r[2] && o[1] + o[3] >= r[1] + r[3]
        };
        *free = (0..cut.len())
            .filter(|&i| {
                !(0..cut.len())
                    .any(|j| j != i && inside(&cut[i], &cut[j]) && (cut[j] != cut[i] || j < i))
            })
            .map(|i| cut[i])
            .collect();
    }
    Ok(plates
        .into_iter()
        .map(|(_, placed)| {
            // Centered on the bed.
            let span = |s: &Spot| {
                let [w, h] = sizes[s.part];
                let (w, h) = if s.turned { (h, w) } else { (w, h) };
                [s.x, s.y, s.x + w, s.y + h]
            };
            let spans: Vec<[f64; 4]> = placed.iter().map(span).collect();
            let low = |k: usize| spans.iter().map(|s| s[k]).fold(f64::MAX, f64::min);
            let high = |k: usize| spans.iter().map(|s| s[k]).fold(f64::MIN, f64::max);
            let dx = (bed[0] - high(2) - low(0)) / 2.0;
            let dy = (bed[1] - high(3) - low(1)) / 2.0;
            placed
                .into_iter()
                .map(|s| Spot {
                    x: s.x + dx,
                    y: s.y + dy,
                    ..s
                })
                .collect()
        })
        .collect())
}

/// A tool head for each color, from 1, the same one wherever it's used; and
/// the colors there was none free for, which go on the first.
///
/// `sets` are the colors that print together: each object's, and each
/// plate's. Colors that do take different heads. The most used pick first,
/// and each takes the head with the fewest colors on it, so that as few as
/// can be share one, and the filament on it changes between plates as little
/// as can be.
pub(crate) fn heads(sets: &[Vec<String>], toolheads: u8) -> (BTreeMap<String, u32>, Vec<String>) {
    let mut order: Vec<&String> = Vec::new();
    for color in sets.iter().flatten() {
        if !order.contains(&color) {
            order.push(color);
        }
    }
    let uses = |color: &String| sets.iter().filter(|s| s.contains(color)).count();
    order.sort_by_key(|color| std::cmp::Reverse(uses(color)));
    let mut out: BTreeMap<String, u32> = BTreeMap::new();
    let mut crowded = Vec::new();
    for color in order {
        let taken: Vec<u32> = sets
            .iter()
            .filter(|s| s.contains(color))
            .flatten()
            .filter_map(|other| out.get(other).copied())
            .collect();
        let load = |head: u32| out.values().filter(|&&h| h == head).count();
        let free = (1..=u32::from(toolheads))
            .filter(|head| !taken.contains(head))
            .min_by_key(|&head| load(head));
        if free.is_none() {
            crowded.push(color.clone());
        }
        out.insert(color.clone(), free.unwrap_or(1));
    }
    (out, crowded)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BED: [f64; 2] = [270.0, 270.0];

    /// Where each part's box is, and that none is over another or off the
    /// bed.
    fn boxes(sizes: &[[f64; 2]], plate: &[Spot], gap: f64) -> Vec<[f64; 4]> {
        let boxes: Vec<[f64; 4]> = plate
            .iter()
            .map(|s| {
                let [w, h] = sizes[s.part];
                let (w, h) = if s.turned { (h, w) } else { (w, h) };
                [s.x, s.y, s.x + w, s.y + h]
            })
            .collect();
        for (i, a) in boxes.iter().enumerate() {
            assert!(a[0] >= PLATE_MARGIN - 1e-9 && a[2] <= BED[0] - PLATE_MARGIN + 1e-9);
            assert!(a[1] >= PLATE_MARGIN - 1e-9 && a[3] <= BED[1] - PLATE_MARGIN + 1e-9);
            for b in &boxes[..i] {
                let apart = a[0] >= b[2] + gap - 1e-9
                    || b[0] >= a[2] + gap - 1e-9
                    || a[1] >= b[3] + gap - 1e-9
                    || b[1] >= a[3] + gap - 1e-9;
                assert!(apart, "{a:?} is over {b:?}");
            }
        }
        boxes
    }

    #[test]
    fn one_part_is_centered() {
        let sizes = [[100.0, 50.0]];
        let packed = pack(&sizes, BED, 5.0).unwrap();
        assert_eq!(packed.len(), 1);
        assert_eq!(
            boxes(&sizes, &packed[0], 5.0),
            [[85.0, 110.0, 185.0, 160.0]]
        );
    }

    #[test]
    fn parts_share_a_plate_until_its_full() {
        let sizes = vec![[120.0, 120.0]; 5];
        let packed = pack(&sizes, BED, 5.0).unwrap();
        let counts: Vec<usize> = packed.iter().map(Vec::len).collect();
        assert_eq!(counts, [4, 1]);
        for plate in &packed {
            boxes(&sizes, plate, 5.0);
        }
    }

    #[test]
    fn a_part_is_turned_only_to_fit() {
        // As long as the bed has room for, and as it is.
        let packed = pack(&[[100.0, 264.0]], BED, 5.0).unwrap();
        assert!(!packed[0][0].turned);
        // Beside one that leaves it room only on its side.
        let sizes = [[264.0, 150.0], [100.0, 264.0]];
        let packed = pack(&sizes, BED, 5.0).unwrap();
        assert_eq!(packed.len(), 1);
        boxes(&sizes, &packed[0], 5.0);
        let turned: Vec<bool> = (0..2)
            .map(|part| packed[0].iter().find(|s| s.part == part).unwrap().turned)
            .collect();
        assert_eq!(turned, [false, true]);
    }

    #[test]
    fn a_part_too_big_is_named() {
        assert_eq!(pack(&[[10.0, 10.0], [300.0, 10.0]], BED, 5.0), Err(1));
    }

    #[test]
    fn colors_that_print_together_take_different_heads() {
        let set = |colors: &[&str]| colors.iter().map(|c| c.to_string()).collect::<Vec<_>>();
        let sets = [
            set(&["purple", "white", "green", "red"]),
            set(&["lavender", "purple", "white"]),
        ];
        let (heads, crowded) = heads(&sets, 4);
        assert!(crowded.is_empty());
        for colors in &sets {
            let mut used: Vec<u32> = colors.iter().map(|c| heads[c]).collect();
            used.sort();
            used.dedup();
            assert_eq!(used.len(), colors.len());
        }
        // The two both have are the first to pick.
        assert_eq!((heads["purple"], heads["white"]), (1, 2));
        let (heads, crowded) = super::heads(&[set(&["a", "b", "c"])], 2);
        assert_eq!(crowded, ["c"]);
        assert_eq!(heads["c"], 1);
    }
}
