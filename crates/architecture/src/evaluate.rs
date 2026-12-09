//! Deterministic evaluation of an architecture policy against a dependency graph.
//!
//! Nothing here guesses: a violation always names the rule, the two files (or
//! file and package) involved and the concrete evidence path. Compliance is
//! `100 * (evaluated_rules - rules_with_violations) / evaluated_rules`, rounded
//! to one decimal; `path_exclusion` rules are configuration, not checks, and are
//! not counted. `[architecture] forbid_cycles` adds an implicit
//! `forbid_cycles` rule when the document declares none.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde::{Deserialize, Serialize};

use crate::policy::{Layer, Policy, Rule, RuleKind, Severity};

/// The dependency facts a policy is evaluated against.
///
/// Files are repository-relative paths. Edges point from the importer to the
/// imported file; external entries point from a file to a package name.
#[derive(Debug, Clone, Default)]
pub struct GraphInput {
    pub files: Vec<String>,
    pub edges: Vec<(String, String)>,
    pub external: Vec<(String, String)>,
}

/// One rule violation with its evidence.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Violation {
    pub rule_id: String,
    pub rule_name: String,
    pub rule_kind: String,
    pub severity: String,
    pub message: String,
    /// The entity the evidence starts at (a file, or the protected file).
    pub source: String,
    /// The entity it points at (a file or package); empty when not applicable.
    pub target: String,
    /// The concrete evidence path: files in dependency order, or the files
    /// that constitute the evidence for a metric rule.
    pub path: Vec<String>,
}

/// Violations per severity.
#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
pub struct SeverityCounts {
    pub errors: usize,
    pub warnings: usize,
    pub infos: usize,
}

/// One declared layer and how many files belong to it.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct LayerSummary {
    pub id: String,
    pub name: String,
    pub files: usize,
}

/// Aggregated dependencies between two layers (or `unassigned`) and how many
/// rule violations they carry.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct LayerEdge {
    pub source: String,
    pub target: String,
    pub edges: usize,
    pub violations: usize,
}

/// The deterministic result of one policy evaluation.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ComplianceReport {
    pub total_rules: usize,
    pub evaluated_rules: usize,
    pub compliance: f64,
    pub counts: SeverityCounts,
    pub violations: Vec<Violation>,
    pub layers: Vec<LayerSummary>,
    /// Aggregated edges between layers, including `unassigned`, with the
    /// number of violations recorded on each pair.
    pub layer_edges: Vec<LayerEdge>,
    /// Files matched by no layer (first 200, sorted), and the total.
    pub unassigned: Vec<String>,
    pub unassigned_total: usize,
}

impl ComplianceReport {
    pub fn passing(&self) -> bool {
        self.counts.errors == 0
    }
}

fn violation(
    rule: &Rule,
    source: &str,
    target: &str,
    path: Vec<String>,
    message: String,
) -> Violation {
    Violation {
        rule_id: rule.id.clone(),
        rule_name: rule.name.clone(),
        rule_kind: rule.kind.as_str().to_string(),
        severity: rule.severity.as_str().to_string(),
        message,
        source: source.to_string(),
        target: target.to_string(),
        path,
    }
}

/// Evaluates a policy. The input is trusted to be an already indexed graph.
pub fn evaluate(policy: &Policy, graph: &GraphInput) -> ComplianceReport {
    let mut rules: Vec<Rule> = policy.rules.clone();
    if policy.architecture.forbid_cycles
        && !rules.iter().any(|rule| rule.kind == RuleKind::ForbidCycles)
    {
        rules.push(Rule {
            id: "architecture.forbid_cycles".to_string(),
            name: "Dependency cycles".to_string(),
            kind: RuleKind::ForbidCycles,
            from: Vec::new(),
            to: Vec::new(),
            paths: Vec::new(),
            max: None,
            severity: Severity::Error,
            reason: Some("enabled by [architecture] forbid_cycles".to_string()),
            exceptions: Vec::new(),
        });
    }

    let exclusions: Vec<&str> = rules
        .iter()
        .filter(|rule| rule.kind == RuleKind::PathExclusion)
        .flat_map(|rule| rule.paths.iter().map(String::as_str))
        .collect();
    let excluded = |path: &str| {
        exclusions
            .iter()
            .any(|pattern| codecursor_scanner::gitignore::glob_match(pattern, path))
    };

    let files: Vec<&str> = graph
        .files
        .iter()
        .map(String::as_str)
        .filter(|path| !excluded(path))
        .collect();
    let edges: Vec<(&str, &str)> = graph
        .edges
        .iter()
        .filter(|(source, target)| !excluded(source) && !excluded(target))
        .map(|(source, target)| (source.as_str(), target.as_str()))
        .collect();
    let external: Vec<(&str, &str)> = graph
        .external
        .iter()
        .filter(|(file, _)| !excluded(file))
        .map(|(file, package)| (file.as_str(), package.as_str()))
        .collect();

    let layer_of =
        |path: &str| -> Option<&Layer> { policy.layers.iter().find(|layer| layer.matches(path)) };
    let in_scope = |rule: &Rule, path: &str| -> bool {
        rule.from.is_empty()
            || layer_of(path)
                .map(|layer| rule.from.iter().any(|id| id == &layer.id))
                .unwrap_or(false)
    };

    let mut violations: Vec<Violation> = Vec::new();

    for rule in &rules {
        match rule.kind {
            RuleKind::ForbiddenDependency => {
                for (source, target) in &edges {
                    let (Some(from), Some(to)) = (layer_of(source), layer_of(target)) else {
                        continue;
                    };
                    if rule.from.contains(&from.id) && rule.to.contains(&to.id) {
                        violations.push(violation(
                            rule,
                            source,
                            target,
                            vec![source.to_string(), target.to_string()],
                            format!(
                                "`{}` ({}) must not depend on `{}` ({})",
                                source, from.id, target, to.id
                            ),
                        ));
                    }
                }
            }
            RuleKind::AllowedDependency => {
                for (source, target) in &edges {
                    let Some(from) = layer_of(source) else {
                        continue;
                    };
                    if !rule.from.contains(&from.id) {
                        continue;
                    }
                    match layer_of(target) {
                        Some(to) if rule.to.contains(&to.id) => {}
                        Some(to) => violations.push(violation(
                            rule,
                            source,
                            target,
                            vec![source.to_string(), target.to_string()],
                            format!(
                                "`{}` ({}) may only depend on {:?}, not `{}` ({})",
                                source, from.id, rule.to, target, to.id
                            ),
                        )),
                        None => violations.push(violation(
                            rule,
                            source,
                            target,
                            vec![source.to_string(), target.to_string()],
                            format!(
                                "`{}` ({}) depends on `{}`, which belongs to no layer",
                                source, from.id, target
                            ),
                        )),
                    }
                }
            }
            RuleKind::LayerDirection => {
                for (source, target) in &edges {
                    let (Some(from), Some(to)) = (layer_of(source), layer_of(target)) else {
                        continue;
                    };
                    let Some(source_index) = rule.from.iter().position(|id| id == &from.id) else {
                        continue;
                    };
                    let Some(target_index) = rule.from.iter().position(|id| id == &to.id) else {
                        continue;
                    };
                    if target_index < source_index {
                        violations.push(violation(
                            rule,
                            source,
                            target,
                            vec![source.to_string(), target.to_string()],
                            format!(
                                "`{}` ({}) depends on `{}` ({}), which is higher in the declared direction {:?}",
                                source, from.id, target, to.id, rule.from
                            ),
                        ));
                    }
                }
            }
            RuleKind::ForbidCycles => {
                for cycle in cycles(&edges) {
                    let source = cycle.first().cloned().unwrap_or_default();
                    let target = cycle.get(1).cloned().unwrap_or_else(|| source.clone());
                    violations.push(violation(
                        rule,
                        &source,
                        &target,
                        cycle.clone(),
                        format!("dependency cycle across {} file(s)", cycle.len()),
                    ));
                }
            }
            RuleKind::RestrictedExternal => {
                for (file, package) in &external {
                    if rule
                        .paths
                        .iter()
                        .any(|pattern| codecursor_scanner::gitignore::glob_match(pattern, package))
                    {
                        violations.push(violation(
                            rule,
                            file,
                            package,
                            vec![file.to_string(), package.to_string()],
                            format!("`{}` consumes restricted dependency `{}`", file, package),
                        ));
                    }
                }
            }
            RuleKind::MaxFanIn => {
                let max = rule.max.unwrap_or(u32::MAX);
                for (file, importers) in degree(&edges, true) {
                    if importers.len() as u32 <= max || !in_scope(rule, file) {
                        continue;
                    }
                    let mut path: Vec<String> = importers
                        .iter()
                        .take(8)
                        .map(|item| item.to_string())
                        .collect();
                    path.push(file.to_string());
                    violations.push(violation(
                        rule,
                        file,
                        "",
                        path,
                        format!(
                            "`{}` is imported by {} files (max {})",
                            file,
                            importers.len(),
                            max
                        ),
                    ));
                }
            }
            RuleKind::MaxFanOut => {
                let max = rule.max.unwrap_or(u32::MAX);
                for (file, imported) in degree(&edges, false) {
                    if imported.len() as u32 <= max || !in_scope(rule, file) {
                        continue;
                    }
                    let mut path = vec![file.to_string()];
                    path.extend(imported.iter().take(8).map(|item| item.to_string()));
                    violations.push(violation(
                        rule,
                        file,
                        "",
                        path,
                        format!("`{}` imports {} files (max {})", file, imported.len(), max),
                    ));
                }
            }
            RuleKind::ProtectedModule => {
                for (source, target) in &edges {
                    let Some(to) = layer_of(target) else {
                        continue;
                    };
                    if !rule.to.contains(&to.id) {
                        continue;
                    }
                    let allowed = layer_of(source)
                        .map(|layer| rule.from.contains(&layer.id))
                        .unwrap_or(false);
                    if !allowed {
                        violations.push(violation(
                            rule,
                            source,
                            target,
                            vec![source.to_string(), target.to_string()],
                            format!(
                                "`{}` must not import protected module `{}` (layer {})",
                                source, target, to.id
                            ),
                        ));
                    }
                }
            }
            RuleKind::PathExclusion => {}
        }
    }

    // Exceptions are globs over the evidence paths. They remove a violation,
    // never add one, and an exception on a rule cannot silence another rule.
    if rules.iter().any(|rule| !rule.exceptions.is_empty()) {
        violations.retain(
            |entry| match rules.iter().find(|rule| rule.id == entry.rule_id) {
                Some(rule) if !rule.exceptions.is_empty() => {
                    !rule.exceptions.iter().any(|pattern| {
                        codecursor_scanner::gitignore::glob_match(pattern, &entry.source)
                            || codecursor_scanner::gitignore::glob_match(pattern, &entry.target)
                    })
                }
                _ => true,
            },
        );
    }

    let evaluated_rules = rules
        .iter()
        .filter(|rule| rule.kind != RuleKind::PathExclusion)
        .count();
    let failing: BTreeSet<&str> = violations
        .iter()
        .map(|entry| entry.rule_id.as_str())
        .collect();
    let failing = failing.len().min(evaluated_rules);
    let compliance = if evaluated_rules == 0 {
        100.0
    } else {
        (((evaluated_rules - failing) as f64) * 1000.0 / evaluated_rules as f64).round() / 10.0
    };

    let mut counts = SeverityCounts::default();
    for entry in &violations {
        match entry.severity.as_str() {
            "error" => counts.errors += 1,
            "warning" => counts.warnings += 1,
            _ => counts.infos += 1,
        }
    }

    let layers: Vec<LayerSummary> = policy
        .layers
        .iter()
        .map(|layer| LayerSummary {
            id: layer.id.clone(),
            name: layer.label().to_string(),
            files: files
                .iter()
                .filter(|path| {
                    layer_of(path)
                        .map(|found| found.id == layer.id)
                        .unwrap_or(false)
                })
                .count(),
        })
        .collect();

    let unassigned_all: Vec<String> = {
        let mut list: Vec<String> = files
            .iter()
            .filter(|path| layer_of(path).is_none())
            .map(|path| path.to_string())
            .collect();
        list.sort();
        list
    };
    let unassigned_total = unassigned_all.len();
    let unassigned: Vec<String> = unassigned_all.into_iter().take(200).collect();

    let layer_name = |path: &str| -> String {
        layer_of(path)
            .map(|layer| layer.id.clone())
            .unwrap_or_else(|| "unassigned".to_string())
    };
    let mut pairs: BTreeMap<(String, String), (usize, usize)> = BTreeMap::new();
    for (source, target) in &edges {
        let entry = pairs
            .entry((layer_name(source), layer_name(target)))
            .or_insert((0, 0));
        entry.0 += 1;
    }
    for entry in &violations {
        let pair = (layer_name(&entry.source), layer_name(&entry.target));
        if let Some(slot) = pairs.get_mut(&pair) {
            slot.1 += 1;
        } else {
            pairs.insert(pair, (0, 1));
        }
    }
    let layer_edges: Vec<LayerEdge> = pairs
        .into_iter()
        .map(|((source, target), (edges, violations))| LayerEdge {
            source,
            target,
            edges,
            violations,
        })
        .collect();

    ComplianceReport {
        total_rules: rules.len(),
        evaluated_rules,
        compliance,
        counts,
        violations,
        layers,
        layer_edges,
        unassigned,
        unassigned_total,
    }
}

/// Strongly connected components of a directed edge list (a self loop counts),
/// as sorted file groups. Shared with drift comparisons so cycle identity is
/// computed in one place.
pub fn cycle_groups(edges: &[(String, String)]) -> Vec<Vec<String>> {
    let borrowed: Vec<(&str, &str)> = edges
        .iter()
        .map(|(source, target)| (source.as_str(), target.as_str()))
        .collect();
    cycles(&borrowed)
}

/// In- or out-degree per node, excluding self edges.
fn degree<'a>(
    edges: &[(&'a str, &'a str)],
    incoming: bool,
) -> BTreeMap<&'a str, BTreeSet<&'a str>> {
    let mut map: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for (source, target) in edges {
        if source == target {
            continue;
        }
        if incoming {
            map.entry(target).or_default().insert(source);
        } else {
            map.entry(source).or_default().insert(target);
        }
    }
    map
}

/// Strongly connected components with more than one member, or a self loop.
/// Iterative (no recursion) so a deep graph cannot overflow the stack.
fn cycles(edges: &[(&str, &str)]) -> Vec<Vec<String>> {
    let mut names: BTreeSet<&str> = BTreeSet::new();
    for (source, target) in edges {
        names.insert(source);
        names.insert(target);
    }
    let names: Vec<&str> = names.into_iter().collect();
    let index: HashMap<&str, usize> = names
        .iter()
        .enumerate()
        .map(|(slot, name)| (*name, slot))
        .collect();
    let count = names.len();
    let mut adjacency = vec![Vec::new(); count];
    let mut reverse = vec![Vec::new(); count];
    for (source, target) in edges {
        let (from, to) = (index[source], index[target]);
        adjacency[from].push(to);
        reverse[to].push(from);
    }

    // First pass: finishing order.
    let mut visited = vec![false; count];
    let mut order = Vec::with_capacity(count);
    for start in 0..count {
        if visited[start] {
            continue;
        }
        visited[start] = true;
        let mut stack = vec![(start, 0usize)];
        while let Some((node, next)) = stack.last_mut() {
            if *next < adjacency[*node].len() {
                let child = adjacency[*node][*next];
                *next += 1;
                if !visited[child] {
                    visited[child] = true;
                    stack.push((child, 0));
                }
            } else {
                order.push(*node);
                stack.pop();
            }
        }
    }

    // Second pass: components on the reverse graph.
    let mut component = vec![usize::MAX; count];
    let mut found: Vec<Vec<String>> = Vec::new();
    for start in order.into_iter().rev() {
        if component[start] != usize::MAX {
            continue;
        }
        let id = found.len();
        let mut members = Vec::new();
        let mut stack = vec![start];
        component[start] = id;
        while let Some(node) = stack.pop() {
            members.push(names[node].to_string());
            for child in &reverse[node] {
                if component[*child] == usize::MAX {
                    component[*child] = id;
                    stack.push(*child);
                }
            }
        }
        let self_loop = members.len() == 1
            && adjacency[index[members[0].as_str()]].contains(&index[members[0].as_str()]);
        if members.len() > 1 || self_loop {
            members.sort();
            found.push(members);
        }
    }
    found.sort();
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::policy::parse_policy;

    fn graph(files: &[&str], edges: &[(&str, &str)]) -> GraphInput {
        GraphInput {
            files: files.iter().map(|path| path.to_string()).collect(),
            edges: edges
                .iter()
                .map(|(source, target)| (source.to_string(), target.to_string()))
                .collect(),
            external: Vec::new(),
        }
    }

    fn policy(text: &str) -> Policy {
        let document = parse_policy(text);
        assert!(document.valid(), "{:?}", document.diagnostics);
        document.policy.expect("parsed")
    }

    const LAYERS: &str = r#"
[[layers]]
id = "ui"
patterns = ["src/ui/**"]

[[layers]]
id = "domain"
patterns = ["src/domain/**"]

[[layers]]
id = "infra"
patterns = ["src/infra/**"]
"#;

    #[test]
    fn forbidden_dependency_names_the_violating_edge() {
        let policy = policy(&format!(
            "[architecture]\nversion = 1\nforbid_cycles = false\n{LAYERS}\n[[rules]]\nid = \"no-ui-infra\"\nname = \"UI isolation\"\ntype = \"forbidden_dependency\"\nfrom = [\"ui\"]\nto = [\"infra\"]\n"
        ));
        let report = evaluate(
            &policy,
            &graph(
                &["src/ui/app.ts", "src/infra/db.ts", "src/domain/model.ts"],
                &[
                    ("src/ui/app.ts", "src/infra/db.ts"),
                    ("src/ui/app.ts", "src/domain/model.ts"),
                ],
            ),
        );
        assert_eq!(report.violations.len(), 1);
        let entry = &report.violations[0];
        assert_eq!(entry.rule_id, "no-ui-infra");
        assert_eq!(entry.path, vec!["src/ui/app.ts", "src/infra/db.ts"]);
        assert_eq!(report.counts.errors, 1);
        assert_eq!(report.compliance, 0.0);
    }

    #[test]
    fn layer_direction_flags_upward_dependencies() {
        let policy = policy(&format!(
            "[architecture]\nversion = 1\nforbid_cycles = false\n{LAYERS}\n[[rules]]\nid = \"direction\"\nname = \"Direction\"\ntype = \"layer_direction\"\nfrom = [\"ui\", \"domain\", \"infra\"]\n"
        ));
        let report = evaluate(
            &policy,
            &graph(
                &["src/ui/app.ts", "src/infra/db.ts"],
                &[("src/infra/db.ts", "src/ui/app.ts")],
            ),
        );
        assert_eq!(report.violations.len(), 1);
        assert_eq!(
            report.violations[0].path,
            vec!["src/infra/db.ts", "src/ui/app.ts"]
        );
    }

    #[test]
    fn cycles_are_detected_once_per_component() {
        let policy = policy(&format!(
            "[architecture]\nversion = 1\n{LAYERS}\n[[rules]]\nid = \"no-cycles\"\nname = \"No cycles\"\ntype = \"forbid_cycles\"\n"
        ));
        let report = evaluate(
            &policy,
            &graph(
                &["a.ts", "b.ts", "c.ts"],
                &[("a.ts", "b.ts"), ("b.ts", "a.ts"), ("b.ts", "c.ts")],
            ),
        );
        assert_eq!(
            report.violations.len(),
            1,
            "a and b form one cycle; c is not in it"
        );
        assert_eq!(report.violations[0].path, vec!["a.ts", "b.ts"]);
    }

    #[test]
    fn fan_in_and_fan_out_are_bounded() {
        let policy = policy(&format!(
            "[architecture]\nversion = 1\nforbid_cycles = false\n{LAYERS}\n[[rules]]\nid = \"fan-in\"\nname = \"Fan in\"\ntype = \"max_fan_in\"\nmax = 1\n\n[[rules]]\nid = \"fan-out\"\nname = \"Fan out\"\ntype = \"max_fan_out\"\nmax = 1\n"
        ));
        let report = evaluate(
            &policy,
            &graph(
                &["a.ts", "b.ts", "c.ts"],
                &[("a.ts", "c.ts"), ("b.ts", "c.ts"), ("a.ts", "b.ts")],
            ),
        );
        let fan_in: Vec<_> = report
            .violations
            .iter()
            .filter(|entry| entry.rule_id == "fan-in")
            .collect();
        assert_eq!(fan_in.len(), 1);
        assert_eq!(fan_in[0].source, "c.ts");
        let fan_out: Vec<_> = report
            .violations
            .iter()
            .filter(|entry| entry.rule_id == "fan-out")
            .collect();
        assert_eq!(fan_out.len(), 1);
        assert_eq!(fan_out[0].source, "a.ts");
    }

    #[test]
    fn protected_modules_reject_unlisted_importers() {
        let policy = policy(&format!(
            "[architecture]\nversion = 1\nforbid_cycles = false\n{LAYERS}\n[[rules]]\nid = \"protect-domain\"\nname = \"Protect domain\"\ntype = \"protected_module\"\nfrom = [\"ui\"]\nto = [\"domain\"]\n"
        ));
        let report = evaluate(
            &policy,
            &graph(
                &["src/ui/app.ts", "src/infra/db.ts", "src/domain/model.ts"],
                &[
                    ("src/ui/app.ts", "src/domain/model.ts"),
                    ("src/infra/db.ts", "src/domain/model.ts"),
                ],
            ),
        );
        assert_eq!(report.violations.len(), 1);
        assert_eq!(report.violations[0].source, "src/infra/db.ts");
    }

    #[test]
    fn restricted_external_and_path_exclusions_apply() {
        let policy = policy(&format!(
            "[architecture]\nversion = 1\nforbid_cycles = false\n{LAYERS}\n[[rules]]\nid = \"exclude-generated\"\nname = \"Exclude generated\"\ntype = \"path_exclusion\"\npaths = [\"generated/**\"]\n\n[[rules]]\nid = \"no-legacy-http\"\nname = \"No legacy HTTP\"\ntype = \"restricted_external\"\npaths = [\"legacy-http\"]\n"
        ));
        let mut input = graph(&["src/ui/app.ts", "generated/client.ts"], &[]);
        input.external = vec![
            ("src/ui/app.ts".into(), "legacy-http".into()),
            ("generated/client.ts".into(), "legacy-http".into()),
        ];
        let report = evaluate(&policy, &input);
        assert_eq!(report.violations.len(), 1, "generated files are excluded");
        assert_eq!(report.violations[0].target, "legacy-http");
    }

    #[test]
    fn compliance_counts_rules_not_violations() {
        let policy = policy(&format!(
            "[architecture]\nversion = 1\nforbid_cycles = false\n{LAYERS}\n[[rules]]\nid = \"one\"\nname = \"One\"\ntype = \"forbidden_dependency\"\nfrom = [\"ui\"]\nto = [\"infra\"]\n\n[[rules]]\nid = \"two\"\nname = \"Two\"\ntype = \"forbidden_dependency\"\nfrom = [\"domain\"]\nto = [\"infra\"]\n"
        ));
        let report = evaluate(
            &policy,
            &graph(
                &["src/ui/app.ts", "src/domain/model.ts", "src/infra/db.ts"],
                &[("src/ui/app.ts", "src/infra/db.ts")],
            ),
        );
        assert_eq!(report.evaluated_rules, 2);
        assert_eq!(report.compliance, 50.0, "one of two rules fails");
    }

    #[test]
    fn rule_exceptions_remove_matching_violations() {
        let base = format!(
            "[architecture]\nversion = 1\nforbid_cycles = false\n{LAYERS}\n[[rules]]\nid = \"no-ui-infra\"\nname = \"UI isolation\"\ntype = \"forbidden_dependency\"\nfrom = [\"ui\"]\nto = [\"infra\"]\n"
        );
        let input = graph(
            &["src/ui/app.ts", "src/infra/db.ts"],
            &[("src/ui/app.ts", "src/infra/db.ts")],
        );
        assert_eq!(evaluate(&policy(&base), &input).violations.len(), 1);
        let unrelated = policy(&(base.clone() + "exceptions = [\"src/ui/generated/**\"]\n"));
        assert_eq!(evaluate(&unrelated, &input).violations.len(), 1);
        let excepted = policy(&(base + "exceptions = [\"src/ui/**\"]\n"));
        assert!(evaluate(&excepted, &input).violations.is_empty());
    }

    #[test]
    fn aggregates_layer_edges_and_unassigned_files() {
        let policy = policy(&format!(
            "[architecture]\nversion = 1\nforbid_cycles = false\n{LAYERS}\n[[rules]]\nid = \"no-ui-infra\"\nname = \"UI isolation\"\ntype = \"forbidden_dependency\"\nfrom = [\"ui\"]\nto = [\"infra\"]\n"
        ));
        let report = evaluate(
            &policy,
            &graph(
                &["src/ui/app.ts", "src/infra/db.ts", "loose.ts"],
                &[("src/ui/app.ts", "src/infra/db.ts")],
            ),
        );
        let pair = report
            .layer_edges
            .iter()
            .find(|edge| edge.source == "ui" && edge.target == "infra")
            .expect("layer pair");
        assert_eq!(pair.edges, 1);
        assert_eq!(pair.violations, 1);
        assert_eq!(report.unassigned, vec!["loose.ts".to_string()]);
        assert_eq!(report.unassigned_total, 1);
    }

    #[test]
    fn the_header_adds_an_implicit_cycle_rule() {
        let policy =
            policy("[architecture]\nversion = 1\nenforce_layers = false\nforbid_cycles = true\n");
        let report = evaluate(
            &policy,
            &graph(&["a.ts", "b.ts"], &[("a.ts", "b.ts"), ("b.ts", "a.ts")]),
        );
        assert_eq!(report.total_rules, 1);
        assert_eq!(report.violations[0].rule_id, "architecture.forbid_cycles");
    }
}
