use super::borrowing_argument::BorrowingArgument;
use super::callback_input::CallbackInput;
use super::kept_parts::KeptParts;
use super::passage::Passage;
use super::reference_layers::ReferenceLayers;
use super::signature_reach::SignatureReach;
use super::stored_argument::StoredArgument;
use crate::core::BindingId;
use crate::ownership::call_ties::CallTies;
use crate::ownership::regions::UserRust;
use crate::ownership::result_ties::ResultTies;
use crate::ownership::signatures::{MethodElisions, TraitMethodElisions};
use crate::types::{
    DefinitionTable, ParameterRole, PassedCall, PositionTie, ResultRegions, Type, TypedDefinition,
    TypedExpr, TypedExprKind, TypedLambda, TypedLeaf, TypedProgram,
};

pub(super) struct HeldBorrows {
    pub arguments: Vec<BorrowingArgument>,
    pub may_hold_a_long_one: bool,
}

impl HeldBorrows {
    fn of(arguments: Vec<BorrowingArgument>) -> Self {
        Self {
            arguments,
            may_hold_a_long_one: false,
        }
    }

    fn unknown() -> Self {
        Self {
            arguments: Vec::new(),
            may_hold_a_long_one: true,
        }
    }
}

pub(super) enum InputBorrow {
    OfTheCall,
    Of(HeldBorrows),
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

    pub(super) fn held_by_result(&self, call: PassedCall, depth: usize) -> HeldBorrows {
        match self.declared_type(call.callee) {
            _ if self.user_rust().implements(call.callee) => HeldBorrows::unknown(),
            Some(Type::Function(_, parameters, result)) => {
                self.held_by_declared_result(call, (parameters, result), depth)
            }
            _ => HeldBorrows::of(self.held_by_undeclared_result(call, depth)),
        }
    }

    pub(super) fn held_by_input(&self, passed: CallbackInput, depth: usize) -> InputBorrow {
        let Some((parameters, input)) = self.declared_input(passed) else {
            return self.held_by_undeclared_input(passed, depth);
        };
        if !self.layers.hold_a_borrow(input, depth) {
            let signature = (parameters, input);
            let reach = SignatureReach::new(signature, &passed.call.callee.ty, self.layers);
            let arguments = reach.through_generics(depth);
            return InputBorrow::Of(self.given_by(passed.call, arguments));
        }
        match self.sharing_the_lifetime_of(passed) {
            Some(arguments) => InputBorrow::Of(HeldBorrows::of(arguments)),
            None => InputBorrow::OfTheCall,
        }
    }

    pub(super) fn passage_of_stored(&self, stored: StoredArgument) -> Passage {
        let StoredArgument {
            call,
            changed,
            position,
        } = stored;
        if self.user_rust().implements(call.callee) {
            return Passage::Possible;
        }
        match self.declared_type(call.callee).and_then(Type::parameters) {
            Some(parameters) => {
                let signature = (parameters, &parameters[changed]);
                SignatureReach::new(signature, &call.callee.ty, self.layers).passage(position, 0)
            }
            None => Self::passage_into(changed, position, &call.callee.ty),
        }
    }

    fn passage_into(changed: usize, position: usize, callee: &Type) -> Passage {
        let parameters = callee.parameters().unwrap_or_default();
        let is_kept = (parameters.get(changed).zip(parameters.get(position)))
            .is_some_and(|(target, stored)| target.contains(stored));
        if is_kept {
            Passage::Certain
        } else {
            Passage::Possible
        }
    }

    fn held_by_declared_result(
        &self,
        call: PassedCall,
        (parameters, result): (&'p [Type], &'p Type),
        depth: usize,
    ) -> HeldBorrows {
        let ties = self.ties.of(call);
        let lending: Vec<usize> = (0..call.arguments.len())
            .filter(|position| {
                (ties.as_ref()).is_none_or(|ties| ties.tie_at(*position) == Some(PositionTie::Lent))
            })
            .collect();
        let holds_its_own = self.layers.hold_a_borrow(result, depth);
        let reach = SignatureReach::new((parameters, result), &call.callee.ty, self.layers);
        let mut arguments = reach.through_generics(depth);
        if holds_its_own {
            arguments.extend(lending.iter().map(|position| reach.lent(*position)));
        }
        HeldBorrows {
            arguments,
            may_hold_a_long_one: holds_its_own && reach.has_an_untied_borrow(&lending),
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

    fn held_by_undeclared_result(&self, call: PassedCall, depth: usize) -> Vec<BorrowingArgument> {
        let ties = self.ties.of(call);
        (0..call.arguments.len())
            .filter_map(|position| {
                let tie = match &ties {
                    Some(ties) => ties.tie_at(position)?,
                    None => PositionTie::Held,
                };
                let layers = usize::from(tie == PositionTie::HeldBeneath);
                Some(BorrowingArgument {
                    position,
                    depth: ReferenceLayers::beneath(depth, layers),
                    passage: self.undeclared_passage(call, position, tie),
                })
            })
            .collect()
    }

    fn undeclared_passage(&self, call: PassedCall, position: usize, tie: PositionTie) -> Passage {
        let Type::Function(_, parameters, result) = &call.callee.ty else {
            return Passage::Possible;
        };
        let passes_whole = (parameters.get(position)).is_some_and(|parameter| {
            result.contains(parameter) || (tie == PositionTie::Lent && parameter.is_reference())
        });
        if passes_whole {
            Passage::Certain
        } else {
            Passage::Possible
        }
    }

    fn held_by_undeclared_input(&self, passed: CallbackInput, depth: usize) -> InputBorrow {
        let CallbackInput {
            call,
            callback,
            input,
        } = passed;
        let input_type = (call.arguments.get(callback))
            .and_then(|argument| argument.value.ty.parameters()?.get(input));
        let arguments: Vec<BorrowingArgument> = (call.arguments.iter().enumerate())
            .filter(|(position, _)| *position != callback)
            .map(|(position, argument)| BorrowingArgument {
                position,
                depth,
                passage: input_type.map_or(Passage::Possible, |item| {
                    KeptParts::new(self.layers).passage(&argument.value.ty, item)
                }),
            })
            .collect();
        let is_an_item = input_type.is_some_and(|input_type| {
            (call.arguments.iter().enumerate()).any(|(position, argument)| {
                position != callback && argument.value.ty.contains(input_type)
            })
        });
        if is_an_item {
            InputBorrow::Of(self.given_by(call, arguments))
        } else {
            InputBorrow::OfTheCall
        }
    }

    fn given_by(&self, call: PassedCall, arguments: Vec<BorrowingArgument>) -> HeldBorrows {
        if self.user_rust().implements(call.callee) {
            HeldBorrows::unknown()
        } else {
            HeldBorrows::of(arguments)
        }
    }

    fn user_rust(&self) -> UserRust<'p> {
        UserRust::of(self.program)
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
        Some(self.sharing_with(passed, |position| lifetimes.takes_shared_lifetime(position)))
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
        Some(self.sharing_with(passed, |position| {
            (function.params.get(position))
                .is_some_and(|parameter| sharing.contains(&parameter.binding))
        }))
    }

    fn sharing_with(
        &self,
        passed: CallbackInput,
        shares: impl Fn(usize) -> bool,
    ) -> Vec<BorrowingArgument> {
        if !shares(passed.callback) {
            return Vec::new();
        }
        (0..passed.call.arguments.len())
            .filter(|position| *position != passed.callback && shares(*position))
            .map(|position| self.shared(passed, position))
            .collect()
    }

    fn shared(&self, passed: CallbackInput, position: usize) -> BorrowingArgument {
        match self.declared_input(passed) {
            Some(signature) => {
                SignatureReach::new(signature, &passed.call.callee.ty, self.layers).lent(position)
            }
            None => BorrowingArgument {
                position,
                depth: 0,
                passage: Passage::Possible,
            },
        }
    }
}
