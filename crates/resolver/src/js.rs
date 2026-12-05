//! Resolution rules for ES modules and TypeScript imports.

use codecursor_core::Language;

use crate::path::{join, parent_dir};
use crate::{Attempt, ModuleIndex};

const TS_EXTENSIONS: &[&str] = &[
    "ts", "tsx", "d.ts", "mts", "cts", "js", "jsx", "mjs", "cjs", "json",
];
const JS_EXTENSIONS: &[&str] = &["js", "jsx", "mjs", "cjs", "ts", "tsx", "json"];

/// Resolve an import specifier written in JavaScript or TypeScript.
pub fn resolve(
    index: &ModuleIndex,
    importer: &str,
    specifier: &str,
    language: Language,
) -> Attempt {
    let is_typescript = matches!(language, Language::TypeScript | Language::Tsx);

    if specifier.starts_with("node:") {
        return Attempt::external(specifier.to_string(), "Node.js builtin module");
    }
    if !specifier.starts_with('.') {
        let package = package_name(specifier);
        return Attempt::external(
            package.clone(),
            format!("bare specifier classified as external package {}", package),
        );
    }

    let Some(base) = join(&parent_dir(importer), specifier) else {
        return Attempt::unresolved("specifier escapes the repository root");
    };
    if base.is_empty() {
        return Attempt::unresolved("specifier resolves to the repository root");
    }

    let extensions: &[&str] = if is_typescript {
        TS_EXTENSIONS
    } else {
        JS_EXTENSIONS
    };
    let mut probes: Vec<(usize, String, String)> = Vec::new();

    let directory_import = specifier.ends_with('/');
    if !directory_import && index.has_file(&base) {
        probes.push((0, base.clone(), "exact path".to_string()));
    }
    if !directory_import {
        for (from, to) in [
            (".js", ".ts"),
            (".js", ".tsx"),
            (".mjs", ".mts"),
            (".cjs", ".cts"),
        ] {
            if let Some(stem) = base.strip_suffix(from) {
                let candidate = format!("{}{}", stem, to);
                if index.has_file(&candidate) {
                    probes.push((1, candidate, format!("rewrite {} to {}", from, to)));
                }
            }
        }
    }
    if !directory_import && !has_extension(&base) {
        for extension in extensions {
            let candidate = format!("{}.{}", base, extension);
            if index.has_file(&candidate) {
                probes.push((2, candidate, format!("extension probe .{}", extension)));
            }
        }
    }
    for extension in extensions {
        let candidate = format!("{}/index.{}", base, extension);
        if index.has_file(&candidate) {
            probes.push((
                3,
                candidate,
                format!("directory index probe index.{}", extension),
            ));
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
                    "multiple files match this specifier at the same precedence",
                )
            } else {
                let hit = hits[0];
                Attempt::resolved(hit.1.clone(), hit.2.clone())
            }
        }
        None => Attempt::unresolved(format!(
            "no file found for ./{} (checked exact path, {} extension probes and index files)",
            base,
            extensions.len()
        )),
    }
}

/// Extract the npm package name from a bare specifier.
pub fn package_name(specifier: &str) -> String {
    let mut parts = specifier.split('/');
    let first = parts.next().unwrap_or(specifier);
    if first.starts_with('@') {
        match parts.next() {
            Some(second) => format!("{}/{}", first, second),
            None => first.to_string(),
        }
    } else {
        first.to_string()
    }
}

fn has_extension(path: &str) -> bool {
    match path.rsplit('/').next() {
        Some(last) => last.contains('.'),
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn index(paths: &[&str]) -> ModuleIndex {
        ModuleIndex::build(paths.iter().map(|path| path.to_string()))
    }

    fn repo() -> ModuleIndex {
        index(&[
            "src/index.ts",
            "src/math.ts",
            "src/components/Button.tsx",
            "src/components/index.ts",
            "src/legacy/util.js",
            "src/data.json",
            "src/utils/helper.ts",
        ])
    }

    #[test]
    fn resolves_relative_with_extension_probe() {
        let attempt = resolve(&repo(), "src/index.ts", "./math", Language::TypeScript);
        assert_eq!(attempt.target.as_deref(), Some("src/math.ts"));
        assert_eq!(
            attempt.status,
            Some(codecursor_core::ResolutionStatus::Resolved)
        );
    }

    #[test]
    fn resolves_directory_index() {
        let attempt = resolve(
            &repo(),
            "src/index.ts",
            "./components",
            Language::TypeScript,
        );
        assert_eq!(attempt.target.as_deref(), Some("src/components/index.ts"));
    }

    #[test]
    fn resolves_esm_style_extension_rewrite() {
        let attempt = resolve(
            &repo(),
            "src/index.ts",
            "./legacy/util.js",
            Language::TypeScript,
        );
        assert_eq!(attempt.target.as_deref(), Some("src/legacy/util.js"));
    }

    #[test]
    fn resolves_parent_relative_paths() {
        let attempt = resolve(
            &repo(),
            "src/components/Button.tsx",
            "../math",
            Language::Tsx,
        );
        assert_eq!(attempt.target.as_deref(), Some("src/math.ts"));
    }

    #[test]
    fn resolves_json_files() {
        let attempt = resolve(&repo(), "src/index.ts", "./data.json", Language::TypeScript);
        assert_eq!(attempt.target.as_deref(), Some("src/data.json"));
    }

    #[test]
    fn classifies_bare_specifiers_as_external() {
        let attempt = resolve(&repo(), "src/index.ts", "react", Language::TypeScript);
        assert_eq!(attempt.package.as_deref(), Some("react"));
        assert_eq!(
            attempt.status,
            Some(codecursor_core::ResolutionStatus::External)
        );
    }

    #[test]
    fn extracts_scoped_package_names() {
        assert_eq!(package_name("@scope/pkg/sub/path"), "@scope/pkg");
        assert_eq!(package_name("lodash/get"), "lodash");
    }

    #[test]
    fn reports_unresolved_paths_without_guessing() {
        let attempt = resolve(&repo(), "src/index.ts", "./missing", Language::TypeScript);
        assert_eq!(
            attempt.status,
            Some(codecursor_core::ResolutionStatus::Unresolved)
        );
        assert!(attempt.target.is_none());
        assert!(attempt.detail.contains("no file found"));
    }

    #[test]
    fn reports_ambiguous_matches() {
        let repo = index(&["src/index.ts", "src/thing.ts", "src/thing.tsx"]);
        let attempt = resolve(&repo, "src/index.ts", "./thing", Language::TypeScript);
        assert_eq!(
            attempt.status,
            Some(codecursor_core::ResolutionStatus::Ambiguous)
        );
        assert_eq!(attempt.candidates.len(), 2);
    }
}
