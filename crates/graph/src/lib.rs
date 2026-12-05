//! The Repository Intelligence Graph.
//!
//! The graph is a deterministic, queryable view over the indexed repository.
//! Nodes are repository relative file paths; edges are resolved import
//! relationships that carry the resolution status of the original import. No
//! edge exists unless the resolver produced a target file.

pub mod algorithms;

use std::collections::{BTreeMap, BTreeSet};

use codecursor_core::{Language, ResolutionStatus};
use codecursor_resolver::ResolvedImport;
use serde::{Deserialize, Serialize};

/// One node of the repository graph.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GraphNode {
    pub path: String,
    pub language: String,
    pub directory: String,
}

/// One resolved dependency edge.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GraphEdge {
    pub from: String,
    pub to: String,
    pub specifier: String,
    pub kind: String,
    pub line: u32,
    pub status: ResolutionStatus,
}

/// A dependency cycle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cycle {
    pub files: Vec<String>,
    pub size: usize,
}

/// Aggregate graph measurements.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct GraphStats {
    pub nodes: usize,
    pub edges: usize,
    pub roots: usize,
    pub leaves: usize,
    pub cycles: usize,
    pub average_out_degree: f64,
}

/// Impact analysis for a changed file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImpactReport {
    pub root: String,
    pub max_depth: usize,
    pub direct_dependents: Vec<String>,
    pub transitive_dependents: Vec<String>,
    pub by_depth: BTreeMap<usize, Vec<String>>,
    pub cycles: Vec<Cycle>,
    pub total_affected: usize,
}

/// A bounded subgraph around one node.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Neighborhood {
    pub center: String,
    pub depth: usize,
    pub nodes: Vec<String>,
    pub edges: Vec<GraphEdge>,
}

/// The immutable in-memory dependency graph.
#[derive(Debug, Clone, Default)]
pub struct DependencyGraph {
    nodes: Vec<GraphNode>,
    index: BTreeMap<String, usize>,
    edges: Vec<GraphEdge>,
    outgoing: Vec<Vec<usize>>,
    incoming: Vec<Vec<usize>>,
}

impl DependencyGraph {
    /// Build the graph from the scanned file list and resolved imports.
    pub fn build(files: &[String], imports: &[ResolvedImport]) -> Self {
        let mut unique: BTreeSet<String> = BTreeSet::new();
        for file in files {
            unique.insert(file.clone());
        }
        let nodes: Vec<GraphNode> = unique
            .into_iter()
            .map(|path| GraphNode {
                language: language_label(&path),
                directory: match path.rfind('/') {
                    Some(index) => path[..index].to_string(),
                    None => String::new(),
                },
                path,
            })
            .collect();
        let index: BTreeMap<String, usize> = nodes
            .iter()
            .enumerate()
            .map(|(position, node)| (node.path.clone(), position))
            .collect();

        let count = nodes.len();
        let mut graph = Self {
            nodes,
            index,
            edges: Vec::new(),
            outgoing: vec![Vec::new(); count],
            incoming: vec![Vec::new(); count],
        };

        for import in imports {
            if !matches!(
                import.status,
                ResolutionStatus::Resolved | ResolutionStatus::PartiallyResolved
            ) {
                continue;
            }
            let (Some(from), Some(to)) =
                (graph.index.get(&import.importer), import.target.as_ref())
            else {
                continue;
            };
            let Some(to_index) = graph.index.get(to) else {
                continue;
            };
            if graph.edges.iter().any(|edge| {
                edge.from == import.importer
                    && edge.to == *to
                    && edge.line == import.line
                    && edge.specifier == import.specifier
            }) {
                continue;
            }
            let edge_id = graph.edges.len();
            graph.edges.push(GraphEdge {
                from: import.importer.clone(),
                to: to.clone(),
                specifier: import.specifier.clone(),
                kind: import.import_kind.clone(),
                line: import.line,
                status: import.status,
            });
            graph.outgoing[*from].push(edge_id);
            graph.incoming[*to_index].push(edge_id);
        }

        graph
    }

    pub fn nodes(&self) -> &[GraphNode] {
        &self.nodes
    }

    pub fn edges(&self) -> &[GraphEdge] {
        &self.edges
    }

    pub fn node(&self, path: &str) -> Option<&GraphNode> {
        self.index.get(path).map(|position| &self.nodes[*position])
    }

    pub fn node_index(&self, path: &str) -> Option<usize> {
        self.index.get(path).copied()
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn edge_count(&self) -> usize {
        self.edges.len()
    }

    /// Outgoing edges of a file (what it imports).
    pub fn dependencies(&self, path: &str) -> Vec<&GraphEdge> {
        match self.index.get(path) {
            Some(position) => self.outgoing[*position]
                .iter()
                .map(|edge| &self.edges[*edge])
                .collect(),
            None => Vec::new(),
        }
    }

    /// Incoming edges of a file (what imports it).
    pub fn dependents(&self, path: &str) -> Vec<&GraphEdge> {
        match self.index.get(path) {
            Some(position) => self.incoming[*position]
                .iter()
                .map(|edge| &self.edges[*edge])
                .collect(),
            None => Vec::new(),
        }
    }

    fn adjacency(&self, outgoing: bool) -> Vec<Vec<usize>> {
        let mut adjacency = vec![Vec::new(); self.nodes.len()];
        for (position, edges) in if outgoing {
            &self.outgoing
        } else {
            &self.incoming
        }
        .iter()
        .enumerate()
        {
            for edge_id in edges {
                let edge = &self.edges[*edge_id];
                let other = if outgoing {
                    self.index.get(&edge.to).copied()
                } else {
                    self.index.get(&edge.from).copied()
                };
                if let Some(other) = other {
                    adjacency[position].push(other);
                }
            }
        }
        adjacency
    }

    /// All dependency cycles, sorted by size then path.
    pub fn cycles(&self) -> Vec<Cycle> {
        let outgoing = self.adjacency(true);
        let incoming = self.adjacency(false);
        let components = algorithms::strongly_connected_components(&outgoing, &incoming);
        let mut cycles: Vec<Cycle> = Vec::new();
        for component in components {
            if component.len() == 1 {
                let node = component[0];
                let self_loop = self.outgoing[node]
                    .iter()
                    .any(|edge| self.edges[*edge].to == self.nodes[node].path);
                if !self_loop {
                    continue;
                }
            }
            let mut files: Vec<String> = component
                .iter()
                .map(|position| self.nodes[*position].path.clone())
                .collect();
            files.sort();
            cycles.push(Cycle {
                size: files.len(),
                files,
            });
        }
        cycles.sort_by(|left, right| {
            left.size
                .cmp(&right.size)
                .then(left.files.cmp(&right.files))
        });
        cycles
    }

    /// Compute the blast radius of a change to one file.
    pub fn impact(&self, path: &str, max_depth: usize) -> ImpactReport {
        let empty = ImpactReport {
            root: path.to_string(),
            max_depth,
            direct_dependents: Vec::new(),
            transitive_dependents: Vec::new(),
            by_depth: BTreeMap::new(),
            cycles: Vec::new(),
            total_affected: 0,
        };
        let Some(origin) = self.index.get(path) else {
            return empty;
        };
        let incoming = self.adjacency(false);
        let distances = algorithms::bfs_within(*origin, &incoming, max_depth);

        let mut by_depth: BTreeMap<usize, Vec<String>> = BTreeMap::new();
        for (node, depth) in &distances {
            by_depth
                .entry(*depth)
                .or_default()
                .push(self.nodes[*node].path.clone());
        }
        for files in by_depth.values_mut() {
            files.sort();
        }

        let direct: Vec<String> = self
            .dependents(path)
            .iter()
            .map(|edge| edge.from.clone())
            .collect::<BTreeSet<String>>()
            .into_iter()
            .collect();
        let transitive: Vec<String> = by_depth
            .values()
            .flat_map(|files| files.iter().cloned())
            .collect::<BTreeSet<String>>()
            .into_iter()
            .collect();

        let affected: BTreeSet<&str> = transitive.iter().map(|file| file.as_str()).collect();
        let cycles: Vec<Cycle> = self
            .cycles()
            .into_iter()
            .filter(|cycle| {
                cycle
                    .files
                    .iter()
                    .any(|file| affected.contains(file.as_str()))
            })
            .collect();

        ImpactReport {
            root: path.to_string(),
            max_depth,
            direct_dependents: direct,
            total_affected: transitive.len(),
            transitive_dependents: transitive,
            by_depth,
            cycles,
        }
    }

    /// Subgraph within the given number of hops in either direction.
    pub fn neighborhood(&self, path: &str, depth: usize) -> Neighborhood {
        let Some(center) = self.index.get(path) else {
            return Neighborhood {
                center: path.to_string(),
                depth,
                ..Neighborhood::default()
            };
        };
        let mut selected: BTreeSet<usize> = BTreeSet::new();
        selected.insert(*center);
        for outgoing in [true, false] {
            let adjacency = self.adjacency(outgoing);
            for (node, _) in algorithms::bfs_within(*center, &adjacency, depth) {
                selected.insert(node);
            }
        }
        let nodes: Vec<String> = selected
            .iter()
            .map(|position| self.nodes[*position].path.clone())
            .collect();
        let edges: Vec<GraphEdge> = self
            .edges
            .iter()
            .filter(|edge| {
                let from = self.index.get(&edge.from).copied();
                let to = self.index.get(&edge.to).copied();
                match (from, to) {
                    (Some(from), Some(to)) => selected.contains(&from) && selected.contains(&to),
                    _ => false,
                }
            })
            .cloned()
            .collect();
        Neighborhood {
            center: path.to_string(),
            depth,
            nodes,
            edges,
        }
    }

    /// Aggregate measurements used by the overview screens.
    pub fn stats(&self) -> GraphStats {
        let roots = self
            .incoming
            .iter()
            .filter(|edges| edges.is_empty())
            .count();
        let leaves = self
            .outgoing
            .iter()
            .filter(|edges| edges.is_empty())
            .count();
        let average_out_degree = if self.nodes.is_empty() {
            0.0
        } else {
            self.edges.len() as f64 / self.nodes.len() as f64
        };
        GraphStats {
            nodes: self.nodes.len(),
            edges: self.edges.len(),
            roots,
            leaves,
            cycles: self.cycles().len(),
            average_out_degree,
        }
    }

    /// Files ordered by total degree (fan-in plus fan-out).
    pub fn hubs(&self, limit: usize) -> Vec<(String, usize, usize)> {
        let mut ranked: Vec<(String, usize, usize)> = self
            .nodes
            .iter()
            .enumerate()
            .map(|(position, node)| {
                (
                    node.path.clone(),
                    self.incoming[position].len(),
                    self.outgoing[position].len(),
                )
            })
            .collect();
        ranked.sort_by(|left, right| {
            (right.1 + right.2)
                .cmp(&(left.1 + left.2))
                .then_with(|| left.0.cmp(&right.0))
        });
        ranked.truncate(limit);
        ranked
    }

    /// Files that nothing depends on, ordered by path.
    pub fn entry_points(&self) -> Vec<String> {
        self.nodes
            .iter()
            .enumerate()
            .filter(|(position, _)| self.incoming[*position].is_empty())
            .map(|(_, node)| node.path.clone())
            .collect()
    }

    /// Files that neither import nor are imported, ordered by path.
    pub fn isolated_files(&self) -> Vec<String> {
        self.nodes
            .iter()
            .enumerate()
            .filter(|(position, _)| {
                self.incoming[*position].is_empty() && self.outgoing[*position].is_empty()
            })
            .map(|(_, node)| node.path.clone())
            .collect()
    }

    /// Serialize the graph for the frontend architecture view.
    pub fn to_snapshot(&self, max_nodes: usize) -> GraphSnapshot {
        let nodes: Vec<SnapshotNode> = self
            .nodes
            .iter()
            .enumerate()
            .take(max_nodes)
            .map(|(position, node)| SnapshotNode {
                id: node.path.clone(),
                label: node
                    .path
                    .rsplit('/')
                    .next()
                    .unwrap_or(&node.path)
                    .to_string(),
                directory: node.directory.clone(),
                language: node.language.clone(),
                in_degree: self.incoming[position].len(),
                out_degree: self.outgoing[position].len(),
            })
            .collect();
        let keep: BTreeSet<&str> = nodes.iter().map(|node| node.id.as_str()).collect();
        let edges: Vec<SnapshotEdge> = self
            .edges
            .iter()
            .filter(|edge| keep.contains(edge.from.as_str()) && keep.contains(edge.to.as_str()))
            .map(|edge| SnapshotEdge {
                source: edge.from.clone(),
                target: edge.to.clone(),
                kind: edge.kind.clone(),
                status: edge.status,
            })
            .collect();
        GraphSnapshot {
            nodes,
            edges,
            truncated: self.nodes.len() > max_nodes,
        }
    }
}

/// Node payload sent to the architecture view.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnapshotNode {
    pub id: String,
    pub label: String,
    pub directory: String,
    pub language: String,
    pub in_degree: usize,
    pub out_degree: usize,
}

/// Edge payload sent to the architecture view.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnapshotEdge {
    pub source: String,
    pub target: String,
    pub kind: String,
    pub status: ResolutionStatus,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GraphSnapshot {
    pub nodes: Vec<SnapshotNode>,
    pub edges: Vec<SnapshotEdge>,
    pub truncated: bool,
}

fn language_label(path: &str) -> String {
    Language::from_path(path).as_str().to_string()
}
