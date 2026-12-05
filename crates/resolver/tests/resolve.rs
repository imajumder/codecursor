use codecursor_core::{Language, ResolutionStatus};
use codecursor_language::analyze;
use codecursor_resolver::{resolve_repository, SourceModule};

const FILES: &[&str] = &["src/index.ts", "src/math.ts", "src/ui/Button.tsx"];

const INDEX_TS: &str = "import { add } from \"./math\";
import { subtract } from \"./math\";
import { Button } from \"./ui/Button\";
import React from \"react\";
import { nope } from \"./missing\";
export const total = add(1, 2);
";

const MATH_TS: &str = "export function add(a: number, b: number): number {
  return a + b;
}
";

const BUTTON_TSX: &str = "export function Button() {
  return null;
}
";

#[test]
fn resolves_repository_imports_with_provenance() {
    let math = analyze("src/math.ts", MATH_TS, Language::TypeScript).expect("math parsed");
    let button = analyze("src/ui/Button.tsx", BUTTON_TSX, Language::Tsx).expect("button parsed");
    let index = analyze("src/index.ts", INDEX_TS, Language::TypeScript).expect("index parsed");

    let files: Vec<String> = FILES.iter().map(|path| path.to_string()).collect();
    let modules = [
        SourceModule {
            path: "src/index.ts",
            language: Language::TypeScript,
            parsed: &index,
        },
        SourceModule {
            path: "src/math.ts",
            language: Language::TypeScript,
            parsed: &math,
        },
        SourceModule {
            path: "src/ui/Button.tsx",
            language: Language::Tsx,
            parsed: &button,
        },
    ];

    let report = resolve_repository(&files, &modules);
    assert_eq!(report.stats.total, 5);
    assert_eq!(report.stats.resolved, 2);
    assert_eq!(report.stats.partially_resolved, 1);
    assert_eq!(report.stats.external, 1);
    assert_eq!(report.stats.unresolved, 1);

    let add_import = report
        .imports
        .iter()
        .find(|import| import.specifier == "./math" && import.status == ResolutionStatus::Resolved)
        .expect("resolved math import");
    assert_eq!(add_import.target.as_deref(), Some("src/math.ts"));
    assert!(add_import.names.iter().all(|name| name.found));
    assert!(add_import.detail.contains("extension probe .ts"));

    let partial = report
        .imports
        .iter()
        .find(|import| import.status == ResolutionStatus::PartiallyResolved)
        .expect("partially resolved import");
    assert_eq!(partial.specifier, "./math");
    let subtract = partial
        .names
        .iter()
        .find(|name| name.imported == "subtract")
        .unwrap();
    assert!(!subtract.found);
    assert!(partial.detail.contains("subtract"));

    let external = report
        .imports
        .iter()
        .find(|import| import.status == ResolutionStatus::External)
        .expect("external import");
    assert_eq!(external.package.as_deref(), Some("react"));
    assert!(external.target.is_none());

    let unresolved = report
        .imports
        .iter()
        .find(|import| import.status == ResolutionStatus::Unresolved)
        .expect("unresolved import");
    assert_eq!(unresolved.specifier, "./missing");
    assert!(unresolved.target.is_none());
    assert!(!unresolved.is_edge());
}
