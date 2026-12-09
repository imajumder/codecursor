//! The architecture policy model, its parser and its validator.
//!
//! A policy is one versioned TOML document. Layers match files by glob;
//! rules constrain dependencies between layers or bound graph metrics. The
//! validator never guesses: an unknown rule type or an unknown layer is an
//! error with a message a user can act on.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

/// The only supported document version.
pub const POLICY_VERSION: u32 = 1;

/// A parsed architecture policy document.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, Eq)]
pub struct Policy {
    #[serde(default)]
    pub architecture: Header,
    #[serde(default)]
    pub layers: Vec<Layer>,
    #[serde(default)]
    pub rules: Vec<Rule>,
}

/// The `[architecture]` table.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct Header {
    pub version: u32,
    /// When on, at least one layer must be defined.
    pub enforce_layers: bool,
    /// Shorthand for adding a `forbid_cycles` rule when none is declared.
    pub forbid_cycles: bool,
}

impl Default for Header {
    fn default() -> Self {
        Self {
            version: POLICY_VERSION,
            enforce_layers: true,
            forbid_cycles: true,
        }
    }
}

/// One architectural layer: an id and the file globs that belong to it.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct Layer {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default)]
    pub patterns: Vec<String>,
}

impl Layer {
    pub fn label(&self) -> &str {
        self.name.as_deref().unwrap_or(&self.id)
    }

    pub fn matches(&self, path: &str) -> bool {
        self.patterns
            .iter()
            .any(|pattern| codecursor_scanner::gitignore::glob_match(pattern, path))
    }
}

/// Severity of a rule and of each violation it produces.
#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    #[default]
    Error,
    Warning,
    Info,
}

impl Severity {
    pub fn as_str(self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
            Severity::Info => "info",
        }
    }
}

/// Every rule category the engine evaluates.
#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RuleKind {
    /// `from` layers must not depend on `to` layers.
    ForbiddenDependency,
    /// `from` layers may only depend on `to` layers.
    AllowedDependency,
    /// `from` is an ordered chain (top to bottom); a lower layer may not
    /// depend on a higher one.
    LayerDirection,
    /// The file dependency graph must be acyclic.
    ForbidCycles,
    /// `paths` are package globs that must not be consumed.
    RestrictedExternal,
    /// No file may have more incoming dependencies than `max`.
    MaxFanIn,
    /// No file may have more outgoing dependencies than `max`.
    MaxFanOut,
    /// `to` layers may only be imported by `from` layers (none if empty).
    ProtectedModule,
    /// Files matching `paths` are excluded from every rule.
    PathExclusion,
}

impl RuleKind {
    /// Every supported category, in the order the editor lists them.
    pub const ALL: [RuleKind; 9] = [
        RuleKind::ForbiddenDependency,
        RuleKind::AllowedDependency,
        RuleKind::LayerDirection,
        RuleKind::ForbidCycles,
        RuleKind::RestrictedExternal,
        RuleKind::MaxFanIn,
        RuleKind::MaxFanOut,
        RuleKind::ProtectedModule,
        RuleKind::PathExclusion,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            RuleKind::ForbiddenDependency => "forbidden_dependency",
            RuleKind::AllowedDependency => "allowed_dependency",
            RuleKind::LayerDirection => "layer_direction",
            RuleKind::ForbidCycles => "forbid_cycles",
            RuleKind::RestrictedExternal => "restricted_external",
            RuleKind::MaxFanIn => "max_fan_in",
            RuleKind::MaxFanOut => "max_fan_out",
            RuleKind::ProtectedModule => "protected_module",
            RuleKind::PathExclusion => "path_exclusion",
        }
    }
}

/// One architecture rule.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct Rule {
    pub id: String,
    pub name: String,
    #[serde(rename = "type")]
    pub kind: RuleKind,
    #[serde(default)]
    pub from: Vec<String>,
    #[serde(default)]
    pub to: Vec<String>,
    #[serde(default)]
    pub paths: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<u32>,
    #[serde(default)]
    pub severity: Severity,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// Glob patterns over evidence paths; a matching violation is removed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exceptions: Vec<String>,
}

/// One validation message. `line` is present when the TOML parser knows it.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Diagnostic {
    /// `error` or `warning`.
    pub severity: String,
    pub message: String,
    pub line: Option<usize>,
}

impl Diagnostic {
    fn error(message: impl Into<String>) -> Self {
        Self {
            severity: "error".to_string(),
            message: message.into(),
            line: None,
        }
    }

    pub fn is_error(&self) -> bool {
        self.severity == "error"
    }
}

/// The outcome of reading a policy document.
#[derive(Debug, Clone)]
pub struct PolicyDocument {
    pub text: String,
    /// Present when the document parsed, even if validation found errors.
    pub policy: Option<Policy>,
    pub diagnostics: Vec<Diagnostic>,
}

impl PolicyDocument {
    pub fn valid(&self) -> bool {
        self.policy.is_some() && !self.diagnostics.iter().any(Diagnostic::is_error)
    }
}

/// Parses and validates a policy document, never panicking on user input.
pub fn parse_policy(text: &str) -> PolicyDocument {
    match toml::from_str::<Policy>(text) {
        Ok(policy) => {
            let diagnostics = validate(&policy);
            PolicyDocument {
                text: text.to_string(),
                policy: Some(policy),
                diagnostics,
            }
        }
        Err(error) => {
            let line = error
                .span()
                .map(|span| text[..span.start.min(text.len())].lines().count().max(1));
            PolicyDocument {
                text: text.to_string(),
                policy: None,
                diagnostics: vec![Diagnostic {
                    severity: "error".to_string(),
                    message: error.message().to_string(),
                    line,
                }],
            }
        }
    }
}

/// Serializes a policy back to TOML.
///
/// This is the only writer of the canonical document: the visual editor edits
/// the typed model and asks Rust for the text, so both modes share one
/// representation instead of a second serializer in TypeScript.
pub fn serialize_policy(policy: &Policy) -> Result<String, String> {
    toml::to_string_pretty(policy).map_err(|error| error.to_string())
}

/// Semantic validation on top of the TOML shape.
pub fn validate(policy: &Policy) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    let mut report = |message: String| diagnostics.push(Diagnostic::error(message));

    if policy.architecture.version != POLICY_VERSION {
        report(format!(
            "unsupported architecture policy version {}; version {} is the only supported schema",
            policy.architecture.version, POLICY_VERSION
        ));
    }

    let mut layer_ids = BTreeSet::new();
    for layer in &policy.layers {
        if layer.id.trim().is_empty() {
            report("a layer has an empty id".to_string());
        } else if !layer_ids.insert(layer.id.as_str()) {
            report(format!("duplicate layer id `{}`", layer.id));
        }
        if layer.patterns.is_empty() {
            report(format!("layer `{}` has no patterns", layer.id));
        }
        for pattern in &layer.patterns {
            if pattern.trim().is_empty() {
                report(format!("layer `{}` has an empty pattern", layer.id));
            }
        }
    }
    if policy.architecture.enforce_layers && policy.layers.is_empty() {
        report("enforce_layers is on but no layers are defined".to_string());
    }

    let mut rule_ids = BTreeSet::new();
    for rule in &policy.rules {
        if rule.id.trim().is_empty() {
            report("a rule has an empty id".to_string());
        } else if !rule_ids.insert(rule.id.as_str()) {
            report(format!("duplicate rule id `{}`", rule.id));
        }
        if rule.name.trim().is_empty() {
            report(format!("rule `{}` has an empty name", rule.id));
        }
        for id in rule.from.iter().chain(rule.to.iter()) {
            if !layer_ids.contains(id.as_str()) {
                report(format!(
                    "rule `{}` references unknown layer `{}`",
                    rule.id, id
                ));
            }
        }
        match rule.kind {
            RuleKind::ForbiddenDependency | RuleKind::AllowedDependency => {
                if rule.from.is_empty() {
                    report(format!(
                        "rule `{}` needs at least one layer in from",
                        rule.id
                    ));
                }
                if rule.to.is_empty() {
                    report(format!("rule `{}` needs at least one layer in to", rule.id));
                }
            }
            RuleKind::LayerDirection => {
                if rule.from.len() < 2 {
                    report(format!(
                        "rule `{}` needs at least two layers in from, ordered top to bottom",
                        rule.id
                    ));
                }
            }
            RuleKind::RestrictedExternal | RuleKind::PathExclusion => {
                if rule.paths.is_empty() {
                    report(format!(
                        "rule `{}` needs at least one glob in paths",
                        rule.id
                    ));
                }
            }
            RuleKind::MaxFanIn | RuleKind::MaxFanOut => {
                if rule.max.unwrap_or(0) == 0 {
                    report(format!("rule `{}` needs max greater than zero", rule.id));
                }
            }
            RuleKind::ProtectedModule => {
                if rule.to.is_empty() {
                    report(format!(
                        "rule `{}` needs at least one protected layer in to",
                        rule.id
                    ));
                }
            }
            RuleKind::ForbidCycles => {}
        }
    }

    diagnostics
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLE: &str = r#"
[architecture]
version = 1
enforce_layers = true
forbid_cycles = true

[[layers]]
id = "presentation"
name = "Presentation"
patterns = ["src/ui/**", "src/components/**"]

[[layers]]
id = "domain"
patterns = ["src/domain/**"]

[[rules]]
id = "presentation-isolation"
name = "Presentation Isolation"
type = "forbidden_dependency"
from = ["presentation"]
to = ["domain"]
severity = "error"
"#;

    #[test]
    fn parses_and_validates_the_documented_example() {
        let document = parse_policy(EXAMPLE);
        assert!(document.valid(), "{:?}", document.diagnostics);
        let policy = document.policy.expect("parsed");
        assert_eq!(policy.layers.len(), 2);
        assert_eq!(policy.rules[0].kind, RuleKind::ForbiddenDependency);
        assert_eq!(policy.rules[0].severity, Severity::Error);
    }

    #[test]
    fn rejects_an_unknown_rule_type_with_a_line() {
        let text = EXAMPLE.replace("forbidden_dependency", "forbidden_teleport");
        let document = parse_policy(&text);
        assert!(document.policy.is_none());
        let diagnostic = &document.diagnostics[0];
        assert!(diagnostic.message.contains("forbidden_teleport"));
        assert_eq!(
            diagnostic.line,
            Some(19),
            "the line of the bad value is reported"
        );
    }

    #[test]
    fn reports_unknown_layers_and_duplicate_ids() {
        let text = EXAMPLE.replace("to = [\"domain\"]", "to = [\"missing\"]");
        let diagnostics = parse_policy(&text).diagnostics;
        assert!(diagnostics
            .iter()
            .any(|entry| entry.message.contains("unknown layer `missing`")));

        let duplicate = EXAMPLE.replace("id = \"domain\"", "id = \"presentation\"");
        let diagnostics = parse_policy(&duplicate).diagnostics;
        assert!(diagnostics
            .iter()
            .any(|entry| entry.message.contains("duplicate layer id")));
    }

    #[test]
    fn rejects_an_unsupported_version() {
        let text = EXAMPLE.replace("version = 1", "version = 7");
        let diagnostics = parse_policy(&text).diagnostics;
        assert!(diagnostics.iter().any(|entry| entry
            .message
            .contains("unsupported architecture policy version 7")));
    }

    #[test]
    fn every_rule_type_round_trips_through_toml() {
        let layers = ["ui", "domain", "infra"]
            .iter()
            .map(|id| Layer {
                id: id.to_string(),
                name: Some(id.to_uppercase()),
                patterns: vec![format!("src/{id}/**")],
            })
            .collect();
        let kinds = [
            RuleKind::ForbiddenDependency,
            RuleKind::AllowedDependency,
            RuleKind::LayerDirection,
            RuleKind::ForbidCycles,
            RuleKind::RestrictedExternal,
            RuleKind::MaxFanIn,
            RuleKind::MaxFanOut,
            RuleKind::ProtectedModule,
            RuleKind::PathExclusion,
        ];
        let rules = kinds
            .iter()
            .enumerate()
            .map(|(index, kind)| Rule {
                id: format!("rule-{index}"),
                name: format!("Rule {index}"),
                kind: *kind,
                from: if *kind == RuleKind::LayerDirection {
                    vec!["ui".to_string(), "domain".to_string(), "infra".to_string()]
                } else {
                    vec!["ui".to_string()]
                },
                to: vec!["infra".to_string()],
                paths: vec!["src/**".to_string()],
                max: Some(5),
                severity: Severity::Warning,
                reason: None,
                exceptions: Vec::new(),
            })
            .collect();
        let policy = Policy {
            architecture: Header {
                version: 1,
                enforce_layers: true,
                forbid_cycles: false,
            },
            layers,
            rules,
        };

        let text = serialize_policy(&policy).expect("serialized");
        assert!(!text.contains("reason"), "absent options are omitted");
        let document = parse_policy(&text);
        assert!(document.valid(), "{:?}", document.diagnostics);
        assert_eq!(
            document.policy.expect("parsed"),
            policy,
            "visual -> TOML -> visual is lossless for every rule type"
        );
    }

    #[test]
    fn layers_match_by_glob() {
        let layer = Layer {
            id: "ui".into(),
            name: None,
            patterns: vec!["src/ui/**".into()],
        };
        assert!(layer.matches("src/ui/app.tsx"));
        assert!(layer.matches("src/ui/panels/deep.tsx"));
        assert!(!layer.matches("src/services/api.ts"));
    }
}
