use super::borrow_depth::BorrowDepth;
use super::borrow_layers::BorrowLayers;
use super::borrowing_argument::BorrowingArgument;
use super::callback_input::CallbackInput;
use super::input_borrow::InputBorrow;
use super::instantiated_reach::InstantiatedReach;
use super::kept_parts::KeptParts;
use super::lending_arguments::LendingArguments;
use super::passage::Passage;
use super::signature_lenders::SignatureLenders;
use super::signature_reach::SignatureReach;
use super::stored_argument::StoredArgument;
use crate::ownership::call_ties::CallTies;
use crate::ownership::regions::UserRust;
use crate::ownership::result_ties::ResultTies;
use crate::types::{
    DefinitionTable, ParameterRole, PassedCall, PositionTie, ResultRegions, Type, TypedDefinition,
    TypedExpr, TypedExprKind, TypedLambda, TypedLeaf, TypedProgram, TypedStructExpr,
};

pub(super) struct CallBorrows<'p> {
    program: &'p TypedProgram,
    definitions: &'p DefinitionTable<'p>,
    ties: ResultTies<'p>,
    lenders: SignatureLenders<'p>,
    layers: BorrowLayers<'p>,
}

impl<'p> CallBorrows<'p> {
    pub(super) fn new(program: &'p TypedProgram, definitions: &'p DefinitionTable<'p>) -> Self {
        Self {
            program,
            definitions,
            ties: ResultTies::new(program),
            lenders: SignatureLenders::new(program, definitions),
            layers: BorrowLayers::new(program),
        }
    }

    pub(super) fn held_by_result(&self, call: PassedCall, depth: BorrowDepth) -> LendingArguments {
        match self.signature_type(call.callee) {
            _ if self.user_rust().implements(call.callee) => LendingArguments::unknown(),
            Some(Type::Function(_, parameters, result)) => {
                self.held_by_declared_result(call, (parameters, result), depth)
            }
            _ => LendingArguments::of(self.held_by_undeclared_result(call, depth)),
        }
    }

    pub(super) fn held_by_input(&self, passed: CallbackInput, depth: BorrowDepth) -> InputBorrow {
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
            Some(arguments) => InputBorrow::Of(LendingArguments::of(arguments)),
            None => InputBorrow::OfTheCall,
        }
    }

    pub(super) fn passage_of_stored(&self, stored: StoredArgument) -> Passage {
        let callee = stored.callee();
        if self.user_rust().implements(callee) {
            return Passage::Possible;
        }
        let passage = match self.declared_type(callee).and_then(Type::parameters) {
            Some(parameters) => (stored.target_among(parameters)).map(|target| {
                SignatureReach::new((parameters, target), &callee.ty, self.layers)
                    .passage(stored.position(), BorrowDepth::OUTERMOST)
            }),
            None => self.undeclared_store(stored),
        };
        passage.unwrap_or(Passage::Possible)
    }

    fn undeclared_store(&self, stored: StoredArgument) -> Option<Passage> {
        let parameters = stored.callee().ty.parameters()?;
        let target = stored.target_among(parameters)?;
        let parameter = parameters.get(stored.position())?;
        Some(InstantiatedReach::new(stored.callee(), target, self.layers).whole(parameter))
    }

    fn held_by_declared_result(
        &self,
        call: PassedCall,
        (parameters, result): (&'p [Type], &'p Type),
        depth: BorrowDepth,
    ) -> LendingArguments {
        let reach = SignatureReach::new((parameters, result), &call.callee.ty, self.layers);
        let through_generics = LendingArguments::of(reach.through_generics(depth));
        if !self.layers.hold_a_borrow(result, depth) {
            return through_generics;
        }
        let lenders = self.lenders_of_result(call, (parameters, result));
        let lent = through_generics.and(lenders.iter().map(|position| reach.lent(*position)));
        if reach.has_an_untied_borrow(&lenders) {
            lent.and_maybe_a_long_one()
        } else {
            lent
        }
    }

    fn lenders_of_result(&self, call: PassedCall, signature: (&[Type], &Type)) -> Vec<usize> {
        match self.ties.of(call) {
            Some(ties) => (0..call.arguments.len())
                .filter(|position| ties.tie_at(*position) == Some(PositionTie::Lent))
                .collect(),
            None => self.lenders.of(call.callee, signature),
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

    fn signature_type(&self, callee: &TypedExpr) -> Option<&'p Type> {
        match &callee.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) => {
                let structs = self.program.declarations.types().structs();
                structs.behind(&owner.ty)?.definition.field(&label.name)
            }
            TypedExprKind::Call(maker, _) => match self.declared_type(maker)? {
                Type::Function(_, _, made) => Some(made),
                _ => None,
            },
            _ => self.declared_type(callee),
        }
    }

    fn definition(&self, callee: &TypedExpr) -> Option<&'p TypedDefinition> {
        self.definitions.called_definition(callee)
    }

    fn held_by_undeclared_result(
        &self,
        call: PassedCall,
        depth: BorrowDepth,
    ) -> Vec<BorrowingArgument> {
        let Type::Function(_, parameters, result) = &call.callee.ty else {
            return Vec::new();
        };
        let ties = self.ties.of(call);
        let reach = InstantiatedReach::new(call.callee, result, self.layers);
        (parameters.iter().enumerate())
            .filter_map(|(position, parameter)| {
                let tie = match &ties {
                    Some(ties) => ties.tie_at(position)?,
                    None => PositionTie::Held,
                };
                let layers = usize::from(tie == PositionTie::HeldBeneath);
                let depth = depth.beneath(layers);
                Some(BorrowingArgument {
                    position,
                    depth,
                    passage: reach.passage(parameter, depth),
                })
            })
            .collect()
    }

    fn held_by_undeclared_input(&self, passed: CallbackInput, depth: BorrowDepth) -> InputBorrow {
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

    fn given_by(&self, call: PassedCall, arguments: Vec<BorrowingArgument>) -> LendingArguments {
        if self.user_rust().implements(call.callee) {
            LendingArguments::unknown()
        } else {
            LendingArguments::of(arguments)
        }
    }

    fn user_rust(&self) -> UserRust<'p> {
        UserRust::of(self.program)
    }

    fn sharing_the_lifetime_of(&self, passed: CallbackInput) -> Option<Vec<BorrowingArgument>> {
        let callee = passed.call.callee;
        if let Some(lifetimes) = self.lenders.method_lifetimes(callee) {
            return (!lifetimes.elided().contains(&passed.callback)).then(|| {
                self.sharing_with(passed, |position| lifetimes.takes_shared_lifetime(position))
            });
        }
        match &self.definition(callee)?.value.kind {
            TypedExprKind::Fn(function) => self.sharing_in_function(function, passed),
            _ => None,
        }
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
                depth: BorrowDepth::OUTERMOST,
                passage: Passage::Possible,
            },
        }
    }
}
