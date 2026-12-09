//! Grounded assistant answers built from the stored index.

use std::collections::BTreeSet;

use codecursor_ai::{
    build_prompt, fallback_answer, AiClient, ContextBundle, ContextCounts, ContextFile,
    ContextFinding, ContextImport, ContextInvestigation, ContextSymbol,
};

use crate::views::{AssistantAnswer, AssistantCitation};
use crate::{AppError, AppService, Result};

impl AppService {
    /// Build the context bundle for a repository, focused on one question.
    pub fn context_bundle(
        &self,
        repository_id: i64,
        question: &str,
        limit: usize,
    ) -> Result<ContextBundle> {
        let repository = self
            .database()
            .repository(repository_id)?
            .ok_or_else(|| AppError::RepositoryNotFound(repository_id.to_string()))?;
        let counts = self.database().counts(repository_id)?;
        let graph = self.load_graph(repository_id)?;
        let cycles = graph.cycles();

        let mut bundle = ContextBundle::new(repository.name.clone());
        bundle.counts = ContextCounts {
            files: counts.files,
            symbols: counts.symbols,
            edges: counts.edges,
            unresolved_imports: counts.unresolved_imports,
            external_imports: counts.external_imports,
            cycles: cycles.len() as u32,
            quality_findings: self.database().findings(repository_id, None)?.len() as u32,
        };
        bundle.languages = self
            .database()
            .language_stats(repository_id)?
            .into_iter()
            .map(|stat| (stat.language, stat.files, stat.lines))
            .collect();

        let mut files = self.database().all_files(repository_id)?;
        files.sort_by(|left, right| {
            right
                .dependent_count
                .cmp(&left.dependent_count)
                .then_with(|| right.line_count.cmp(&left.line_count))
                .then_with(|| left.path.cmp(&right.path))
        });
        bundle.files = files
            .iter()
            .take(limit.clamp(1, 40))
            .map(|file| ContextFile {
                path: file.path.clone(),
                language: file.language.clone(),
                line_count: file.line_count,
                dependents: file.dependent_count,
                dependencies: file.imported_count,
            })
            .collect();

        let question = question.trim();
        if !question.is_empty() {
            let outcome = self.search(repository_id, question, 20)?;
            bundle.symbols = outcome
                .hits
                .iter()
                .filter(|hit| hit.kind == "symbol")
                .take(20)
                .map(|hit| ContextSymbol {
                    name: hit.name.clone(),
                    kind: hit.detail.clone(),
                    path: hit.path.clone(),
                    line: self
                        .database()
                        .file_by_path(repository_id, &hit.path)
                        .ok()
                        .flatten()
                        .map(|_| 1u32)
                        .unwrap_or(0),
                })
                .collect();
            // Replace placeholder lines with the real symbol lines from the index.
            for symbol in bundle.symbols.iter_mut() {
                if let Ok(Some(file)) = self.database().file_by_path(repository_id, &symbol.path) {
                    let matches = self.database().symbols_for_file(file.id)?;
                    if let Some(found) = matches.iter().find(|entry| entry.name == symbol.name) {
                        symbol.line = found.line_start;
                        symbol.kind = found.kind.clone();
                    }
                }
            }
        }

        let imports = self
            .database()
            .imports_by_status(repository_id, "unresolved")?;
        bundle.imports = imports
            .iter()
            .take(15)
            .map(|import| ContextImport {
                importer: import.path.clone(),
                specifier: import.specifier.clone(),
                status: import.status.clone(),
                target: import.target.clone(),
            })
            .collect();

        bundle.findings = self
            .database()
            .findings(repository_id, None)?
            .into_iter()
            .take(20)
            .map(|finding| ContextFinding {
                rule_id: finding.rule_id,
                severity: finding.severity,
                path: finding.path,
                line: finding.line,
            })
            .collect();

        bundle.hotspots = self
            .database()
            .hot_files(repository_id, 10)?
            .into_iter()
            .map(|file| (file.path, file.commits))
            .collect();
        bundle.cycles = cycles
            .into_iter()
            .take(10)
            .map(|cycle| cycle.files)
            .collect();
        Ok(bundle)
    }

    /// Answer a question about a repository, using a provider only when enabled.
    pub fn ask(&self, repository_id: i64, question: &str, limit: usize) -> Result<AssistantAnswer> {
        self.ask_with_context(repository_id, question, limit, None)
    }

    /// Answer a question with investigation evidence assembled by another
    /// module. The evidence is part of the same grounded bundle, so the
    /// offline fallback sees it too.
    pub fn ask_with_context(
        &self,
        repository_id: i64,
        question: &str,
        limit: usize,
        investigation: Option<ContextInvestigation>,
    ) -> Result<AssistantAnswer> {
        let trimmed = question.trim();
        if trimmed.is_empty() {
            return Err(AppError::Invalid(
                "the question must not be empty".to_string(),
            ));
        }
        let mut bundle = self.context_bundle(repository_id, trimmed, limit)?;
        bundle.investigation = investigation;
        let context_chars = bundle.render().chars().count();
        let mut sources: BTreeSet<String> = BTreeSet::new();
        for file in &bundle.files {
            sources.insert(file.path.clone());
        }
        for symbol in &bundle.symbols {
            sources.insert(symbol.path.clone());
        }
        for finding in &bundle.findings {
            sources.insert(finding.path.clone());
        }
        let sources: Vec<String> = sources.into_iter().take(20).collect();
        // Citations are built only from the bundle, so every one of them is a
        // real indexed identity - a model can never introduce a path here.
        let mut citations: Vec<AssistantCitation> = Vec::new();
        let mut seen: BTreeSet<(String, u32)> = BTreeSet::new();
        for symbol in &bundle.symbols {
            if seen.insert((symbol.path.clone(), symbol.line)) {
                citations.push(AssistantCitation {
                    path: symbol.path.clone(),
                    line: symbol.line,
                    kind: "symbol".to_string(),
                });
            }
        }
        for finding in &bundle.findings {
            if seen.insert((finding.path.clone(), finding.line)) {
                citations.push(AssistantCitation {
                    path: finding.path.clone(),
                    line: finding.line,
                    kind: "finding".to_string(),
                });
            }
        }
        for file in &bundle.files {
            if seen.insert((file.path.clone(), 0)) {
                citations.push(AssistantCitation {
                    path: file.path.clone(),
                    line: 0,
                    kind: "file".to_string(),
                });
            }
        }
        citations.truncate(20);

        let config = self.ai_config()?;
        if config.enabled {
            let messages = build_prompt(trimmed, &bundle);
            match AiClient::new(config).and_then(|client| client.complete(&messages)) {
                Ok(completion) => {
                    return Ok(AssistantAnswer {
                        text: completion.text,
                        fallback: false,
                        provider: Some(completion.provider),
                        model: Some(completion.model),
                        latency_ms: completion.latency_ms,
                        context_chars,
                        sources,
                        citations: citations.clone(),
                    });
                }
                Err(error) => {
                    let mut text = fallback_answer(trimmed, &bundle);
                    text.push_str(&format!(
                        "\n\nProvider unavailable ({}), so this answer was produced from the index only.",
                        error
                    ));
                    return Ok(AssistantAnswer {
                        text,
                        fallback: true,
                        provider: None,
                        model: None,
                        latency_ms: 0,
                        context_chars,
                        sources,
                        citations: citations.clone(),
                    });
                }
            }
        }

        Ok(AssistantAnswer {
            text: fallback_answer(trimmed, &bundle),
            fallback: true,
            provider: None,
            model: None,
            latency_ms: 0,
            context_chars,
            sources,
            citations,
        })
    }
}
