use codecursor_core::ResolutionStatus;
use codecursor_graph::DependencyGraph;
use codecursor_resolver::ResolvedImport;

fn import(importer: &str, target: &str, line: u32) -> ResolvedImport {
    ResolvedImport {
        importer: importer.to_string(),
        specifier: target.to_string(),
        line,
        import_kind: "static".to_string(),
        status: ResolutionStatus::Resolved,
        target: Some(target.to_string()),
        package: None,
        names: Vec::new(),
        detail: "fixture".to_string(),
    }
}

fn files() -> Vec<String> {
    ["a.ts", "b.ts", "c.ts", "d.ts", "e.ts"]
        .iter()
        .map(|path| path.to_string())
        .collect()
}

fn fixture() -> DependencyGraph {
    let mut imports = vec![
        import("a.ts", "b.ts", 1),
        import("b.ts", "c.ts", 2),
        import("c.ts", "a.ts", 3),
        import("d.ts", "b.ts", 4),
    ];
    // Unresolved and external imports must never create edges.
    imports.push(ResolvedImport {
        importer: "a.ts".into(),
        specifier: "react".into(),
        line: 9,
        import_kind: "static".into(),
        status: ResolutionStatus::External,
        target: None,
        package: Some("react".into()),
        names: Vec::new(),
        detail: "external".into(),
    });
    imports.push(ResolvedImport {
        importer: "b.ts".into(),
        specifier: "./missing".into(),
        line: 10,
        import_kind: "static".into(),
        status: ResolutionStatus::Unresolved,
        target: None,
        package: None,
        names: Vec::new(),
        detail: "missing".into(),
    });
    DependencyGraph::build(&files(), &imports)
}

#[test]
fn builds_nodes_and_only_resolved_edges() {
    let graph = fixture();
    assert_eq!(graph.node_count(), 5);
    assert_eq!(graph.edge_count(), 4);
    let dependencies: Vec<&str> = graph
        .dependencies("a.ts")
        .iter()
        .map(|edge| edge.to.as_str())
        .collect();
    assert_eq!(dependencies, vec!["b.ts"]);
}

#[test]
fn reports_dependents_in_both_directions() {
    let graph = fixture();
    let mut dependents: Vec<&str> = graph
        .dependents("b.ts")
        .iter()
        .map(|edge| edge.from.as_str())
        .collect();
    dependents.sort();
    assert_eq!(dependents, vec!["a.ts", "d.ts"]);
    assert!(graph.dependents("missing.ts").is_empty());
    assert!(graph.dependencies("missing.ts").is_empty());
}

#[test]
fn detects_cycles() {
    let graph = fixture();
    let cycles = graph.cycles();
    assert_eq!(cycles.len(), 1);
    assert_eq!(cycles[0].size, 3);
    assert_eq!(cycles[0].files, vec!["a.ts", "b.ts", "c.ts"]);
}

#[test]
fn computes_impact_at_multiple_depths() {
    let graph = fixture();
    let full = graph.impact("c.ts", 10);
    assert_eq!(full.direct_dependents, vec!["b.ts"]);
    assert_eq!(full.total_affected, 3);
    assert_eq!(full.by_depth.get(&1).unwrap(), &vec!["b.ts".to_string()]);
    assert_eq!(
        full.by_depth.get(&2).unwrap(),
        &vec!["a.ts".to_string(), "d.ts".to_string()]
    );
    assert_eq!(full.cycles.len(), 1);

    let shallow = graph.impact("c.ts", 1);
    assert_eq!(shallow.total_affected, 1);

    let unknown = graph.impact("missing.ts", 5);
    assert_eq!(unknown.total_affected, 0);
}

#[test]
fn summarizes_graph_health() {
    let graph = fixture();
    let stats = graph.stats();
    assert_eq!(stats.nodes, 5);
    assert_eq!(stats.edges, 4);
    assert_eq!(stats.roots, 2);
    assert_eq!(stats.leaves, 1);
    assert_eq!(stats.cycles, 1);
    assert!(stats.average_out_degree > 0.7 && stats.average_out_degree < 0.9);

    let hubs = graph.hubs(2);
    assert_eq!(hubs.len(), 2);
    assert_eq!(hubs[0], ("b.ts".to_string(), 2, 1));
    assert_eq!(
        graph.entry_points(),
        vec!["d.ts".to_string(), "e.ts".to_string()]
    );
    assert_eq!(graph.isolated_files(), vec!["e.ts".to_string()]);
}

#[test]
fn extracts_bounded_neighborhoods() {
    let graph = fixture();
    let neighborhood = graph.neighborhood("b.ts", 1);
    assert_eq!(
        neighborhood.nodes,
        vec![
            "a.ts".to_string(),
            "b.ts".to_string(),
            "c.ts".to_string(),
            "d.ts".to_string()
        ]
    );
    assert_eq!(neighborhood.edges.len(), 4);
}

#[test]
fn serializes_architecture_snapshot() {
    let graph = fixture();
    let snapshot = graph.to_snapshot(10);
    assert_eq!(snapshot.nodes.len(), 5);
    assert_eq!(snapshot.edges.len(), 4);
    assert!(!snapshot.truncated);
    let node = snapshot
        .nodes
        .iter()
        .find(|node| node.id == "b.ts")
        .unwrap();
    assert_eq!(node.label, "b.ts");
    assert_eq!(node.in_degree, 2);
    assert_eq!(node.out_degree, 1);
    assert_eq!(node.language, "typescript");

    let limited = graph.to_snapshot(3);
    assert_eq!(limited.nodes.len(), 3);
    assert!(limited.truncated);
}
