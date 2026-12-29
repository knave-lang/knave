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
    pub(super) fn ahead_of(body: Vec<Fragment>, prologue: &[Self]) -> Vec<Fragment> {
        let mut fragments = Vec::new();
        for entry in prologue {
            fragments.push(Fragment::Newline);
            fragments.push(Fragment::Text(entry.statement().to_string()));
        }
        if !fragments.is_empty() && !matches!(body.first(), Some(Fragment::Newline)) {
            fragments.push(Fragment::Newline);
        }
        fragments.extend(body);
        fragments
    }

    pub(super) fn statement(&self) -> &str {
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
