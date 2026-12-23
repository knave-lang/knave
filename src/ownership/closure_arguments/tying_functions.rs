use super::closure_tie::{ClosureTie, TiedLifetime};
use super::let_values::LetValues;
use crate::core::BindingId;
use crate::types::{
    DefinitionTable, ParameterRole, Type, TypeLifetimes, TypedBinder, TypedExpr, TypedExprKind,
    TypedLambda, TypedLeaf, TypedProgram,
};

#[derive(Clone, Copy)]
pub struct TyingFunctions<'p> {
    program: &'p TypedProgram,
    definitions: &'p DefinitionTable<'p>,
    lets: &'p LetValues<'p>,
}

impl<'p> TyingFunctions<'p> {
    pub fn new(
        program: &'p TypedProgram,
        definitions: &'p DefinitionTable<'p>,
        lets: &'p LetValues<'p>,
    ) -> Self {
        Self {
            program,
            definitions,
            lets,
        }
    }

    pub fn exist_in(program: &TypedProgram) -> bool {
        Self::any_local_closure_borrows_a_function(program)
            || Self::any_definition_takes_a_borrowing_function(program)
    }

    fn any_local_closure_borrows_a_function(program: &TypedProgram) -> bool {
        program
            .ownership
            .borrowing_lambdas
            .values()
            .any(|parameters| !parameters.is_empty())
    }

    fn any_definition_takes_a_borrowing_function(program: &TypedProgram) -> bool {
        program
            .modules
            .iter()
            .flat_map(|module| &module.definitions)
            .filter_map(|definition| definition.value.lambda_value())
            .flat_map(|lambda| &lambda.params)
            .any(|parameter| program.is_function_returning_borrow(&parameter.ty))
    }

    pub fn tie(&self, callee: &TypedExpr, position: usize) -> Option<ClosureTie> {
        match callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(closure)) => self.closure_tie(closure, position),
            _ => self.definition_tie(callee, position),
        }
    }

    fn closure_tie(&self, closure: BindingId, position: usize) -> Option<ClosureTie> {
        let borrowed = self.program.ownership.borrowing_lambdas.get(&closure)?;
        let parameter = (self.lets.value(closure)?.lambda_value()?.params)
            .get(position)
            .filter(|parameter| borrowed.contains(&parameter.binding))?;
        Some(ClosureTie {
            function: closure,
            parameter: parameter.span,
            lifetime: self.lifetime_in_closure(closure, &parameter.ty)?,
        })
    }

    fn lifetime_in_closure(&self, closure: BindingId, function: &Type) -> Option<TiedLifetime> {
        let forms = self.program.ownership.regions.closure_forms();
        let takes_any_lifetime = forms.lent_positions.contains_key(&closure);
        self.tied_lifetime(function)
            .filter(|lifetime| !(takes_any_lifetime && *lifetime == TiedLifetime::Enclosing))
    }

    fn definition_tie(&self, callee: &TypedExpr, position: usize) -> Option<ClosureTie> {
        let definition = self.definitions.called_definition(callee)?;
        let lambda = definition.value.lambda_value()?;
        let parameter = lambda.params.get(position)?;
        self.is_called_with_a_local(lambda, parameter)
            .then_some(ClosureTie {
                function: definition.binding,
                parameter: parameter.span,
                lifetime: TiedLifetime::EveryCaller,
            })
    }

    pub fn lends_briefly(&self, callee: &TypedExpr, position: usize) -> bool {
        self.definitions
            .called_definition(callee)
            .and_then(|definition| definition.value.lambda_value()?.params.get(position))
            .is_some_and(|parameter| self.names_no_lifetime(&parameter.ty))
    }

    fn names_no_lifetime(&self, function: &Type) -> bool {
        matches!(function, Type::Function(_, parameters, result)
        if !self.program.function_type_returns_borrow(result)
            && !Self::mentions_a_generic(result)
            && !parameters.iter().any(|parameter| {
                Self::mentions_a_generic(parameter)
                    || TypeLifetimes::of(parameter).names_written()
            }))
    }

    fn mentions_a_generic(ty: &Type) -> bool {
        matches!(ty, Type::Generic(_)) || ty.parts().into_iter().any(Self::mentions_a_generic)
    }

    fn is_called_with_a_local(&self, lambda: &TypedLambda, parameter: &TypedBinder) -> bool {
        self.tied_lifetime(&parameter.ty) == Some(TiedLifetime::EveryCaller)
            && self
                .program
                .ownership
                .regions
                .of(ParameterRole::HigherRanked, lambda)
                .contains(&parameter.binding)
    }

    fn tied_lifetime(&self, function: &Type) -> Option<TiedLifetime> {
        if self.leaves_its_result_to_rust(function) {
            None
        } else if self.program.type_holds_borrow(function) {
            Some(TiedLifetime::Enclosing)
        } else {
            self.program
                .is_function_returning_borrow(function)
                .then_some(TiedLifetime::EveryCaller)
        }
    }

    fn leaves_its_result_to_rust(&self, function: &Type) -> bool {
        matches!(function, Type::Function(_, _, result) if self.mentions_an_opaque_type(result))
    }

    fn mentions_an_opaque_type(&self, ty: &Type) -> bool {
        let rust_types = self.program.declarations.types().rust_types();
        matches!(ty, Type::Named(binding, _) if rust_types.is_opaque(*binding))
            || (ty.parts().into_iter()).any(|part| self.mentions_an_opaque_type(part))
    }
}
