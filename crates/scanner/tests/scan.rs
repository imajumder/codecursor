use std::fs;

use codecursor_core::{Language, ScanSettings};
use codecursor_scanner::{scan_repository, CancellationToken};

fn write(root: &std::path::Path, relative: &str, contents: &str) {
    let path = root.join(relative);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, contents).unwrap();
}

fn fixture() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(
        root,
        "src/index.ts",
        "import { add } from './math';\nexport const total = add(1, 2);\n",
    );
    write(
        root,
        "src/math.ts",
        "export function add(a: number, b: number) {\n  return a + b;\n}\n",
    );
    write(root, "src/legacy.js", "module.exports = {};\n");
    write(root, "README.md", "# Fixture\n");
    write(root, "node_modules/pkg/index.js", "not scanned\n");
    write(root, "dist/bundle.js", "generated\n");
    write(root, ".env", "SECRET=1\n");
    write(root, "ignored.log", "log line\n");
    write(root, "notes.txt", "hello\n");
    write(root, ".gitignore", "ignored.log\n");
    dir
}

#[test]
fn scans_source_files_and_respects_exclusions() {
    let dir = fixture();
    let settings = ScanSettings::default();
    let outcome =
        scan_repository(dir.path(), &settings, &CancellationToken::new(), |_| {}).unwrap();

    let mut paths: Vec<&str> = outcome.files.iter().map(|f| f.path.as_str()).collect();
    paths.sort();
    assert_eq!(
        paths,
        vec![
            "README.md",
            "notes.txt",
            "src/index.ts",
            "src/legacy.js",
            "src/math.ts"
        ]
    );
    assert!(outcome.directories.contains(&"src".to_string()));
    assert!(!outcome.directories.contains(&"node_modules".to_string()));
    assert_eq!(outcome.stats.binary_files, 0);
}

#[test]
fn detects_languages_and_line_counts() {
    let dir = fixture();
    let settings = ScanSettings::default();
    let outcome =
        scan_repository(dir.path(), &settings, &CancellationToken::new(), |_| {}).unwrap();
    let math = outcome
        .files
        .iter()
        .find(|f| f.path == "src/math.ts")
        .unwrap();
    assert_eq!(math.language, Language::TypeScript);
    assert_eq!(math.line_count, 3);
    assert_eq!(math.content_hash.as_ref().map(|h| h.len()), Some(64));

    let md = outcome
        .files
        .iter()
        .find(|f| f.path == "README.md")
        .unwrap();
    assert_eq!(md.language, Language::Markdown);
}

#[test]
fn hashes_are_stable_and_change_with_content() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "a.ts", "const a = 1;\n");
    let first = scan_repository(
        dir.path(),
        &ScanSettings::default(),
        &CancellationToken::new(),
        |_| {},
    )
    .unwrap();
    let second = scan_repository(
        dir.path(),
        &ScanSettings::default(),
        &CancellationToken::new(),
        |_| {},
    )
    .unwrap();
    let hash1 = first.files[0].content_hash.clone().unwrap();
    let hash2 = second.files[0].content_hash.clone().unwrap();
    assert_eq!(hash1, hash2);

    write(dir.path(), "a.ts", "const a = 2;\n");
    let third = scan_repository(
        dir.path(),
        &ScanSettings::default(),
        &CancellationToken::new(),
        |_| {},
    )
    .unwrap();
    assert_ne!(hash1, third.files[0].content_hash.clone().unwrap());
}

#[test]
fn skips_binary_files_from_analysis() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("image.bin"), [0u8, 1, 2, 3, 0, 255]).unwrap();
    write(dir.path(), "code.ts", "export {};\n");
    let outcome = scan_repository(
        dir.path(),
        &ScanSettings::default(),
        &CancellationToken::new(),
        |_| {},
    )
    .unwrap();
    let binary = outcome
        .files
        .iter()
        .find(|f| f.path == "image.bin")
        .unwrap();
    assert!(binary.is_binary);
    assert!(binary.content_hash.is_none());
    assert_eq!(outcome.stats.binary_files, 1);
}

#[test]
fn honors_negation_rules() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), ".gitignore", "*.gen.ts\n!keep.gen.ts\n");
    write(dir.path(), "a.gen.ts", "export const a = 1;\n");
    write(dir.path(), "keep.gen.ts", "export const b = 2;\n");
    let outcome = scan_repository(
        dir.path(),
        &ScanSettings::default(),
        &CancellationToken::new(),
        |_| {},
    )
    .unwrap();
    let paths: Vec<&str> = outcome.files.iter().map(|f| f.path.as_str()).collect();
    assert!(paths.contains(&"keep.gen.ts"));
    assert!(!paths.contains(&"a.gen.ts"));
}

#[test]
fn large_files_are_recorded_but_not_hashed() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "big.ts", &"a".repeat(2048));
    let settings = ScanSettings {
        max_file_size_bytes: 1024,
        ..ScanSettings::default()
    };
    let outcome =
        scan_repository(dir.path(), &settings, &CancellationToken::new(), |_| {}).unwrap();
    let big = outcome.files.iter().find(|f| f.path == "big.ts").unwrap();
    assert!(big.too_large);
    assert!(big.content_hash.is_none());
    assert_eq!(outcome.stats.large_files, 1);
}

#[test]
fn cancellation_stops_the_scan() {
    let dir = fixture();
    let cancel = CancellationToken::new();
    cancel.cancel();
    let result = scan_repository(dir.path(), &ScanSettings::default(), &cancel, |_| {});
    assert!(matches!(result, Err(codecursor_core::Error::Cancelled)));
}

#[test]
fn directory_exclusions_can_be_reconfigured() {
    let dir = fixture();
    let mut settings = ScanSettings::default();
    settings.excluded_directories.push("src".into());
    let outcome =
        scan_repository(dir.path(), &settings, &CancellationToken::new(), |_| {}).unwrap();
    assert!(!outcome.files.iter().any(|f| f.path.starts_with("src/")));
}
