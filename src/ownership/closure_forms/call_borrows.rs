use super::borrow_sources::CallbackInput;
use super::reference_layers::ReferenceLayers;
use crate::core::BindingId;
use crate::ownership::call_ties::CallTies;
use crate::ownership::result_ties::ResultTies;
use crate::ownership::signatures::{MethodElisions, TraitMethodElisions};
use crate::types::{
    DefinitionTable, MentionedGenerics, ParameterRole, PassedCall, PositionTie, ResultRegions,
    Type, TypedDefinition, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf, TypedProgram,
};

pub(super) struct BorrowingArgument {
    pub position: usize,
    pub depth: usize,
}

pub(super) enum InputBorrow {
    OfTheCall,
    Of(Vec<BorrowingArgument>),
}

pub(super) struct CallBorrows<'p> {
    program: &'p TypedProgram,
    definitions: &'p DefinitionTable<'p>,
    ties: ResultTies<'p>,
    layers: ReferenceLayers<'p>,
}

impl<'p> CallBorrows<'p> {
    pub(super) fn new(program: &'p TypedProgram, definitions: &'p DefinitionTable<'p>) -> Self {
        Self {
            program,
            definitions,
            ties: ResultTies::new(program),
            layers: ReferenceLayers::new(program),
        }
    }

    pub(super) fn held_by_result(&self, call: PassedCall, depth: usize) -> Vec<BorrowingArgument> {
        match self.declared_type(call.callee) {
            Some(Type::Function(_, parameters, result)) => {
                let mut borrowing = Self::through_generics(parameters, result, depth);
                if self.layers.hold_a_borrow(result, depth) {
                    borrowing.extend(self.lending(call));
                }
                borrowing
            }
            _ => self.held_by_undeclared_result(call, depth),
        }
    }

    pub(super) fn held_by_input(&self, passed: CallbackInput, depth: usize) -> InputBorrow {
        let Some((parameters, input)) = self.declared_input(passed) else {
            return Self::held_by_undeclared_input(passed, depth);
        };
        if !self.layers.hold_a_borrow(input, depth) {
            return InputBorrow::Of(Self::through_generics(parameters, input, depth));
        }
        match self.sharing_the_lifetime_of(passed) {
            Some(sharing) => InputBorrow::Of(sharing),
            None => InputBorrow::OfTheCall,
        }
    }

    pub(super) fn declares_a_function(&self, call: PassedCall, position: usize) -> bool {
        if let TypedExprKind::Leaf(TypedLeaf::Rust(template)) = &call.callee.kind {
            return template.takes_a_function(position);
        }
        let ty = (self.declared_type(call.callee)).unwrap_or(&call.callee.ty);
        ty.parameters()
            .and_then(|parameters| parameters.get(position))
            .is_some_and(|parameter| matches!(parameter, Type::Function(..)))
    }

    fn declared_input(&self, passed: CallbackInput) -> Option<(&'p [Type], &'p Type)> {
        let definition = self.definition(passed.call.callee)?;
        let parameters = definition.scheme.body.parameters()?;
        let inputs = parameters.get(passed.callback)?.parameters()?;
        Some((parameters, inputs.get(passed.input)?))
    }

    fn declared_type(&self, callee: &TypedExpr) -> Option<&'p Type> {
        self.definition(callee)
            .map(|definition| &definition.scheme.body)
    }

    fn definition(&self, callee: &TypedExpr) -> Option<&'p TypedDefinition> {
        self.definitions.called_definition(callee)
    }

    fn through_generics(parameters: &[Type], ty: &Type, depth: usize) -> Vec<BorrowingArgument> {
        MentionedGenerics::of(ty)
            .into_ids()
            .into_iter()
            .flat_map(|generic| {
                let layers = ReferenceLayers::above(ty, generic).unwrap_or_default();
                let inside = depth.saturating_sub(layers);
                (parameters.iter().enumerate()).filter_map(move |(position, parameter)| {
                    let layers = ReferenceLayers::above(parameter, generic)?;
                    let depth = ReferenceLayers::beneath(inside, layers);
                    Some(BorrowingArgument { position, depth })
                })
            })
            .collect()
    }

    fn held_by_undeclared_result(&self, call: PassedCall, depth: usize) -> Vec<BorrowingArgument> {
        let ties = self.ties.of(call);
        (0..call.arguments.len())
            .filter_map(|position| {
                let tie = match &ties {
                    Some(ties) => ties.tie_at(position)?,
                    None => PositionTie::Held,
                };
                let layers = usize::from(tie == PositionTie::HeldBeneath);
                let depth = ReferenceLayers::beneath(depth, layers);
                Some(BorrowingArgument { position, depth })
            })
            .collect()
    }

    fn held_by_undeclared_input(passed: CallbackInput, depth: usize) -> InputBorrow {
        let CallbackInput {
            call,
            callback,
            input,
        } = passed;
        let input_type = (call.arguments.get(callback))
            .and_then(|argument| argument.value.ty.parameters()?.get(input));
        let is_an_item = input_type.is_some_and(|input_type| {
            (call.arguments.iter().enumerate()).any(|(position, argument)| {
                position != callback && argument.value.ty.contains(input_type)
            })
        });
        if is_an_item {
            InputBorrow::Of(Self::every_other_argument(passed, depth))
        } else {
            InputBorrow::OfTheCall
        }
    }

    fn lending(&self, call: PassedCall) -> Vec<BorrowingArgument> {
        let ties = self.ties.of(call);
        (0..call.arguments.len())
            .filter(|position| {
                (ties.as_ref()).is_none_or(|ties| ties.tie_at(*position) == Some(PositionTie::Lent))
            })
            .map(|position| BorrowingArgument { position, depth: 0 })
            .collect()
    }

    fn every_other_argument(passed: CallbackInput, depth: usize) -> Vec<BorrowingArgument> {
        (0..passed.call.arguments.len())
            .filter(|position| *position != passed.callback)
            .map(|position| BorrowingArgument { position, depth })
            .collect()
    }

    fn sharing_the_lifetime_of(&self, passed: CallbackInput) -> Option<Vec<BorrowingArgument>> {
        let callee = passed.call.callee;
        let TypedExprKind::Leaf(TypedLeaf::Global(name)) = callee.kind else {
            return None;
        };
        let methods = self.program.declarations.traits().methods();
        if methods.trait_defining(name).is_some() {
            return self.sharing_in_method(name, passed);
        }
        match &self.definition(callee)?.value.kind {
            TypedExprKind::Fn(function) => self.sharing_in_function(function, passed),
            _ => None,
        }
    }

    fn sharing_in_method(
        &self,
        method: BindingId,
        passed: CallbackInput,
    ) -> Option<Vec<BorrowingArgument>> {
        let elisions = TraitMethodElisions::new(self.program);
        let lifetimes =
            MethodElisions::new(self.program, self.definitions, &elisions).lifetimes(method);
        if lifetimes.elided().contains(&passed.callback) {
            return None;
        }
        Some(Self::sharing_with(passed, |position| {
            lifetimes.takes_shared_lifetime(position)
        }))
    }

    fn sharing_in_function(
        &self,
        function: &TypedLambda,
        passed: CallbackInput,
    ) -> Option<Vec<BorrowingArgument>> {
        let ownership = &self.program.ownership;
        let callback = function.params.get(passed.callback)?.binding;
        let higher_ranked = ownership.regions.of(ParameterRole::HigherRanked, function);
        if higher_ranked.contains(&callback)
            || ownership.stored_function_parameters.contains(&callback)
        {
            return None;
        }
        let sharing = ResultRegions::of(&ownership.regions, function).sharing();
        Some(Self::sharing_with(passed, |position| {
            (function.params.get(position))
                .is_some_and(|parameter| sharing.contains(&parameter.binding))
        }))
    }

    fn sharing_with(
        passed: CallbackInput,
        shares: impl Fn(usize) -> bool,
    ) -> Vec<BorrowingArgument> {
        if !shares(passed.callback) {
            return Vec::new();
        }
        (0..passed.call.arguments.len())
            .filter(|position| *position != passed.callback && shares(*position))
            .map(|position| BorrowingArgument { position, depth: 0 })
            .collect()
    }
}
