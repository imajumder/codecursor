//! Repository relative path helpers used during import resolution.

/// Normalize a repository relative path.
///
/// Returns None when the path escapes the repository root, which keeps the
/// resolver from ever pointing outside the scanned repository.
pub fn normalize(path: &str) -> Option<String> {
    let mut segments: Vec<&str> = Vec::new();
    for segment in path.split('/') {
        match segment {
            "" | "." => continue,
            ".." => {
                segments.pop()?;
            }
            other => segments.push(other),
        }
    }
    Some(segments.join("/"))
}

/// Directory part of a repository relative file path.
pub fn parent_dir(path: &str) -> String {
    match path.rfind('/') {
        Some(index) => path[..index].to_string(),
        None => String::new(),
    }
}

/// Join a base directory with a relative specifier and normalize the result.
pub fn join(base: &str, specifier: &str) -> Option<String> {
    let combined = if base.is_empty() {
        specifier.to_string()
    } else {
        format!("{}/{}", base, specifier)
    };
    normalize(&combined)
}

/// Find the directory that contains a crate root marker such as lib.rs.
pub fn crate_root_for(path: &str, has_file: impl Fn(&str) -> bool) -> Option<String> {
    let mut current = parent_dir(path);
    loop {
        for marker in ["lib.rs", "main.rs"] {
            let candidate = if current.is_empty() {
                marker.to_string()
            } else {
                format!("{}/{}", current, marker)
            };
            if has_file(&candidate) {
                return Some(current);
            }
        }
        if current.is_empty() {
            return None;
        }
        current = parent_dir(&current);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_segments() {
        assert_eq!(normalize("src/./app/index.ts").unwrap(), "src/app/index.ts");
        assert_eq!(
            normalize("src/app/../lib/util.ts").unwrap(),
            "src/lib/util.ts"
        );
        assert!(normalize("./a/../../b").is_none());
    }

    #[test]
    fn rejects_escaping_paths() {
        assert!(normalize("../outside.ts").is_none());
        assert!(normalize("a/../../outside.ts").is_none());
    }

    #[test]
    fn joins_and_normalizes() {
        assert_eq!(join("src/app", "./math").unwrap(), "src/app/math");
        assert_eq!(join("src/app", "../lib/util").unwrap(), "src/lib/util");
        assert_eq!(join("", "./root").unwrap(), "root");
    }

    #[test]
    fn finds_crate_root() {
        let files = ["crates/core/src/lib.rs", "crates/core/src/model.rs"];
        let root = crate_root_for("crates/core/src/model.rs", |path| files.contains(&path));
        assert_eq!(root.as_deref(), Some("crates/core/src"));
    }
}
