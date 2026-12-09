//! Architecture Constitution: the policy file of a repository, validated and
//! evaluated by the shared service layer.
//!
//! The policy lives at `.codecursor/architecture.toml` in the repository root.
//! Saving validates first and never writes an invalid document. Evaluation uses
//! the stored file graph (`edges`) and the stored imports, so the CLI, the
//! desktop and the tests all see the same result.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub use codecursor_architecture::Policy;
use codecursor_architecture::{
    evaluate, parse_policy, serialize_policy, ComplianceReport, Diagnostic, GraphInput, RuleKind,
    Violation,
};
use serde::Serialize;

use crate::{AppError, AppService, ArchitectureEvaluation, NewArchitectureEvaluation, Result};

/// Repository-relative location of the policy document.
pub const POLICY_PATH: &str = ".codecursor/architecture.toml";

/// The policy document as the UI editors see it.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ArchitecturePolicyView {
    /// Absolute path of the document.
    pub path: String,
    pub exists: bool,
    pub text: String,
    /// True when the document parsed and every diagnostic is a warning.
    pub valid: bool,
    pub diagnostics: Vec<Diagnostic>,
    /// The parsed model, available whenever the TOML shape is valid.
    pub policy: Option<Policy>,
    /// Rule categories the visual editor may offer.
    pub rule_kinds: Vec<String>,
}

/// Canonical text produced from the typed model, with its validation.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct PolicyText {
    pub text: String,
    pub valid: bool,
    pub diagnostics: Vec<Diagnostic>,
    pub policy: Option<Policy>,
}

/// Serializes the visual editor's model and validates the result, so the
/// generated TOML can never contain something the engine would not read back.
pub fn policy_text(policy: &Policy) -> PolicyText {
    match serialize_policy(policy) {
        Ok(text) => {
            let document = parse_policy(&text);
            PolicyText {
                text,
                valid: document.valid(),
                diagnostics: document.diagnostics,
                policy: document.policy,
            }
        }
        Err(message) => PolicyText {
            text: String::new(),
            valid: false,
            diagnostics: vec![Diagnostic {
                severity: "error".to_string(),
                message,
                line: None,
            }],
            policy: None,
        },
    }
}

/// A ruleset name must be a single safe file name.
fn valid_ruleset_name(name: &str) -> Result<String> {
    let trimmed = name.trim();
    if trimmed.is_empty()
        || trimmed.len() > 60
        || !trimmed.chars().all(|character| {
            character.is_ascii_alphanumeric() || character == '-' || character == '_'
        })
    {
        return Err(AppError::Invalid(
            "a ruleset name uses letters, digits, dash or underscore (max 60)".to_string(),
        ));
    }
    Ok(trimmed.to_string())
}

fn rule_kinds() -> Vec<String> {
    RuleKind::ALL
        .iter()
        .map(|kind| kind.as_str().to_string())
        .collect()
}

/// One named policy document under `.codecursor/architecture/`.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct RulesetSummary {
    pub name: String,
    pub path: String,
    pub valid: bool,
    pub layers: usize,
    pub rules: usize,
    /// The document is byte-identical to the active policy.
    pub active: bool,
}

/// An evaluation stored for history, with what changed since the previous one.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ArchitectureEvaluationView {
    pub check: ArchitectureCheckView,
    pub evaluation: ArchitectureEvaluation,
    pub previous: Option<ArchitectureEvaluation>,
    pub new_violations: Vec<Violation>,
    pub resolved_violations: Vec<Violation>,
}

fn violation_key(violation: &Violation) -> String {
    format!(
        "{}|{}|{}|{}",
        violation.rule_id,
        violation.source,
        violation.target,
        violation.path.join(">")
    )
}

/// One evaluated policy plus the size of the graph it was checked against.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ArchitectureCheckView {
    pub policy: ArchitecturePolicyView,
    pub files: usize,
    pub edges: usize,
    pub external: usize,
    pub report: ComplianceReport,
}

fn policy_view(path: &Path, exists: bool, text: String) -> ArchitecturePolicyView {
    let rendered = path.to_string_lossy().to_string();
    if !exists {
        return ArchitecturePolicyView {
            path: rendered,
            exists: false,
            text,
            valid: false,
            diagnostics: Vec::new(),
            policy: None,
            rule_kinds: rule_kinds(),
        };
    }
    let document = parse_policy(&text);
    ArchitecturePolicyView {
        path: rendered,
        exists: true,
        valid: document.valid(),
        diagnostics: document.diagnostics,
        policy: document.policy,
        text: document.text,
        rule_kinds: rule_kinds(),
    }
}

impl AppService {
    fn policy_file(&self, repository_id: i64) -> Result<PathBuf> {
        let repository = self
            .database()
            .repository(repository_id)?
            .ok_or_else(|| AppError::RepositoryNotFound(repository_id.to_string()))?;
        Ok(PathBuf::from(&repository.root)
            .join(".codecursor")
            .join("architecture.toml"))
    }

    /// Reads and validates the policy of a repository. A missing file is not
    /// an error: `exists` is false and the text is empty.
    pub fn architecture_policy(&self, repository_id: i64) -> Result<ArchitecturePolicyView> {
        let path = self.policy_file(repository_id)?;
        let exists = path.exists();
        let text = if exists {
            std::fs::read_to_string(&path)?
        } else {
            String::new()
        };
        Ok(policy_view(&path, exists, text))
    }

    /// Validates and writes the policy. An invalid document is returned with
    /// its diagnostics and is not written.
    pub fn save_architecture_policy(
        &self,
        repository_id: i64,
        text: &str,
    ) -> Result<ArchitecturePolicyView> {
        let path = self.policy_file(repository_id)?;
        let document = parse_policy(text);
        if !document.valid() {
            return Ok(ArchitecturePolicyView {
                path: path.to_string_lossy().to_string(),
                exists: path.exists(),
                text: text.to_string(),
                valid: false,
                diagnostics: document.diagnostics,
                policy: document.policy,
                rule_kinds: rule_kinds(),
            });
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&path, text)?;
        Ok(policy_view(&path, true, text.to_string()))
    }

    /// Evaluates the policy, stores the result and reports the violations that
    /// are new or resolved since the previous stored evaluation.
    pub fn architecture_evaluate(&self, repository_id: i64) -> Result<ArchitectureEvaluationView> {
        let check = self.architecture_check(repository_id)?;
        let previous = self
            .database()
            .latest_architecture_evaluation(repository_id)?;
        let previous_violations: Vec<Violation> = previous
            .as_ref()
            .and_then(|entry| serde_json::from_str(&entry.violations_json).ok())
            .unwrap_or_default();
        let previous_keys: BTreeSet<String> =
            previous_violations.iter().map(violation_key).collect();
        let current_keys: BTreeSet<String> =
            check.report.violations.iter().map(violation_key).collect();
        let new_violations: Vec<Violation> = check
            .report
            .violations
            .iter()
            .filter(|entry| !previous_keys.contains(&violation_key(entry)))
            .cloned()
            .collect();
        let resolved_violations: Vec<Violation> = previous_violations
            .into_iter()
            .filter(|entry| !current_keys.contains(&violation_key(entry)))
            .collect();
        let input = NewArchitectureEvaluation {
            compliance: check.report.compliance,
            violations: check.report.violations.len() as u32,
            errors: check.report.counts.errors as u32,
            warnings: check.report.counts.warnings as u32,
            infos: check.report.counts.infos as u32,
            violations_json: serde_json::to_string(&check.report.violations)
                .unwrap_or_else(|_| "[]".to_string()),
        };
        self.database()
            .store_architecture_evaluation(repository_id, &input)?;
        let evaluation = self
            .database()
            .architecture_evaluations(repository_id, 1)?
            .into_iter()
            .next()
            .ok_or_else(|| AppError::Invalid("the stored evaluation disappeared".to_string()))?;
        Ok(ArchitectureEvaluationView {
            check,
            evaluation,
            previous,
            new_violations,
            resolved_violations,
        })
    }

    /// Named rulesets stored beside the active policy. A ruleset is active
    /// when it is byte-identical to `.codecursor/architecture.toml`.
    pub fn architecture_rulesets(&self, repository_id: i64) -> Result<Vec<RulesetSummary>> {
        let repository = self
            .database()
            .repository(repository_id)?
            .ok_or_else(|| AppError::RepositoryNotFound(repository_id.to_string()))?;
        let root = PathBuf::from(&repository.root);
        let active = std::fs::read_to_string(root.join(".codecursor").join("architecture.toml"))
            .unwrap_or_default();
        let directory = root.join(".codecursor").join("architecture");
        let Ok(entries) = std::fs::read_dir(&directory) else {
            return Ok(Vec::new());
        };
        let mut rulesets = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|value| value.to_str()) != Some("toml") {
                continue;
            }
            let Some(name) = path.file_stem().and_then(|value| value.to_str()) else {
                continue;
            };
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            let document = parse_policy(&text);
            rulesets.push(RulesetSummary {
                name: name.to_string(),
                path: path.to_string_lossy().to_string(),
                valid: document.valid(),
                layers: document
                    .policy
                    .as_ref()
                    .map(|policy| policy.layers.len())
                    .unwrap_or(0),
                rules: document
                    .policy
                    .as_ref()
                    .map(|policy| policy.rules.len())
                    .unwrap_or(0),
                active: !active.is_empty() && text == active,
            });
        }
        rulesets.sort_by(|left, right| left.name.cmp(&right.name));
        Ok(rulesets)
    }

    /// Writes a named ruleset. The name is restricted to a safe file name and
    /// the document must validate before anything is written.
    pub fn save_architecture_ruleset(
        &self,
        repository_id: i64,
        name: &str,
        text: &str,
    ) -> Result<RulesetSummary> {
        let name = valid_ruleset_name(name)?;
        let document = parse_policy(text);
        if !document.valid() {
            let reason = document
                .diagnostics
                .iter()
                .find(|entry| entry.is_error())
                .map(|entry| entry.message.clone())
                .unwrap_or_else(|| "the policy is not valid".to_string());
            return Err(AppError::Invalid(format!(
                "ruleset `{name}` is not valid: {reason}"
            )));
        }
        let path = self.ruleset_file(repository_id, &name)?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&path, text)?;
        self.architecture_rulesets(repository_id)?
            .into_iter()
            .find(|entry| entry.name == name)
            .ok_or_else(|| AppError::Invalid("the saved ruleset disappeared".to_string()))
    }

    /// Copies a ruleset over the active policy and returns the new view.
    pub fn activate_architecture_ruleset(
        &self,
        repository_id: i64,
        name: &str,
    ) -> Result<ArchitecturePolicyView> {
        let name = valid_ruleset_name(name)?;
        let text = std::fs::read_to_string(self.ruleset_file(repository_id, &name)?)?;
        let document = parse_policy(&text);
        if !document.valid() {
            return Err(AppError::Invalid(format!(
                "ruleset `{name}` is not valid and was not activated"
            )));
        }
        self.save_architecture_policy(repository_id, &text)
    }

    /// Deletes a named ruleset. The active policy file is never touched.
    pub fn delete_architecture_ruleset(&self, repository_id: i64, name: &str) -> Result<bool> {
        let name = valid_ruleset_name(name)?;
        let path = self.ruleset_file(repository_id, &name)?;
        if !path.exists() {
            return Ok(false);
        }
        std::fs::remove_file(path)?;
        Ok(true)
    }

    fn ruleset_file(&self, repository_id: i64, name: &str) -> Result<PathBuf> {
        let repository = self
            .database()
            .repository(repository_id)?
            .ok_or_else(|| AppError::RepositoryNotFound(repository_id.to_string()))?;
        Ok(PathBuf::from(&repository.root)
            .join(".codecursor")
            .join("architecture")
            .join(format!("{name}.toml")))
    }

    /// Evaluates the stored policy against the stored dependency graph.
    pub fn architecture_check(&self, repository_id: i64) -> Result<ArchitectureCheckView> {
        let policy = self.architecture_policy(repository_id)?;
        if !policy.valid {
            let reason = policy
                .diagnostics
                .iter()
                .find(|entry| entry.is_error())
                .map(|entry| entry.message.clone())
                .unwrap_or_else(|| format!("{} is missing or empty", POLICY_PATH));
            return Err(AppError::Invalid(format!(
                "architecture policy is not valid: {reason}"
            )));
        }
        let parsed = policy.policy.as_ref().ok_or_else(|| {
            AppError::Invalid("architecture policy could not be parsed".to_string())
        })?;

        let files = self.database().all_files(repository_id)?;
        let edges = self.database().all_edges(repository_id)?;
        let imports = self.database().all_imports(repository_id)?;
        let graph = GraphInput {
            files: files.iter().map(|file| file.path.clone()).collect(),
            edges: edges
                .iter()
                .map(|edge| (edge.source.clone(), edge.target.clone()))
                .collect(),
            external: imports
                .iter()
                .filter(|import| import.status == "external")
                .map(|import| {
                    (
                        import.path.clone(),
                        import
                            .package
                            .clone()
                            .unwrap_or_else(|| import.specifier.clone()),
                    )
                })
                .collect(),
        };
        let report = evaluate(parsed, &graph);
        Ok(ArchitectureCheckView {
            policy,
            files: graph.files.len(),
            edges: graph.edges.len(),
            external: graph.external.len(),
            report,
        })
    }
}
