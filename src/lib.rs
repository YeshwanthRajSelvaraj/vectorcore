//! A compact HNSW variant for fixed-dimensional, finite f32 vectors.
use std::cmp::Reverse;
use std::collections::BinaryHeap;

// Nonnegative IEEE-754 distances sort in the same order as their unsigned bits.
type Hit = (u64, usize);
fn distance<const D: usize>(a: &[f32; D], b: &[f32; D]) -> u64 {
    a.iter()
        .zip(b)
        .map(|(&x, &y)| (x as f64 - y as f64).powi(2))
        .sum::<f64>()
        .to_bits()
}

#[derive(Debug)]
pub struct Search {
    pub ids: Vec<usize>,
    pub distances_evaluated: usize,
}
pub struct Index<const D: usize> {
    points: Vec<[f32; D]>,
    // Adjacency by node and layer, from dense base to sparse top.
    links: Vec<Vec<Vec<usize>>>,
    entry: usize,
    m: usize,
    state: u64,
}
impl<const D: usize> Index<D> {
    pub fn new(m: usize) -> Self {
        assert!(D > 0 && m >= 2);
        Self {
            points: vec![],
            links: vec![],
            entry: 0,
            m,
            state: 3127,
        }
    }
    fn level(&mut self) -> usize {
        self.state = self.state.wrapping_mul(6364136223846793005).wrapping_add(1);
        (self.state.leading_zeros() as usize / 2).min(12)
    }
    fn hit(&self, q: &[f32; D], i: usize) -> Hit {
        (distance(q, &self.points[i]), i)
    }
    fn greedy(&self, q: &[f32; D], start: usize, layer: usize, cost: &mut usize) -> usize {
        let mut best = self.hit(q, start);
        *cost += 1;
        loop {
            let old = best;
            for &i in &self.links[old.1][layer] {
                best = best.min(self.hit(q, i));
                *cost += 1
            }
            if old == best {
                return best.1;
            }
        }
    }
    fn beam(
        &self,
        q: &[f32; D],
        start: usize,
        layer: usize,
        ef: usize,
        cost: &mut usize,
    ) -> Vec<Hit> {
        let first = self.hit(q, start);
        *cost += 1;
        let mut seen = vec![false; self.points.len()];
        seen[start] = true;
        let mut frontier = BinaryHeap::from([Reverse(first)]);
        let mut best = BinaryHeap::from([first]);
        while let Some(Reverse(cur)) = frontier.pop() {
            if best.len() == ef && cur > *best.peek().unwrap() {
                break;
            }
            for &i in &self.links[cur.1][layer] {
                if std::mem::replace(&mut seen[i], true) {
                    continue;
                }
                let next = self.hit(q, i);
                *cost += 1;
                if best.len() < ef || next < *best.peek().unwrap() {
                    best.push(next);
                    frontier.push(Reverse(next));
                    if best.len() > ef {
                        best.pop();
                    }
                }
            }
        }
        best.into_sorted_vec()
    }
    /// Inserts a finite vector and returns its stable, zero-based ID.
    pub fn insert(&mut self, x: [f32; D]) -> usize {
        assert!(x.iter().all(|v| v.is_finite()));
        let id = self.points.len();
        let level = self.level();
        self.points.push(x);
        self.links.push(vec![vec![]; level + 1]);
        if id == 0 {
            return id;
        }
        let top = self.links[self.entry].len() - 1;
        let mut at = self.entry;
        let mut cost = 0;
        for l in (level + 1..=top).rev() {
            at = self.greedy(&x, at, l, &mut cost)
        }
        for l in (0..=level.min(top)).rev() {
            let choices = self.beam(&x, at, l, 4 * self.m, &mut cost);
            at = choices[0].1;
            let cap = if l == 0 { 2 * self.m } else { self.m };
            for (_, j) in choices.into_iter().take(cap) {
                self.links[id][l].push(j);
                let back = &mut self.links[j][l];
                back.push(id);
                if back.len() > cap {
                    let pts = &self.points;
                    let worst = back
                        .iter()
                        .enumerate()
                        .max_by_key(|&(_, i)| (distance(&pts[j], &pts[*i]), *i))
                        .unwrap()
                        .0;
                    back.swap_remove(worst);
                }
            }
        }
        if level > top {
            self.entry = id
        }
        id
    }
    /// Search breadth is at least k. Ties prefer the lower insertion ID.
    pub fn search(&self, q: &[f32; D], k: usize, ef: usize) -> Search {
        assert!(q.iter().all(|x| x.is_finite()));
        let mut cost = 0;
        if self.points.is_empty() || k == 0 {
            return Search {
                ids: vec![],
                distances_evaluated: 0,
            };
        }
        let mut at = self.entry;
        for l in (1..self.links[at].len()).rev() {
            at = self.greedy(q, at, l, &mut cost)
        }
        let ids = self
            .beam(q, at, 0, ef.max(k), &mut cost)
            .into_iter()
            .take(k)
            .map(|x| x.1)
            .collect();
        Search {
            ids,
            distances_evaluated: cost,
        }
    }
    /// Exact linear scan with partial selection, sorting only the winning k.
    pub fn exact(&self, q: &[f32; D], k: usize) -> Vec<usize> {
        assert!(q.iter().all(|x| x.is_finite()));
        let mut hits: Vec<_> = (0..self.points.len()).map(|i| self.hit(q, i)).collect();
        if k < hits.len() {
            hits.select_nth_unstable(k);
            hits.truncate(k)
        }
        hits.sort_unstable();
        hits.into_iter().map(|x| x.1).collect()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn empty_and_zero() {
        let mut idx = Index::new(4);
        assert!(idx.search(&[1.0], 2, 2).ids.is_empty());
        idx.insert([1.0]);
        assert!(idx.search(&[1.0], 0, 4).ids.is_empty());
        assert_eq!(idx.search(&[1.0], 3, 1).ids, vec![0]);
    }
    #[test]
    fn duplicates_and_ties() {
        let mut idx = Index::new(4);
        for x in [1., 1., 3., 2.] {
            idx.insert([x]);
        }
        assert_eq!(idx.exact(&[2.], 4), vec![3, 0, 1, 2]);
        assert_eq!(idx.search(&[2.], 4, 1).ids, idx.exact(&[2.], 4));
    }
    #[test]
    fn graph_invariants_and_recall() {
        let mut i = Index::new(8);
        for n in 0..800 {
            i.insert([(n % 43) as f32, (n / 43) as f32]);
        }
        for (id, layers) in i.links.iter().enumerate() {
            for (l, neighbors) in layers.iter().enumerate() {
                assert!(neighbors.len() <= if l == 0 { 16 } else { 8 });
                for &other in neighbors {
                    assert_ne!(id, other);
                    assert!(i.links[other].len() > l)
                }
            }
        }
        for n in 0..32 {
            let q = [n as f32 + 0.3, 5.2];
            assert_eq!(i.search(&q, 5, 64).ids, i.exact(&q, 5));
        }
    }
    #[test]
    #[should_panic]
    fn reject_nan() {
        Index::new(4).insert([f32::NAN]);
    }
}

#[cfg(target_arch = "wasm32")]
mod web;
pub fn vector<const D: usize>(state: &mut u64) -> [f32; D] {
    std::array::from_fn(|_| {
        *state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (*state >> 40) as f32 / 16777216.0
    })
}
