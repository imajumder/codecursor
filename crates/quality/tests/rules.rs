use codeatlas_core::{Language, ParseStatus, ResolutionStatus, SymbolKind};
use codeatlas_graph::DependencyGraph;
use codeatlas_language::{ExportKind, ImportKind, ParsedExport, ParsedImport, ParsedSymbol};
use codeatlas_quality::{analyze, FileFact, QualityInput, QualitySettings, RULES};
use codeatlas_resolver::ResolvedImport;

fn symbol(
    name: &str,
    kind: SymbolKind,
    line_start: u32,
    line_end: u32,
    parent: Option<usize>,
) -> ParsedSymbol {
    ParsedSymbol {
        name: name.to_string(),
        qualified_name: name.to_string(),
        kind,
        line_start,
        line_end,
        exported: true,
        default_export: false,
        signature: None,
        parent,
    }
}

fn import(specifier: &str, target: Option<&str>, status: ResolutionStatus) -> ResolvedImport {
    ResolvedImport {
        importer: "src/a.ts".to_string(),
        specifier: specifier.to_string(),
        line: 3,
        import_kind: "static".to_string(),
        status,
        target: target.map(|value| value.to_string()),
        package: None,
        names: Vec::new(),
        detail: "test fixture".to_string(),
    }
}

fn parsed_import(specifier: &str) -> ParsedImport {
    ParsedImport {
        specifier: specifier.to_string(),
        line: 3,
        kind: ImportKind::Static,
        names: Vec::new(),
        type_only: false,
    }
}

fn export(name: &str) -> ParsedExport {
    ParsedExport {
        exported_name: name.to_string(),
        local_name: Some(name.to_string()),
        line: 1,
        kind: ExportKind::Named,
        source: None,
    }
}

#[test]
fn evaluates_every_rule_over_indexed_facts() {
    let files_list = vec![
        "src/a.ts".to_string(),
        "src/b.ts".to_string(),
        "src/c.ts".to_string(),
    ];
    // a <-> b form a cycle, c is unresolved and orphaned.
    let imports = [
        import("./b", Some("src/b.ts"), ResolutionStatus::Resolved),
        import("./missing", None, ResolutionStatus::Unresolved),
    ];
    let mut cycle_import = import("./a", Some("src/a.ts"), ResolutionStatus::Resolved);
    cycle_import.importer = "src/b.ts".to_string();
    let all_imports = vec![imports[0].clone(), imports[1].clone(), cycle_import];
    let graph = DependencyGraph::build(&files_list, &all_imports);

    // A long function, a class with many members and a module without exports.
    let a_symbols = vec![symbol("process", SymbolKind::Function, 1, 120, None)];
    let mut b_symbols = vec![symbol("God", SymbolKind::Class, 1, 200, None)];
    for member in 0..25 {
        b_symbols.push(symbol(
            &format!("member{}", member),
            SymbolKind::Method,
            2 + member as u32,
            3 + member as u32,
            Some(0),
        ));
    }
    let c_symbols = vec![symbol("helper", SymbolKind::Function, 1, 5, None)];

    let a_imports = vec![parsed_import("./b")];
    let a_exports = vec![export("process")];
    let b_exports = vec![export("God")];

    let settings = QualitySettings::default();
    let hot = vec![("src/a.ts".to_string(), 7u32)];
    let files = vec![
        FileFact {
            path: "src/a.ts",
            language: Language::TypeScript,
            line_count: 600,
            parse_status: ParseStatus::Ok,
            symbols: &a_symbols,
            imports: &a_imports,
            exports: &a_exports,
            is_test: false,
        },
        FileFact {
            path: "src/b.ts",
            language: Language::TypeScript,
            line_count: 120,
            parse_status: ParseStatus::SyntaxErrors,
            symbols: &b_symbols,
            imports: &[],
            exports: &b_exports,
            is_test: false,
        },
        FileFact {
            path: "src/c.ts",
            language: Language::TypeScript,
            line_count: 10,
            parse_status: ParseStatus::Ok,
            symbols: &c_symbols,
            imports: &[],
            exports: &[],
            is_test: false,
        },
    ];

    let report = analyze(&QualityInput {
        files,
        graph: &graph,
        imports: &all_imports,
        hot_files: &hot,
        settings: &settings,
    });

    assert_eq!(report.rules_evaluated, RULES.len() as u32);
    assert!(report.summary.total > 0);
    assert!(report.summary.errors >= 1);
    assert!(report.score < 100);

    let triggered = |rule: &str| {
        report
            .findings
            .iter()
            .any(|finding| finding.rule_id == rule)
    };
    assert!(triggered("dependency-cycle"));
    assert!(triggered("unresolved-import"));
    assert!(triggered("parse-error"));
    assert!(triggered("large-file"));
    assert!(triggered("long-function"));
    assert!(triggered("god-object"));
    assert!(triggered("unused-export"));
    assert!(triggered("orphan-file"));
    assert!(triggered("hotspot"));
    assert!(!triggered("high-fan-in"));
    assert!(!triggered("high-fan-out"));

    let large = report
        .findings
        .iter()
        .find(|finding| finding.rule_id == "large-file")
        .unwrap();
    assert_eq!(large.path, "src/a.ts");
    assert_eq!(large.severity, "warning");
    assert!(large.message.contains("600"));

    let unresolved = report
        .findings
        .iter()
        .find(|finding| finding.rule_id == "unresolved-import")
        .unwrap();
    assert_eq!(unresolved.line, 3);
    assert_eq!(unresolved.path, "src/a.ts");

    let findings_by_rule: Vec<&str> = report
        .findings
        .iter()
        .map(|finding| finding.rule_id.as_str())
        .collect();
    let mut sorted = findings_by_rule.clone();
    sorted.sort();
    assert_eq!(findings_by_rule, sorted);
}

#[test]
fn respects_configured_thresholds() {
    let files_list = vec!["src/a.ts".to_string()];
    let graph = DependencyGraph::build(&files_list, &[]);
    let symbols = vec![symbol("tiny", SymbolKind::Function, 1, 3, None)];
    let exports = vec![export("tiny")];
    let settings = QualitySettings {
        large_file_lines: 5,
        long_function_lines: 1,
        ..QualitySettings::default()
    };
    let files = vec![FileFact {
        path: "src/a.ts",
        language: Language::TypeScript,
        line_count: 10,
        parse_status: ParseStatus::Ok,
        symbols: &symbols,
        imports: &[],
        exports: &exports,
        is_test: false,
    }];
    let report = analyze(&QualityInput {
        files,
        graph: &graph,
        imports: &[],
        hot_files: &[],
        settings: &settings,
    });
    assert!(report
        .findings
        .iter()
        .any(|finding| finding.rule_id == "large-file"));
    assert!(report
        .findings
        .iter()
        .any(|finding| finding.rule_id == "long-function"));
    assert!(!report
        .findings
        .iter()
        .any(|finding| finding.rule_id == "parse-error"));
}
