use super::{ComponentContext, CopiedResult};
use crate::core::BindingId;
use crate::types::forms::UnknownResolution;
use crate::types::ty::Type;
use crate::types::typed::{TypedExpr, TypedExprKind};

pub(super) struct SettledResult<'c, 'v, C> {
    context: &'c mut C,
    member: BindingId,
    value: &'v mut TypedExpr,
    resolved: Type,
}

impl<'c, 'v, C: ComponentContext> SettledResult<'c, 'v, C> {
    pub(super) fn new(context: &'c mut C, member: BindingId, value: &'v mut TypedExpr) -> Self {
        let resolved = context.session().resolve(&value.ty);
        Self {
            context,
            member,
            value,
            resolved,
        }
    }

    pub(super) fn borrow_a_view(&mut self) {
        let viewed = (self.resolved.function_result()).filter(|result| result.is_held_as_view());
        if let Some(viewed) = viewed.cloned() {
            self.replace(Type::shared(viewed));
        }
    }

    pub(super) fn return_a_stored_reference(&mut self) {
        let TypedExprKind::Fn(lambda) = &self.value.kind else {
            return;
        };
        if !self.returns_a_reference_to_a_reference() {
            return;
        }
        let stored = CopiedResult::new(self.context.session(), lambda).stored_reference();
        if let Some(stored) = stored {
            self.replace(stored);
        }
    }

    fn returns_a_reference_to_a_reference(&self) -> bool {
        (self.resolved.function_result()).is_some_and(|result| result.reference_depth() > 1)
    }

    fn replace(&mut self, result: Type) {
        let Type::Function(_, _, replaced) = &mut self.resolved else {
            return;
        };
        **replaced = result;
        let replaced = self.resolved.clone();
        self.value.ty = replaced.clone();
        let component = &mut self.context.schemes_mut().component;
        component.expect(self.member, replaced);
    }
}
