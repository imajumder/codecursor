//! Architecture Constitution: the policy file of a repository, validated and
//! evaluated by the shared service layer.
//!
//! The policy lives at `.codecursor/architecture.toml` in the repository root.
//! Saving validates first and never writes an invalid document. Evaluation uses
//! the stored file graph (`edges`) and the stored imports, so the CLI, the
//! desktop and the tests all see the same result.

use std::path::{Path, PathBuf};

use codecursor_architecture::{
    evaluate, parse_policy, ComplianceReport, Diagnostic, GraphInput, Policy,
};
use serde::Serialize;

use crate::{AppError, AppService, Result};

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
            });
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&path, text)?;
        Ok(policy_view(&path, true, text.to_string()))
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
