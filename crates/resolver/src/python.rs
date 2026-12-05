//! Resolution rules for Python imports.

use crate::path::{join, parent_dir};
use crate::{Attempt, ModuleIndex};

/// Resolve a Python import specifier such as "app.models" or "..shared".
pub fn resolve(index: &ModuleIndex, importer: &str, specifier: &str) -> Attempt {
    let dots = specifier.chars().take_while(|c| *c == '.').count();
    let module = specifier.trim_start_matches('.');

    if dots == 0 && !module.contains('.') && is_standard_library(module) {
        return Attempt::external(module.to_string(), "Python standard library module");
    }

    // Absolute imports are resolved from the repository root; relative imports
    // from the package directory of the importing module.
    let mut base = if dots == 0 {
        String::new()
    } else {
        parent_dir(importer)
    };
    if dots > 0 {
        // One dot refers to the package containing the importing module.
        for level in 0..dots.saturating_sub(1) {
            let _ = level;
            base = parent_dir(&base);
            if base.is_empty() && dots > 1 {
                return Attempt::unresolved("relative import climbs above the repository root");
            }
        }
    }

    let relative = if module.is_empty() {
        base.clone()
    } else {
        match join(&base, &module.replace('.', "/")) {
            Some(path) => path,
            None => return Attempt::unresolved("import escapes the repository root"),
        }
    };

    if relative.is_empty() {
        return Attempt::unresolved("import resolves to the repository root");
    }

    let mut probes: Vec<(usize, String, String)> = Vec::new();
    let as_file = format!("{}.py", relative);
    if index.has_file(&as_file) {
        probes.push((0, as_file, "module file probe .py".to_string()));
    }
    let as_init = format!("{}/__init__.py", relative);
    if index.has_file(&as_init) {
        probes.push((1, as_init, "package probe __init__.py".to_string()));
    }
    if dots == 0 {
        for prefix in ["src", "python", "lib"] {
            let nested = format!("{}/{}.py", prefix, relative);
            if index.has_file(&nested) {
                probes.push((2, nested, format!("source layout probe {}/", prefix)));
            }
            let nested_init = format!("{}/{}/__init__.py", prefix, relative);
            if index.has_file(&nested_init) {
                probes.push((2, nested_init, format!("source layout probe {}/", prefix)));
            }
        }
    }

    match probes.iter().map(|probe| probe.0).min() {
        Some(tier) => {
            let hits: Vec<&(usize, String, String)> =
                probes.iter().filter(|probe| probe.0 == tier).collect();
            if hits.len() > 1 {
                let mut candidates: Vec<String> =
                    hits.iter().map(|probe| probe.1.clone()).collect();
                candidates.sort();
                Attempt::ambiguous(
                    candidates,
                    "both a module file and a package match this import",
                )
            } else {
                Attempt::resolved(hits[0].1.clone(), hits[0].2.clone())
            }
        }
        None => Attempt::unresolved(format!(
            "no module found for {} (checked {}.py and {}/__init__.py)",
            specifier, relative, relative
        )),
    }
}

fn is_standard_library(module: &str) -> bool {
    const STANDARD: &[&str] = &[
        "os",
        "sys",
        "re",
        "json",
        "math",
        "time",
        "datetime",
        "typing",
        "collections",
        "pathlib",
        "subprocess",
        "logging",
        "unittest",
        "dataclasses",
        "functools",
        "itertools",
        "sqlite3",
        "threading",
        "asyncio",
        "hashlib",
        "random",
        "shutil",
        "argparse",
        "socket",
        "http",
        "urllib",
        "uuid",
        "abc",
        "enum",
        "io",
        "copy",
        "tempfile",
        "traceback",
        "contextlib",
    ];
    STANDARD.contains(&module)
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
            "app/__init__.py",
            "app/main.py",
            "app/models/__init__.py",
            "app/models/user.py",
            "app/services/graph.py",
            "app/services/local.py",
        ])
    }

    #[test]
    fn resolves_absolute_module_paths() {
        let attempt = resolve(&repo(), "app/main.py", "app.models.user");
        assert_eq!(attempt.target.as_deref(), Some("app/models/user.py"));
        assert_eq!(attempt.status, Some(ResolutionStatus::Resolved));
    }

    #[test]
    fn resolves_packages_to_init_files() {
        let attempt = resolve(&repo(), "app/main.py", "app.models");
        assert_eq!(attempt.target.as_deref(), Some("app/models/__init__.py"));
    }

    #[test]
    fn resolves_single_dot_relative_imports() {
        let attempt = resolve(&repo(), "app/services/graph.py", ".local");
        assert_eq!(attempt.target.as_deref(), Some("app/services/local.py"));
    }

    #[test]
    fn resolves_parent_relative_imports() {
        let attempt = resolve(&repo(), "app/services/graph.py", "..models");
        assert_eq!(attempt.target.as_deref(), Some("app/models/__init__.py"));
    }

    #[test]
    fn classifies_standard_library_as_external() {
        let attempt = resolve(&repo(), "app/main.py", "json");
        assert_eq!(attempt.status, Some(ResolutionStatus::External));
        assert_eq!(attempt.package.as_deref(), Some("json"));
    }

    #[test]
    fn reports_missing_modules_as_unresolved() {
        let attempt = resolve(&repo(), "app/main.py", "app.missing");
        assert_eq!(attempt.status, Some(ResolutionStatus::Unresolved));
        assert!(attempt.target.is_none());
    }

    #[test]
    fn reports_imports_above_root() {
        let attempt = resolve(&repo(), "app/main.py", "...outside");
        assert_eq!(attempt.status, Some(ResolutionStatus::Unresolved));
    }
}
