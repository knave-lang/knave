use crate::diagnostic::{Diagnostic, DiagnosticCode, Label};
use crate::ownership::needs_ownership_problems::NeedsOwnershipProblems;
use crate::ownership::owning_parameter::OwningParameter;
use crate::ownership::owning_parameter_problems::OwningParameterProblems;
use crate::ownership::text::refusals::refused_value::RefusedValue;
use crate::source::Span;

pub struct RefusedText<'p> {
    pub span: Span,
    pub value: RefusedValue<'p>,
    pub owner: TextOwner<'p>,
}

impl RefusedText<'_> {
    pub fn told_once(refused: impl Iterator<Item = Self>) -> Vec<Self> {
        let mut told: Vec<Self> = Vec::new();
        for text in refused {
            match told.iter_mut().find(|known| known.span == text.span) {
                Some(known) if known.owner.detail() < text.owner.detail() => *known = text,
                Some(known) if known.owner.detail() > text.owner.detail() => {}
                _ => told.push(text),
            }
        }
        told
    }
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum OwnerDetail {
    Unnamed,
    Branches,
    Named,
}

impl TextOwner<'_> {
    fn detail(&self) -> OwnerDetail {
        match self {
            Self::Parameter(_) | Self::Slot { shown: Some(_), .. } => OwnerDetail::Named,
            Self::Branches { .. } => OwnerDetail::Branches,
            Self::Slot { shown: None, .. } | Self::Call(_) => OwnerDetail::Unnamed,
        }
    }
}

pub enum TextOwner<'p> {
    Parameter(OwningParameter<'p>),
    Slot {
        shown: Option<String>,
        owned_by: Option<Span>,
    },
    Call(Span),
    Branches {
        owned: Option<Span>,
    },
}

pub struct StoredTextProblems;

impl StoredTextProblems {
    const UNNAMED_SLOT: &'static str = "this use";

    pub fn needs_owned_text(refused: &RefusedText<'_>) -> Diagnostic {
        let diagnostic = Diagnostic::error(
            DiagnosticCode::NEEDS_OWNERSHIP,
            format!(
                "{}, but {}",
                refused.value.shown(),
                Self::need(&refused.owner)
            ),
            Label::new(refused.span, "this needs owned text"),
        );
        Self::with_cause(diagnostic, &refused.owner).with_help(
            NeedsOwnershipProblems::owned_text_help(&refused.value.origin, refused.span),
        )
    }

    fn need(owner: &TextOwner<'_>) -> String {
        match owner {
            TextOwner::Parameter(owner) => OwningParameterProblems::need(owner),
            TextOwner::Slot { shown, .. } => {
                let slot = shown.as_deref().unwrap_or(Self::UNNAMED_SLOT);
                format!("{slot} needs owned text")
            }
            TextOwner::Call(_) => "this call needs owned text".to_string(),
            TextOwner::Branches { .. } => "another branch is owned text".to_string(),
        }
    }

    fn with_cause(diagnostic: Diagnostic, owner: &TextOwner<'_>) -> Diagnostic {
        match owner {
            TextOwner::Parameter(owner) => {
                NeedsOwnershipProblems::with_owner(diagnostic, Some(owner))
            }
            TextOwner::Slot { shown, owned_by } => {
                let slot = shown.as_deref().unwrap_or(Self::UNNAMED_SLOT);
                (owned_by.iter())
                    .map(|made| {
                        Label::new(
                            *made,
                            format!("{slot} needs owned text because of this value"),
                        )
                    })
                    .fold(diagnostic, Diagnostic::with_label)
            }
            TextOwner::Call(call) => {
                diagnostic.with_label(Label::new(*call, "this call takes owned text"))
            }
            TextOwner::Branches { owned } => (owned.iter())
                .map(|owned| Label::new(*owned, "this branch is owned text"))
                .fold(diagnostic, Diagnostic::with_label),
        }
    }
}
