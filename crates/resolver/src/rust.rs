//! Resolution rules for Rust use declarations.

use crate::path::{crate_root_for, parent_dir};
use crate::{Attempt, ModuleIndex};

/// Resolve a Rust use path such as "crate::graph::Graph".
pub fn resolve(index: &ModuleIndex, importer: &str, specifier: &str) -> Attempt {
    let cleaned = specifier.trim_end_matches("::");
    let segments: Vec<&str> = cleaned
        .split("::")
        .filter(|part| !part.is_empty())
        .collect();
    let Some(first) = segments.first() else {
        return Attempt::unresolved("empty use path");
    };

    match *first {
        "std" | "core" | "alloc" => {
            Attempt::external(first.to_string(), "Rust standard library crate")
        }
        "crate" => {
            let Some(root) = crate_root_for(importer, |path| index.has_file(path)) else {
                return Attempt::unresolved("crate root not found for this module");
            };
            resolve_module_path(index, &join_segments(&root, &segments[1..]))
        }
        "self" => {
            let base = parent_dir(importer);
            resolve_module_path(index, &join_segments(&base, &segments[1..]))
        }
        "super" => {
            let mut cursor = 0usize;
            while cursor < segments.len() && segments[cursor] == "super" {
                cursor += 1;
            }
            let mut parent = parent_dir(importer);
            let steps = if is_module_file(importer) {
                cursor
            } else {
                cursor.saturating_sub(1)
            };
            for _ in 0..steps {
                parent = parent_dir(&parent);
            }
            resolve_module_path(index, &join_segments(&parent, &segments[cursor..]))
        }
        other => match index.workspace_crate(other) {
            Some(root) => {
                if segments.len() == 1 {
                    let lib = if root.is_empty() {
                        "lib.rs".to_string()
                    } else {
                        format!("{root}/lib.rs")
                    };
                    if index.has_file(&lib) {
                        Attempt::resolved(lib, format!("workspace crate {}", other))
                    } else {
                        Attempt::unresolved(format!("workspace crate {} has no lib.rs", other))
                    }
                } else {
                    resolve_module_path(index, &join_segments(root, &segments[1..]))
                }
            }
            None => Attempt::external(other.to_string(), format!("external crate {}", other)),
        },
    }
}

fn is_module_file(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    name == "mod.rs" || name == "lib.rs" || name == "main.rs"
}

fn join_segments(base: &str, rest: &[&str]) -> String {
    let mut out = base.to_string();
    for segment in rest {
        if !out.is_empty() {
            out.push('/');
        }
        out.push_str(segment);
    }
    out
}

fn resolve_module_path(index: &ModuleIndex, path: &str) -> Attempt {
    if path.is_empty() {
        return Attempt::unresolved("use path has no module component");
    }

    let mut probes: Vec<(usize, String, String)> = Vec::new();
    let mut current = path.to_string();
    loop {
        let file = format!("{}.rs", current);
        if index.has_file(&file) {
            probes.push((0, file, format!("module file {}.rs", current)));
        }
        let module = format!("{}/mod.rs", current);
        if index.has_file(&module) {
            probes.push((0, module, format!("module directory {}/mod.rs", current)));
        }
        if !probes.is_empty() {
            break;
        }
        let Some((head, _)) = current.rsplit_once('/') else {
            break;
        };
        if head.is_empty() {
            break;
        }
        current = head.to_string();
    }

    if probes.is_empty() {
        return Attempt::unresolved(format!(
            "no module file found for {} (checked .rs and /mod.rs)",
            path.replace('/', "::")
        ));
    }
    if probes.len() > 1 {
        let mut candidates: Vec<String> = probes.iter().map(|probe| probe.1.clone()).collect();
        candidates.sort();
        return Attempt::ambiguous(
            candidates,
            "both a module file and a module directory exist",
        );
    }
    Attempt::resolved(probes[0].1.clone(), probes[0].2.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use codecursor_core::ResolutionStatus;

    fn index(paths: &[&str]) -> ModuleIndex {
        ModuleIndex::build(paths.iter().map(|path| path.to_string()))
    }

    fn repo() -> ModuleIndex {
        index(&[
            "crates/graph/src/lib.rs",
            "crates/graph/src/graph.rs",
            "crates/graph/src/algo/mod.rs",
            "crates/graph/src/algo/bfs.rs",
            "crates/graph/src/model.rs",
        ])
    }

    #[test]
    fn resolves_crate_relative_modules() {
        let attempt = resolve(&repo(), "crates/graph/src/lib.rs", "crate::graph::Graph");
        assert_eq!(attempt.target.as_deref(), Some("crates/graph/src/graph.rs"));
        assert_eq!(attempt.status, Some(ResolutionStatus::Resolved));
    }

    #[test]
    fn resolves_nested_module_directories() {
        let attempt = resolve(&repo(), "crates/graph/src/lib.rs", "crate::algo::bfs::Bfs");
        assert_eq!(
            attempt.target.as_deref(),
            Some("crates/graph/src/algo/bfs.rs")
        );
    }

    #[test]
    fn resolves_parent_relative_use_paths() {
        let attempt = resolve(
            &repo(),
            "crates/graph/src/algo/bfs.rs",
            "super::super::model::Node",
        );
        assert_eq!(attempt.target.as_deref(), Some("crates/graph/src/model.rs"));
    }

    #[test]
    fn resolves_self_relative_use_paths() {
        let attempt = resolve(&repo(), "crates/graph/src/graph.rs", "self::Node");
        assert_eq!(attempt.status, Some(ResolutionStatus::Unresolved));
    }

    #[test]
    fn classifies_std_as_external() {
        let attempt = resolve(
            &repo(),
            "crates/graph/src/lib.rs",
            "std::collections::HashMap",
        );
        assert_eq!(attempt.status, Some(ResolutionStatus::External));
        assert_eq!(attempt.package.as_deref(), Some("std"));
    }

    #[test]
    fn resolves_workspace_crates_to_their_source() {
        let mut crates = std::collections::BTreeMap::new();
        crates.insert("codecursor_core".to_string(), "crates/core/src".to_string());
        let index = ModuleIndex::build(
            [
                "crates/core/src/lib.rs",
                "crates/core/src/model.rs",
                "crates/app/src/main.rs",
            ]
            .iter()
            .map(|path| path.to_string()),
        )
        .with_workspace_crates(crates);

        let module = resolve(
            &index,
            "crates/app/src/main.rs",
            "codecursor_core::model::Repository",
        );
        assert_eq!(module.status, Some(ResolutionStatus::Resolved));
        assert_eq!(module.target.as_deref(), Some("crates/core/src/model.rs"));

        let root = resolve(&index, "crates/app/src/main.rs", "codecursor_core");
        assert_eq!(root.target.as_deref(), Some("crates/core/src/lib.rs"));

        let external = resolve(&index, "crates/app/src/main.rs", "serde::Serialize");
        assert_eq!(external.status, Some(ResolutionStatus::External));
    }

    #[test]
    fn classifies_third_party_crates_as_external() {
        let attempt = resolve(&repo(), "crates/graph/src/lib.rs", "serde::Serialize");
        assert_eq!(attempt.status, Some(ResolutionStatus::External));
        assert_eq!(attempt.package.as_deref(), Some("serde"));
    }

    #[test]
    fn reports_missing_modules_as_unresolved() {
        let attempt = resolve(&repo(), "crates/graph/src/lib.rs", "crate::missing::Thing");
        assert_eq!(attempt.status, Some(ResolutionStatus::Unresolved));
    }
}
