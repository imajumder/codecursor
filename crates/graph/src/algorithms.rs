//! Graph algorithms implemented without external dependencies.
//!
//! All traversals are iterative so that deep dependency chains cannot overflow
//! the stack, and every ordering is deterministic.

use std::collections::BTreeMap;

/// Outgoing adjacency list representation used by the algorithms.
pub type Adjacency = Vec<Vec<usize>>;

/// Breadth first search returning the shortest hop distance from the origin.
pub fn bfs_distances(origin: usize, outgoing: &Adjacency) -> BTreeMap<usize, usize> {
    let mut distances: BTreeMap<usize, usize> = BTreeMap::new();
    if origin >= outgoing.len() {
        return distances;
    }
    let mut queue: std::collections::VecDeque<usize> = std::collections::VecDeque::new();
    distances.insert(origin, 0);
    queue.push_back(origin);
    while let Some(node) = queue.pop_front() {
        let distance = distances[&node];
        for neighbour in &outgoing[node] {
            if let std::collections::btree_map::Entry::Vacant(entry) = distances.entry(*neighbour) {
                entry.insert(distance + 1);
                queue.push_back(*neighbour);
            }
        }
    }
    distances
}

/// Breadth first search limited to a maximum depth, excluding the origin.
pub fn bfs_within(origin: usize, outgoing: &Adjacency, max_depth: usize) -> BTreeMap<usize, usize> {
    let mut distances = bfs_distances(origin, outgoing);
    distances.retain(|node, depth| *node != origin && *depth <= max_depth);
    distances
}

/// Depth first traversal order starting at a node.
pub fn dfs_order(origin: usize, outgoing: &Adjacency) -> Vec<usize> {
    let mut visited = vec![false; outgoing.len()];
    let mut order: Vec<usize> = Vec::new();
    if origin >= outgoing.len() {
        return order;
    }
    let mut stack: Vec<usize> = vec![origin];
    while let Some(node) = stack.pop() {
        if visited[node] {
            continue;
        }
        visited[node] = true;
        order.push(node);
        for neighbour in outgoing[node].iter().rev() {
            if !visited[*neighbour] {
                stack.push(*neighbour);
            }
        }
    }
    order
}

/// Strongly connected components computed with an iterative Kosaraju pass.
///
/// Components are returned in deterministic order; only components that form a
/// real cycle (more than one node, or a self loop) are reported by callers.
pub fn strongly_connected_components(
    outgoing: &Adjacency,
    incoming: &Adjacency,
) -> Vec<Vec<usize>> {
    let count = outgoing.len();
    let mut visited = vec![false; count];
    let mut finish_order: Vec<usize> = Vec::with_capacity(count);

    for start in 0..count {
        if visited[start] {
            continue;
        }
        let mut stack: Vec<(usize, usize)> = vec![(start, 0)];
        visited[start] = true;
        while let Some((node, position)) = stack.pop() {
            if position < outgoing[node].len() {
                stack.push((node, position + 1));
                let next = outgoing[node][position];
                if !visited[next] {
                    visited[next] = true;
                    stack.push((next, 0));
                }
            } else {
                finish_order.push(node);
            }
        }
    }

    let mut assigned = vec![false; count];
    let mut components: Vec<Vec<usize>> = Vec::new();
    for start in finish_order.into_iter().rev() {
        if assigned[start] {
            continue;
        }
        let mut component: Vec<usize> = Vec::new();
        let mut stack: Vec<usize> = vec![start];
        assigned[start] = true;
        while let Some(node) = stack.pop() {
            component.push(node);
            for neighbour in &incoming[node] {
                if !assigned[*neighbour] {
                    assigned[*neighbour] = true;
                    stack.push(*neighbour);
                }
            }
        }
        component.sort_unstable();
        components.push(component);
    }
    components
}

#[cfg(test)]
mod tests {
    use super::*;

    fn diamond() -> (Adjacency, Adjacency) {
        // 0 -> 1, 0 -> 2, 1 -> 3, 2 -> 3
        let outgoing = vec![vec![1, 2], vec![3], vec![3], vec![]];
        let incoming = vec![vec![], vec![0], vec![0], vec![1, 2]];
        (outgoing, incoming)
    }

    #[test]
    fn measures_shortest_hops() {
        let (outgoing, _) = diamond();
        let distances = bfs_distances(0, &outgoing);
        assert_eq!(distances.get(&0), Some(&0));
        assert_eq!(distances.get(&3), Some(&2));
        assert_eq!(distances.len(), 4);
    }

    #[test]
    fn limits_traversal_depth() {
        let (outgoing, _) = diamond();
        let within = bfs_within(0, &outgoing, 1);
        assert_eq!(within.len(), 2);
        assert!(!within.contains_key(&3));
    }

    #[test]
    fn traversal_is_deterministic() {
        let (outgoing, _) = diamond();
        assert_eq!(dfs_order(0, &outgoing), vec![0, 1, 3, 2]);
    }

    #[test]
    fn finds_no_components_in_acyclic_graph() {
        let (outgoing, incoming) = diamond();
        let components = strongly_connected_components(&outgoing, &incoming);
        assert!(components.iter().all(|component| component.len() == 1));
    }

    #[test]
    fn finds_cycles() {
        // 0 <-> 1, 1 -> 2, 2 -> 0 forms one cycle of three nodes.
        let outgoing = vec![vec![1], vec![0, 2], vec![0]];
        let incoming = vec![vec![1, 2], vec![0], vec![1]];
        let components = strongly_connected_components(&outgoing, &incoming);
        let cycles: Vec<&Vec<usize>> = components
            .iter()
            .filter(|component| component.len() > 1)
            .collect();
        assert_eq!(cycles.len(), 1);
        assert_eq!(cycles[0], &vec![0, 1, 2]);
    }
}
