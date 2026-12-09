//! Stored assistant conversations and the context preview.
//!
//! A conversation is persisted as messages, not as a copy of the assistant's
//! reasoning, and the preview renders the exact bounded bundle that would be
//! sent to a provider.

use serde::Serialize;

use crate::{AppError, AppService, ConversationRecord, MessageRecord, NewMessage, Result};

/// A stored conversation with its messages.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ConversationView {
    pub conversation: ConversationRecord,
    pub messages: Vec<MessageRecord>,
}

impl AppService {
    /// Persists a conversation and returns the stored record.
    pub fn save_conversation(
        &self,
        repository_id: i64,
        title: &str,
        messages: &[NewMessage],
    ) -> Result<ConversationView> {
        if title.trim().is_empty() {
            return Err(AppError::Invalid(
                "a conversation needs a title".to_string(),
            ));
        }
        if messages.is_empty() {
            return Err(AppError::Invalid(
                "a conversation needs at least one message".to_string(),
            ));
        }
        let id = self
            .database()
            .save_conversation(repository_id, title, messages)?;
        self.conversation(id)?
            .ok_or_else(|| AppError::Invalid("the saved conversation disappeared".to_string()))
    }

    /// Stored conversations of a repository, newest first.
    pub fn conversations(&self, repository_id: i64) -> Result<Vec<ConversationRecord>> {
        Ok(self.database().conversations(repository_id, 100)?)
    }

    /// Reopens one conversation, or `None` when it does not exist.
    pub fn conversation(&self, id: i64) -> Result<Option<ConversationView>> {
        let Some(conversation) = self.database().conversation(id)? else {
            return Ok(None);
        };
        let messages = self.database().conversation_messages(id)?;
        Ok(Some(ConversationView {
            conversation,
            messages,
        }))
    }

    /// Deletes a conversation and its messages.
    pub fn delete_conversation(&self, id: i64) -> Result<bool> {
        Ok(self.database().delete_conversation(id)?)
    }

    /// The rendered context bundle for a question, exactly as the assistant
    /// would send it (bounded by its character budget).
    pub fn context_preview(
        &self,
        repository_id: i64,
        question: &str,
        kind: Option<&str>,
        subject: Option<&str>,
    ) -> Result<String> {
        let mut bundle = self.context_bundle(repository_id, question.trim(), 20)?;
        if let Some(kind) = kind {
            bundle.investigation = self.investigation_context(repository_id, kind, subject)?;
        }
        Ok(bundle.render())
    }
}
