use super::fragment::Fragment;
use crate::core::BindingId;

pub(super) enum Prologue {
    Peel {
        binding: BindingId,
        statement: String,
        expression: String,
    },
    Destructure {
        statement: String,
    },
    Assign {
        statement: String,
    },
}

impl Prologue {
    pub(super) fn fragments(&self) -> [Fragment; 2] {
        [
            Fragment::Newline,
            Fragment::Text(self.statement().to_string()),
        ]
    }

    fn statement(&self) -> &str {
        match self {
            Prologue::Peel { statement, .. }
            | Prologue::Destructure { statement }
            | Prologue::Assign { statement } => statement,
        }
    }

    pub(super) fn expression_of(&self, binding: BindingId) -> Option<&str> {
        match self {
            Prologue::Peel {
                binding: peeled,
                expression,
                ..
            } if *peeled == binding => Some(expression),
            _ => None,
        }
    }
}
