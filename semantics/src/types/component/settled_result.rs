use super::{ComponentContext, CopiedResult};
use crate::core::BindingId;
use crate::types::forms::UnknownResolution;
use crate::types::ty::Type;
use crate::types::typed::{TypedExpr, TypedExprKind};

pub(super) struct SettledResult<'c, 'v, C> {
    context: &'c mut C,
    member: BindingId,
    value: &'v mut TypedExpr,
}

impl<'c, 'v, C: ComponentContext> SettledResult<'c, 'v, C> {
    pub(super) fn new(context: &'c mut C, member: BindingId, value: &'v mut TypedExpr) -> Self {
        Self {
            context,
            member,
            value,
        }
    }

    pub(super) fn borrow_a_view(&mut self) {
        let resolved = self.context.session().resolve(&self.value.ty);
        let viewed = (resolved.function_result()).filter(|result| result.is_held_as_view());
        if let Some(viewed) = viewed.cloned() {
            self.replace(Type::shared(viewed));
        }
    }

    pub(super) fn return_a_stored_reference(&mut self) {
        let TypedExprKind::Fn(lambda) = &self.value.kind else {
            return;
        };
        let stored = CopiedResult::new(self.context.session(), lambda).stored_reference();
        if let Some(stored) = stored {
            self.replace(stored);
        }
    }

    fn replace(&mut self, result: Type) {
        let resolved = self.context.session().resolve(&self.value.ty);
        let Type::Function(kind, parameters, _) = resolved else {
            return;
        };
        let replaced = Type::Function(kind, parameters, Box::new(result));
        self.value.ty = replaced.clone();
        let component = &mut self.context.schemes_mut().component;
        component.expect(self.member, replaced);
    }
}
