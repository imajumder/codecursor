//! Core domain model for CodeCursor.
//!
//! This crate intentionally has no knowledge of storage, parsing or the UI.
//! It defines the vocabulary every other subsystem shares: languages, files,
//! symbols, relationships and the provenance attached to them.

pub mod error;
pub mod language;
pub mod model;
pub mod pathutil;
pub mod settings;

pub use error::{Error, Result};
pub use language::{Language, LanguageFamily};
pub use model::{
    EdgeKind, NodeRef, ParseStatus, Resolution, ResolutionStatus, SourceLocation, Symbol,
    SymbolKind,
};
pub use settings::ScanSettings;
