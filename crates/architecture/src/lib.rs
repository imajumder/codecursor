//! The Architecture Constitution: a versioned policy for a repository and a
//! deterministic evaluator for it.
//!
//! The policy lives in `.codecursor/architecture.toml` and is parsed by
//! [`policy::parse_policy`], which reports semantic and syntax problems with
//! line numbers where TOML provides them. [`evaluate::evaluate`] checks a
//! dependency graph against the policy and returns a [`evaluate::ComplianceReport`]
//! with every violation and its evidence path.
//!
//! Supported rule types (all validated, unknown types rejected):
//! `forbidden_dependency`, `allowed_dependency`, `layer_direction`,
//! `forbid_cycles`, `restricted_external`, `max_fan_in`, `max_fan_out`,
//! `protected_module` and `path_exclusion`.

pub mod evaluate;
pub mod policy;

pub use evaluate::{
    cycle_groups, evaluate, ComplianceReport, GraphInput, SeverityCounts, Violation,
};
pub use policy::{
    parse_policy, serialize_policy, validate, Diagnostic, Layer, Policy, PolicyDocument, Rule,
    RuleKind, Severity, POLICY_VERSION,
};
