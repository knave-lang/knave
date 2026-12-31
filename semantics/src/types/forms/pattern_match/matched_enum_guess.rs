use std::rc::Rc;

use crate::core::{Arm, BindingId, ModulePath, Pattern, PatternKind};
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::forms::{Bindings, VariantOwners};
use crate::types::problems::CaseProblems;

pub(super) struct MatchedEnumGuess {
    fitting: Option<Vec<BindingId>>,
    first: Option<(Rc<str>, Span)>,
}

impl MatchedEnumGuess {
    pub(super) fn of<C: VariantOwners>(arms: &[Arm], context: &mut C) -> Self {
        let mut guess = Self {
            fitting: None,
            first: None,
        };
        for arm in arms {
            guess.collect_arm_candidates(context, &arm.pattern);
        }
        guess
    }

    pub(super) fn owner<C: Bindings>(self, context: &C) -> Result<Option<BindingId>, Diagnostic> {
        let Some(mut fitting) = self.fitting else {
            return Ok(None);
        };
        fitting.sort();
        fitting.dedup();
        match fitting.as_slice() {
            [] => Ok(None),
            [owner] => Ok(Some(*owner)),
            _ => {
                let (name, span) = self
                    .first
                    .expect("a fitting enum comes from a variant pattern");
                let names: Vec<String> =
                    (fitting.iter().map(|owner| context.shown_name(*owner))).collect();
                let qualified = ModulePath::joined(&[&context.binding_name(fitting[0]), &name]);
                Err(CaseProblems::ambiguous_arm(&names, &qualified, span))
            }
        }
    }

    fn collect_arm_candidates<C: VariantOwners>(&mut self, context: &mut C, pattern: &Pattern) {
        let (name, candidates): (Rc<str>, &[BindingId]) = match &pattern.kind {
            PatternKind::Variant(binding, _) => (
                context.variant_name(*binding),
                std::slice::from_ref(binding),
            ),
            PatternKind::ShortVariant {
                name, candidates, ..
            }
            | PatternKind::BareName {
                name, candidates, ..
            } => (name.clone(), candidates),
            _ => return,
        };
        let owners: Vec<BindingId> = candidates
            .iter()
            .map(|binding| context.variant_owner(*binding))
            .collect();
        self.fitting = Some(match self.fitting.take() {
            Some(current) => current
                .into_iter()
                .filter(|owner| owners.contains(owner))
                .collect(),
            None => owners,
        });
        self.first.get_or_insert((name, pattern.span));
    }
}
