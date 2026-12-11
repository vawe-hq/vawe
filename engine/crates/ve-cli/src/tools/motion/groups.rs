//! Blocks that move against the camera, joined into 4-connected groups and tracked across frames by overlap.

use std::collections::VecDeque;

/// Least residual speed of a moving block, in plane pixels per frame.
pub const MIN_SPEED: f64 = 0.3;
const MIN_BLOCKS: usize = 4;

/// Joined neighbours must move alike: within 1 plane pixel per frame or half the faster one.
fn alike(a: (f64, f64), b: (f64, f64)) -> bool {
    let gap = (a.0 - b.0).hypot(a.1 - b.1);
    gap <= 1.0_f64.max(0.5 * a.0.hypot(a.1).max(b.0.hypot(b.1)))
}

/// Block indices of each group, in row-major order of their first block; `residual[i]` is `Some` for a moving block.
pub fn components(residual: &[Option<(f64, f64)>], cols: usize, rows: usize) -> Vec<Vec<usize>> {
    let mut seen = vec![false; residual.len()];
    let mut out = Vec::new();
    for start in 0..residual.len() {
        if seen[start] || residual[start].is_none() {
            continue;
        }
        seen[start] = true;
        let mut group = vec![start];
        let mut queue = VecDeque::from([start]);
        while let Some(i) = queue.pop_front() {
            let (x, y) = (i % cols, i / cols);
            let near = [(x > 0).then(|| i - 1), (x + 1 < cols).then(|| i + 1), (y > 0).then(|| i - cols), (y + 1 < rows).then(|| i + cols)];
            for j in near.into_iter().flatten() {
                if let (false, Some(b), Some(a)) = (seen[j], residual[j], residual[i])
                    && alike(a, b)
                {
                    seen[j] = true;
                    group.push(j);
                    queue.push_back(j);
                }
            }
        }
        if group.len() >= MIN_BLOCKS {
            group.sort_unstable();
            out.push(group);
        }
    }
    out
}

struct Tracked {
    id: u32,
    blocks: Vec<usize>,
    /// Mean screen motion in whole blocks per frame, to predict where the group is next.
    shift: (isize, isize),
}

#[derive(Default)]
pub struct Tracker {
    next_id: u32,
    last: Vec<Tracked>,
}

impl Tracker {
    /// Ids for `groups`: the previous group each one overlaps most keeps its id, the rest get new ones.
    /// `screen[k]` is the mean screen motion of group k in plane pixels per frame.
    pub fn assign(&mut self, groups: &[Vec<usize>], screen: &[(f64, f64)], cols: usize, rows: usize, block: usize) -> Vec<u32> {
        let mut pairs = Vec::new();
        for (k, group) in groups.iter().enumerate() {
            for (p, last) in self.last.iter().enumerate() {
                let moved: Vec<usize> = last
                    .blocks
                    .iter()
                    .filter_map(|&i| {
                        let (x, y) = ((i % cols) as isize + last.shift.0, (i / cols) as isize + last.shift.1);
                        (x >= 0 && y >= 0 && (x as usize) < cols && (y as usize) < rows).then(|| y as usize * cols + x as usize)
                    })
                    .collect();
                let overlap = group.iter().filter(|i| moved.binary_search(i).is_ok() || last.blocks.binary_search(i).is_ok()).count();
                if overlap > 0 {
                    pairs.push((overlap, k, p));
                }
            }
        }
        pairs.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
        let mut ids: Vec<Option<u32>> = vec![None; groups.len()];
        let mut taken = vec![false; self.last.len()];
        for (_, k, p) in pairs {
            if ids[k].is_none() && !taken[p] {
                ids[k] = Some(self.last[p].id);
                taken[p] = true;
            }
        }
        let ids: Vec<u32> = ids
            .into_iter()
            .map(|id| {
                id.unwrap_or_else(|| {
                    self.next_id += 1;
                    self.next_id
                })
            })
            .collect();
        let whole = |v: f64| (v / block as f64).round() as isize;
        self.last = groups.iter().zip(&ids).zip(screen).map(|((g, &id), s)| Tracked { id, blocks: g.clone(), shift: (whole(s.0), whole(s.1)) }).collect();
        ids
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neighbours_join_only_when_they_move_alike_and_single_blocks_drop() {
        let r = Some((3.0, 0.0));
        let other = Some((-3.0, 0.0));
        #[rustfmt::skip]
        let residual = vec![
            r,    r,    None,  r,
            r,    None, None,  other,
            r,    None, other, other,
            None, None, other, None,
        ];
        assert_eq!(components(&residual, 4, 4), vec![vec![0, 1, 4, 8], vec![7, 10, 11, 14]]);
    }

    #[test]
    fn ids_follow_overlap_and_a_fast_group_through_its_predicted_shift() {
        let mut t = Tracker::default();
        let first = t.assign(&[vec![0, 1], vec![12, 13]], &[(0.0, 0.0), (16.0, 0.0)], 8, 4, 8);
        assert_eq!(first, vec![1, 2]);
        let second = t.assign(&[vec![14, 15], vec![1, 2]], &[(16.0, 0.0), (0.0, 0.0)], 8, 4, 8);
        assert_eq!(second, vec![2, 1]);
        let third = t.assign(&[vec![30, 31]], &[(0.0, 0.0)], 8, 4, 8);
        assert_eq!(third, vec![3]);
    }
}
