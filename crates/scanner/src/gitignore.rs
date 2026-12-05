//! A focused gitignore implementation.
//!
//! The full gitignore specification is large; CodeCursor implements the parts
//! that matter for source scanning and documents the gaps:
//!
//! * patterns are matched per directory, later rules win over earlier ones
//! * negation with a leading "!"
//! * directory-only patterns with a trailing "/"
//! * anchoring with a leading "/" and double-star globs
//!
//! Character classes and escaped spaces are not supported yet.

use std::path::Path;

/// One parsed ignore rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    pattern: String,
    negated: bool,
    directory_only: bool,
    anchored: bool,
}

impl Rule {
    pub fn parse(line: &str) -> Option<Rule> {
        let trimmed = line.trim_end();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            return None;
        }
        let mut pattern = trimmed;
        let negated = pattern.starts_with('!');
        if negated {
            pattern = &pattern[1..];
        }
        if pattern.is_empty() {
            return None;
        }
        let directory_only = pattern.ends_with('/');
        if directory_only {
            pattern = &pattern[..pattern.len() - 1];
        }
        let anchored = pattern.starts_with('/');
        if anchored {
            pattern = &pattern[1..];
        }
        if pattern.is_empty() {
            return None;
        }
        Some(Rule {
            pattern: pattern.to_string(),
            negated,
            directory_only,
            anchored,
        })
    }

    /// Match a repository-relative path against this rule.
    pub fn matches(&self, relative_path: &str) -> bool {
        if self.directory_only {
            // Applied to directories only; file matching uses the parent path
            // check performed by the walker.
        }
        let path = relative_path.trim_start_matches("./");
        if self.anchored || self.pattern.contains('/') {
            glob_match(&self.pattern, path)
        } else {
            // Unanchored patterns match the basename at any depth.
            let base = path.rsplit('/').next().unwrap_or(path);
            glob_match(&self.pattern, base)
        }
    }
}

/// A stack of rules with the directory that owns them.
#[derive(Debug, Clone, Default)]
pub struct RuleSet {
    rules: Vec<(String, Rule)>,
}

impl RuleSet {
    pub fn new() -> Self {
        Self::default()
    }

    /// Add rules from a .gitignore file. The base directory is repository
    /// relative and empty for the repository root.
    pub fn add_file(&mut self, base_dir: &str, contents: &str) {
        for line in contents.lines() {
            if let Some(rule) = Rule::parse(line) {
                self.rules.push((base_dir.to_string(), rule));
            }
        }
    }

    pub fn add_rule_text(&mut self, base_dir: &str, text: &str) {
        if let Some(rule) = Rule::parse(text) {
            self.rules.push((base_dir.to_string(), rule));
        }
    }

    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }

    pub fn rules_len(&self) -> usize {
        self.rules.len()
    }

    pub fn truncate(&mut self, len: usize) {
        self.rules.truncate(len);
    }

    /// Returns Some(true) when ignored, Some(false) when explicitly re-included
    /// by a negation rule, None when no rule matched.
    pub fn decide(&self, relative_path: &str, is_dir: bool) -> Option<bool> {
        let mut decision = None;
        for (base, rule) in &self.rules {
            let scoped = if base.is_empty() {
                relative_path.to_string()
            } else if let Some(rest) = relative_path.strip_prefix(base) {
                rest.trim_start_matches('/').to_string()
            } else {
                continue;
            };
            if rule.directory_only && !is_dir {
                // A directory-only rule still ignores everything below it.
                let parent = match scoped.rsplit_once('/') {
                    Some((parent, _)) => parent,
                    None => continue,
                };
                if rule.matches(parent) {
                    decision = Some(!rule.negated);
                }
                continue;
            }
            if rule.matches(&scoped) {
                decision = Some(!rule.negated);
            }
        }
        decision
    }
}

impl From<&Path> for RuleSet {
    fn from(_path: &Path) -> Self {
        RuleSet::new()
    }
}

/// Glob matching with support for star, double-star and question mark.
pub fn glob_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    match_here(&p, &t)
}

fn match_here(p: &[char], t: &[char]) -> bool {
    if p.is_empty() {
        return t.is_empty();
    }
    if p[0] == '*' {
        // Double star crosses path separators, a single star does not.
        if p.len() > 1 && p[1] == '*' {
            let rest = &p[2..];
            let mut index = 0;
            loop {
                if match_here(rest, &t[index..]) {
                    return true;
                }
                if index >= t.len() {
                    return false;
                }
                index += 1;
            }
        }
        let rest = &p[1..];
        let mut index = 0;
        loop {
            if match_here(rest, &t[index..]) {
                return true;
            }
            if index >= t.len() || t[index] == '/' {
                return false;
            }
            index += 1;
        }
    }
    if t.is_empty() {
        return false;
    }
    if p[0] == '?' {
        return t[0] != '/' && match_here(&p[1..], &t[1..]);
    }
    if p[0] == t[0] {
        return match_here(&p[1..], &t[1..]);
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_basic_patterns() {
        let rule = Rule::parse("*.log").unwrap();
        assert!(rule.matches("app.log"));
        assert!(rule.matches("nested/debug.log"));

        let dir = Rule::parse("build/").unwrap();
        assert!(dir.directory_only);

        let negated = Rule::parse("!keep.ts").unwrap();
        assert!(negated.negated);
    }

    #[test]
    fn negation_overrides_earlier_rule() {
        let mut set = RuleSet::new();
        set.add_file("", "*.ts\n!important.ts\n");
        assert_eq!(set.decide("a.ts", false), Some(true));
        assert_eq!(set.decide("important.ts", false), Some(false));
        assert_eq!(set.decide("a.rs", false), None);
    }

    #[test]
    fn anchored_patterns_only_match_from_root() {
        let mut set = RuleSet::new();
        set.add_file("", "/src/generated\n");
        assert_eq!(set.decide("src/generated", true), Some(true));
        assert_eq!(set.decide("lib/src/generated", true), None);
    }

    #[test]
    fn double_star_matches_nested_paths() {
        assert!(glob_match("**/fixtures/**", "a/b/fixtures/c/d.ts"));
        assert!(glob_match("src/**/*.ts", "src/a/b.ts"));
        assert!(!glob_match("src/*.ts", "src/a/b.ts"));
    }

    #[test]
    fn directory_rules_apply_to_nested_files() {
        let mut set = RuleSet::new();
        set.add_file("", "coverage/\n");
        assert_eq!(set.decide("coverage/lcov.info", false), Some(true));
    }
}
