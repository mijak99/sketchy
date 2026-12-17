//! Bounding volume hierarchy over axis-aligned boxes, for finding what lies near a ray.

use glam::DVec3;

/// Items per leaf.
const LEAF: usize = 4;

#[derive(Clone, Debug, Default)]
pub struct Bvh {
    nodes: Vec<Node>,
    items: Vec<usize>,
    boxes: Vec<(DVec3, DVec3)>,
}

/// A leaf holds `items[first..first + count]`; an inner node (`count` 0) has its
/// children at the next index and at `right`.
#[derive(Clone, Debug)]
struct Node {
    lo: DVec3,
    hi: DVec3,
    first: usize,
    count: usize,
    right: usize,
}

impl Bvh {
    /// Indexes boxes given as (min, max); queries report positions in `boxes`.
    pub fn new(boxes: &[(DVec3, DVec3)]) -> Self {
        let mut bvh = Bvh { nodes: Vec::new(), items: (0..boxes.len()).collect(), boxes: boxes.to_vec() };
        if !boxes.is_empty() {
            bvh.build(boxes, 0, boxes.len());
        }
        bvh
    }

    fn build(&mut self, boxes: &[(DVec3, DVec3)], first: usize, end: usize) -> usize {
        let items = &mut self.items[first..end];
        let (lo, hi) = items
            .iter()
            .fold((DVec3::INFINITY, DVec3::NEG_INFINITY), |(lo, hi), &i| (lo.min(boxes[i].0), hi.max(boxes[i].1)));
        let node = self.nodes.len();
        self.nodes.push(Node { lo, hi, first, count: end - first, right: 0 });
        if end - first > LEAF {
            let centre = |i: usize| boxes[i].0 + boxes[i].1;
            let size = hi - lo;
            let axis = if size.x >= size.y && size.x >= size.z { 0 } else if size.y >= size.z { 1 } else { 2 };
            let mid = (end - first) / 2;
            items.select_nth_unstable_by(mid, |&a, &b| centre(a)[axis].total_cmp(&centre(b)[axis]));
            self.build(boxes, first, first + mid);
            let right = self.build(boxes, first + mid, end);
            self.nodes[node].count = 0;
            self.nodes[node].right = right;
        }
        node
    }

    /// Calls `found` with every item whose box passes `test`; a box that fails it must hold
    /// no box that passes.
    pub fn query(&self, test: impl Fn(DVec3, DVec3) -> bool, mut found: impl FnMut(usize)) {
        let mut stack = if self.nodes.is_empty() { vec![] } else { vec![0] };
        while let Some(n) = stack.pop() {
            let node = &self.nodes[n];
            if !test(node.lo, node.hi) {
                continue;
            }
            if node.count == 0 {
                stack.extend([n + 1, node.right]);
            } else {
                for &i in &self.items[node.first..node.first + node.count] {
                    if test(self.boxes[i].0, self.boxes[i].1) {
                        found(i);
                    }
                }
            }
        }
    }
}

/// Whether the line o + t·d, for t in t0..=t1, passes through the box.
pub fn line_hits_box(o: DVec3, d: DVec3, lo: DVec3, hi: DVec3, t0: f64, t1: f64) -> bool {
    let (mut a, mut b) = (t0, t1);
    for k in 0..3 {
        if d[k] == 0.0 {
            if o[k] < lo[k] || o[k] > hi[k] {
                return false;
            }
            continue;
        }
        let (x, y) = ((lo[k] - o[k]) / d[k], (hi[k] - o[k]) / d[k]);
        a = a.max(x.min(y));
        b = b.min(x.max(y));
        if a > b {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_finds_exactly_the_boxes_a_line_passes() {
        let boxes: Vec<(DVec3, DVec3)> = (0..100)
            .map(|i| {
                let lo = DVec3::new((i % 10) as f64 * 10.0, (i / 10) as f64 * 10.0, 0.0);
                (lo, lo + DVec3::new(5.0, 5.0, 1.0))
            })
            .collect();
        let bvh = Bvh::new(&boxes);
        let (o, d) = (DVec3::new(-10.0, 2.0, 0.5), DVec3::X);
        let mut found = Vec::new();
        bvh.query(|lo, hi| line_hits_box(o, d, lo, hi, 0.0, f64::INFINITY), |i| found.push(i));
        found.sort();
        assert_eq!(found, (0..10).collect::<Vec<_>>());
    }
}
