use super::{DeferralAccess, ReportAccess};
use crate::core::{BindingId, Pattern};
use crate::diagnostic::Diagnostic;
use crate::types::body_scope::BodyScope;
use crate::types::copied_out::FunctionCopy;
use crate::types::forms::{
    FunctionCopying, FunctionFrames, LocalScope, LocalTypes, PatternLowering, RecurTargets,
    TryTargets, VariantArms,
};
use crate::types::function_frame::FunctionFrame;
use crate::types::inferred_span::{InferredSpan, InferredSpanHolder};
use crate::types::passing::PassingBorrows;
use crate::types::pattern_typing::PatternTyping;
use crate::types::recur_target::RecurTarget;
use crate::types::reports::RecoveredPattern;
use crate::types::try_target::TryTarget;
use crate::types::ty::Type;
use crate::types::typed::{TypedExpr, TypedExprKind, TypedLeaf, TypedPattern};
use crate::types::variant_arm_reference::VariantArmReference;
use crate::types::written_parameters::WrittenExtent;

pub(in crate::types) trait ScopeAccess {
    fn scope(&self) -> &BodyScope;
    fn scope_mut(&mut self) -> &mut BodyScope;
}

impl<C: ScopeAccess> InferredSpanHolder for C {
    fn inferred_span_mut(&mut self) -> &mut InferredSpan {
        self.scope_mut().inferred_span_mut()
    }
}

impl<C: ScopeAccess> LocalScope for C {
    fn bind_local(&mut self, binding: BindingId, ty: Type, extent: WrittenExtent) {
        self.scope_mut().locals_mut().bind(binding, ty, extent);
    }
}

impl<C: ScopeAccess> FunctionCopying for C {
    fn copy_bound_function(&self, value: TypedExpr) -> TypedExpr {
        if self.binds_function(&value) {
            FunctionCopy::of(value)
        } else {
            value
        }
    }

    fn binds_function(&self, value: &TypedExpr) -> bool {
        matches!(value.kind, TypedExprKind::Leaf(TypedLeaf::Local(binding))
            if self.scope().locals().copies_function(binding))
    }
}

impl<C: ScopeAccess> LocalTypes for C {
    fn local_type(&self, binding: BindingId) -> Type {
        (self.scope().locals().type_of(binding))
            .expect("expansion checks that a local is bound before its use")
            .clone()
    }
}

impl<C: ScopeAccess> VariantArms for C {
    fn variant_arm(&self, binding: BindingId) -> Option<VariantArmReference> {
        self.scope().locals().variant_arm(binding)
    }
}

impl<C: ScopeAccess> RecurTargets for C {
    fn recur_target(&self) -> RecurTarget {
        self.scope()
            .frame()
            .expect("expansion checks that `recur` is inside a function")
            .recur_target()
            .clone()
    }
}

impl<C: ScopeAccess> TryTargets for C {
    fn try_target(&self) -> TryTarget {
        self.scope()
            .frame()
            .expect("expansion checks that `try` is inside a function")
            .try_target()
            .clone()
    }
}

impl<C: ScopeAccess> FunctionFrames for C {
    fn within_frame<T>(&mut self, frame: FunctionFrame, body: impl FnOnce(&mut Self) -> T) -> T {
        let enclosing = self.scope_mut().enter_frame(frame);
        let result = body(self);
        self.scope_mut().restore_frame(enclosing);
        result
    }

    fn is_inside_function(&self) -> bool {
        self.scope().is_inside_function()
    }
}

impl<C> PatternLowering for C
where
    C: ScopeAccess + DeferralAccess + ReportAccess,
{
    fn lower_pattern(
        &mut self,
        pattern: &Pattern,
        matched: &Type,
    ) -> Result<TypedPattern, Diagnostic> {
        let PassingBorrows {
            tables,
            unifier,
            locals,
            ..
        } = self.passing_borrows();
        let lowered =
            PatternTyping::new(tables, unifier, locals).lower_pattern(pattern, matched, None);
        if !self.reports().recovery.passes_over_errors() {
            return lowered;
        }
        let recovered = RecoveredPattern::new(pattern);
        let PassingBorrows {
            unifier, locals, ..
        } = self.passing_borrows();
        let typed = lowered.unwrap_or_else(|_| recovered.bind_any_value(unifier, locals));
        let mut recovery = std::mem::take(&mut self.reports_mut().recovery);
        recovered.note_binders(self.scope().locals(), &mut recovery);
        self.reports_mut().recovery = recovery;
        Ok(typed)
    }
}
