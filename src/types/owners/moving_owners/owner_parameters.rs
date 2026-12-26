use std::rc::Rc;

use crate::core::BindingId;
use crate::types::ty::{GenericId, Type};
use crate::types::typed::{
    TypedBinder, TypedDefinition, TypedExpr, TypedExprKind, TypedLambda, TypedProgram,
};
use crate::types::unborrowed::Unborrowed;

pub(super) struct OwnerParameters<'p> {
    program: &'p TypedProgram,
    here_or_nested: Vec<&'p TypedBinder>,
}

impl<'p> OwnerParameters<'p> {
    pub(super) fn of(program: &'p TypedProgram, function: &'p TypedDefinition) -> Self {
        let mut here_or_nested = Vec::new();
        Self::collect(&function.value, &mut here_or_nested);
        Self {
            program,
            here_or_nested,
        }
    }

    fn collect(expr: &'p TypedExpr, found: &mut Vec<&'p TypedBinder>) {
        if let TypedExprKind::Fn(lambda) = &expr.kind {
            found.extend(&lambda.params);
        }
        for child in expr.children() {
            Self::collect(child, found);
        }
    }

    pub(super) fn owner_written_as(&self, parameter: BindingId) -> Option<(Rc<str>, GenericId)> {
        let written = self.program.bindings.get(parameter);
        let param = self.here_or_nested.iter().find(|param| {
            let known = self.program.bindings.get(param.binding);
            known.span() == written.span() && known.name() == written.name()
        })?;
        Some((written.shared_name(), Self::owner_of(param)?))
    }

    pub(super) fn only_parameter_of(
        program: &TypedProgram,
        lambda: &TypedLambda,
        owner: GenericId,
    ) -> Option<Rc<str>> {
        let mut params =
            (lambda.params.iter()).filter(|param| Self::owner_of(param) == Some(owner));
        let param = params.next()?;
        params
            .next()
            .is_none()
            .then(|| program.bindings.get(param.binding).shared_name())
    }

    fn owner_of(param: &TypedBinder) -> Option<GenericId> {
        match Unborrowed::of(&param.ty) {
            Type::Generic(owner) => Some(*owner),
            _ => None,
        }
    }
}
