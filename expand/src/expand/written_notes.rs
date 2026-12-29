use std::rc::Rc;

use super::budget_arena::BudgetId;
use crate::reader::Form;

#[derive(Default)]
pub(super) struct WrittenNotes {
    kept: Option<Vec<WrittenNote>>,
}

pub(super) struct WrittenNote {
    pub(super) writer: BudgetId,
    pub(super) key: Rc<str>,
    pub(super) note: Form,
}

impl WrittenNotes {
    pub(super) fn keeping() -> Self {
        Self {
            kept: Some(Vec::new()),
        }
    }

    pub(super) fn add(&mut self, writer: BudgetId, key: &str, note: &Form) {
        if let Some(kept) = &mut self.kept {
            kept.push(WrittenNote {
                writer,
                key: key.into(),
                note: note.clone(),
            });
        }
    }

    pub(super) fn take(&mut self) -> Vec<WrittenNote> {
        self.kept.take().unwrap_or_default()
    }
}
