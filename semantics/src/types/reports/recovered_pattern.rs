use super::{ErrorRecovery, PatternBinder, PatternBinders};
use crate::core::Pattern;
use crate::types::locals::Locals;
use crate::types::typed::{TypedPattern, TypedPatternKind};
use crate::types::unifier::Unifier;
use crate::types::written_parameters::WrittenExtent;

pub(in crate::types) struct RecoveredPattern<'p> {
    pattern: &'p Pattern,
}

impl<'p> RecoveredPattern<'p> {
    pub(in crate::types) fn new(pattern: &'p Pattern) -> Self {
        Self { pattern }
    }

    pub(in crate::types) fn bind_any_value(
        &self,
        unifier: &mut Unifier,
        locals: &mut Locals,
    ) -> TypedPattern {
        for binding in PatternBinders::of(self.pattern) {
            if locals.type_of(binding).is_none() {
                locals.bind(binding, unifier.fresh(), WrittenExtent::Nowhere);
            }
        }
        TypedPattern {
            kind: TypedPatternKind::Wildcard,
            boxed: false,
            span: self.pattern.span,
        }
    }

    pub(in crate::types) fn note_binders(&self, locals: &Locals, recovery: &mut ErrorRecovery) {
        for binding in PatternBinders::of(self.pattern) {
            let known = locals.type_of(binding).cloned();
            let binder = known.map_or(PatternBinder::NamesACase, PatternBinder::Typed);
            recovery.note(binding, binder);
        }
    }
}
