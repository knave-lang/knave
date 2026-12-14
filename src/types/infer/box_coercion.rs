use crate::core::BindingId;
use crate::source::Span;
use crate::types::GenericAnswer;
use crate::types::checker::TypeChecker;
use crate::types::forms::{BoxCoercion, MissingTraitReports};
use crate::types::ty::{Bound, Type};

impl BoxCoercion for TypeChecker {
    fn require_boxed_trait(&mut self, trait_binding: BindingId, boxed: &Type, span: Span) {
        let bound = Bound::plain(trait_binding);
        let satisfied =
            self.declarations
                .traits()
                .table
                .satisfies(&bound, boxed, &GenericAnswer::never());
        if !satisfied {
            self.report_missing_trait(&bound, boxed, span);
        }
    }
}
