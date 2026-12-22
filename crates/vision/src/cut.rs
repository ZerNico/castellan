//! Splits a graph in two where that's cheapest (a minimum cut, found with
//! Dinic's algorithm).

struct Edge {
    to: usize,
    left: i32,
}

/// Nodes 0 to n - 1, plus the two sides they can belong to.
pub struct Graph {
    edges: Vec<Edge>,
    from: Vec<Vec<usize>>,
}

impl Graph {
    pub fn new(nodes: usize) -> Self {
        Self {
            edges: Vec::new(),
            from: vec![Vec::new(); nodes + 2],
        }
    }

    fn add(&mut self, a: usize, b: usize, there: i32, back: i32) {
        self.from[a].push(self.edges.len());
        self.edges.push(Edge { to: b, left: there });
        self.from[b].push(self.edges.len());
        self.edges.push(Edge { to: a, left: back });
    }

    /// What it costs to put `a` and `b` on different sides.
    pub fn link(&mut self, a: usize, b: usize, cost: i32) {
        self.add(a, b, cost, cost);
    }

    /// What it costs to put `a` on the second side, or on the first if negative.
    pub fn pull(&mut self, a: usize, cost: i32) {
        let (first, second) = (self.from.len() - 2, self.from.len() - 1);
        if cost > 0 {
            self.add(first, a, cost, 0);
        } else if cost < 0 {
            self.add(a, second, -cost, 0);
        }
    }

    /// Steps from the first side to every node over edges with room left.
    fn levels(&self) -> Vec<Option<u32>> {
        let first = self.from.len() - 2;
        let mut level = vec![None; self.from.len()];
        level[first] = Some(0);
        let mut queue = vec![first];
        let mut next = 0;
        while let Some(&a) = queue.get(next) {
            next += 1;
            for &e in &self.from[a] {
                let Edge { to, left } = self.edges[e];
                if left > 0 && level[to].is_none() {
                    level[to] = level[a].map(|l| l + 1);
                    queue.push(to);
                }
            }
        }
        level
    }

    /// Whether each node belongs to the first side.
    pub fn cut(mut self) -> Vec<bool> {
        let (first, second) = (self.from.len() - 2, self.from.len() - 1);
        loop {
            let level = self.levels();
            if level[second].is_none() {
                return level[..first].iter().map(Option::is_some).collect();
            }
            let mut next = vec![0; self.from.len()];
            // One way after the other, each as an explicit path of edges.
            let mut path: Vec<usize> = Vec::new();
            loop {
                let a = path.last().map_or(first, |&e| self.edges[e].to);
                if a == second {
                    let room = path.iter().map(|&e| self.edges[e].left).min().unwrap_or(0);
                    for &e in &path {
                        self.edges[e].left -= room;
                        self.edges[e ^ 1].left += room;
                    }
                    let full = path.iter().position(|&e| self.edges[e].left == 0);
                    path.truncate(full.unwrap_or(0));
                    continue;
                }
                let step = (next[a]..self.from[a].len()).find(|&i| {
                    let Edge { to, left } = self.edges[self.from[a][i]];
                    left > 0 && level[to] == level[a].map(|l| l + 1)
                });
                if let Some(i) = step {
                    next[a] = i;
                    path.push(self.from[a][i]);
                } else {
                    // A dead end. Whoever led here tries its next edge.
                    next[a] = self.from[a].len();
                    let Some(e) = path.pop() else { break };
                    next[self.edges[e ^ 1].to] += 1;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cuts_the_weakest_link() {
        // A chain pulled apart at its ends.
        let mut graph = Graph::new(5);
        for (i, cost) in [9, 9, 2, 9].into_iter().enumerate() {
            graph.link(i, i + 1, cost);
        }
        graph.pull(0, 50);
        graph.pull(4, -50);
        assert_eq!(graph.cut(), [true, true, true, false, false]);
    }

    #[test]
    fn a_weak_pull_follows_its_neighbors() {
        let mut graph = Graph::new(3);
        graph.link(0, 1, 5);
        graph.link(1, 2, 5);
        graph.pull(0, 20);
        graph.pull(1, -3);
        graph.pull(2, 20);
        assert_eq!(graph.cut(), [true; 3]);
    }
}
