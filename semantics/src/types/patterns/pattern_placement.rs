use std::rc::Rc;

use super::pattern_fields::PatternFields;
use crate::core::{FieldLabel, Pattern, PatternArguments, PatternKind};
use crate::diagnostic::{Diagnostic, SimilarName};
use crate::source::Span;
use crate::types::problems::TypeProblems;
use crate::types::ty::OwnerName;

pub type ShowOwnerName<'o> = &'o dyn Fn() -> String;

pub struct PatternPlacement<'a> {
    written: &'a PatternArguments,
    skipped_field: Pattern,
    span: Span,
}

impl<'a> PatternPlacement<'a> {
    pub fn new(written: &'a PatternArguments, span: Span) -> Self {
        Self {
            written,
            skipped_field: Pattern::new(PatternKind::Wildcard, span),
            span,
        }
    }

    pub fn place(
        &self,
        show_owner: ShowOwnerName<'_>,
        fields: &PatternFields<'_>,
    ) -> Result<Vec<&Pattern>, Diagnostic> {
        self.reject_mixed_forms(show_owner, fields)?;
        match (self.written.labeled().next(), fields) {
            (None, _) => self.by_position(show_owner, fields.count()),
            (Some(_), PatternFields::Named(names)) => self.by_label(show_owner, names),
            (Some((label, _)), PatternFields::Positional(count)) => {
                Err(TypeProblems::label_on_positional_payload(
                    &OwnerName::unqualified(&show_owner()),
                    label,
                    *count,
                ))
            }
        }
    }

    fn reject_mixed_forms(
        &self,
        show_owner: ShowOwnerName<'_>,
        fields: &PatternFields<'_>,
    ) -> Result<(), Diagnostic> {
        let (Some((label, _)), Some(positional)) = (
            self.written.labeled().next(),
            self.written.positional().next(),
        ) else {
            return Ok(());
        };
        Err(match fields {
            PatternFields::Named(_) => {
                TypeProblems::mixed_named_pattern(&show_owner(), label.span, positional.span)
            }
            PatternFields::Positional(count) => TypeProblems::mixed_positional_pattern(
                &show_owner(),
                label.span,
                positional.span,
                *count,
            ),
        })
    }

    fn by_position(
        &self,
        show_owner: ShowOwnerName<'_>,
        expected: usize,
    ) -> Result<Vec<&Pattern>, Diagnostic> {
        let found = self.written.positional().count();
        if expected != found {
            return Err(TypeProblems::pattern_count(
                &show_owner(),
                expected,
                found,
                self.span,
            ));
        }
        Ok(self.written.positional().collect())
    }

    fn by_label(
        &self,
        show_owner: ShowOwnerName<'_>,
        names: &[&str],
    ) -> Result<Vec<&Pattern>, Diagnostic> {
        let mut slots: Vec<Option<(&FieldLabel, &Pattern)>> = vec![None; names.len()];
        for (label, pattern) in self.written.labeled() {
            let Some(index) = names.iter().position(|name| *name == &*label.name) else {
                return Err(Self::unknown_field(show_owner, label, names));
            };
            if let Some((first, _)) = slots[index] {
                return Err(TypeProblems::repeated_pattern_field(
                    &show_owner(),
                    label,
                    first.span,
                ));
            }
            let Some(pattern) = pattern else {
                return Err(TypeProblems::keyword_without_pattern(label));
            };
            slots[index] = Some((label, pattern));
        }
        Ok(slots
            .into_iter()
            .map(|slot| slot.map_or(&self.skipped_field, |(_, pattern)| pattern))
            .collect())
    }

    fn unknown_field(
        show_owner: ShowOwnerName<'_>,
        label: &FieldLabel,
        names: &[&str],
    ) -> Diagnostic {
        let names: Vec<Rc<str>> = names.iter().map(|name| Rc::from(*name)).collect();
        TypeProblems::unknown_pattern_field(
            &show_owner(),
            label,
            SimilarName::closest(&label.name, &names),
        )
    }
}
