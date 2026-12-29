use super::lent_renderings::LentRenderings;
use super::plan::EmitPlan;
use super::trait_method::TraitMethod;
use crate::core::BindingId;
use crate::types::{
    ClosureAnnotations, Type, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram,
};

pub(super) struct DeclaredParameters<'a> {
    program: &'a TypedProgram,
    plan: &'a EmitPlan<'a>,
}

impl<'a> DeclaredParameters<'a> {
    pub(super) fn new(program: &'a TypedProgram, plan: &'a EmitPlan<'a>) -> Self {
        Self { program, plan }
    }

    pub(super) fn of_borrowed<'c>(
        &self,
        callee: &'c TypedExpr,
        position: usize,
        argument: &TypedArgument,
    ) -> Option<&'c Type>
    where
        'a: 'c,
    {
        LentRenderings::may_replace(argument)
            .then(|| self.of_callee(callee).get(position))
            .flatten()
    }

    pub(super) fn of_callee<'c>(&self, callee: &'c TypedExpr) -> &'c [Type]
    where
        'a: 'c,
    {
        match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(function, _)) => self.of_definition(*function),
            _ => (callee.ty.parameters())
                .filter(|parameters| !self.are_left_out(parameters))
                .unwrap_or_default(),
        }
    }

    fn are_left_out(&self, parameters: &[Type]) -> bool {
        ClosureAnnotations::new(self.program).leave_out(parameters.iter())
    }

    pub(super) fn of_definition(&self, function: BindingId) -> &'a [Type] {
        (self.plan.definition(function))
            .and_then(|definition| definition.scheme.body.parameters())
            .unwrap_or_default()
    }

    pub(super) fn of_trait_method(&self, method: BindingId) -> &'a [Type] {
        let name = self.program.bindings.get(method).name();
        TraitMethod::of(self.program, method)
            .and_then(|method| {
                self.program
                    .declared_trait_method(method.info().trait_binding, name)
            })
            .map_or(&[], |declared| self.of_definition(declared.declaration()))
    }
}
