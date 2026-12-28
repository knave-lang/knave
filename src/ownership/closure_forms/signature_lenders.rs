use rustc_hash::FxHashSet;

use super::callback_input::CallbackInput;
use super::sharing_positions::SharingPositions;
use super::signature_lifetimes::SignatureLifetimes;
use crate::core::BindingId;
use crate::ownership::call_ties::CallTies;
use crate::ownership::result_ties::ResultTies;
use crate::ownership::signature_ties::SignatureTies;
use crate::ownership::signatures::{MethodElisions, TraitMethodElisions};
use crate::types::{
    DefinitionTable, ParameterRole, Parameterized, PassedCall, PositionTie, ReceiverKind,
    ResultRegions, Type, TypedDefinition, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf,
    TypedProgram,
};

const RECEIVER: usize = 0;

pub(super) struct SignatureLenders<'p> {
    program: &'p TypedProgram,
    definitions: &'p DefinitionTable<'p>,
    elisions: TraitMethodElisions,
}

impl<'p> SignatureLenders<'p> {
    pub(super) fn new(program: &'p TypedProgram, definitions: &'p DefinitionTable<'p>) -> Self {
        Self {
            program,
            definitions,
            elisions: TraitMethodElisions::new(program),
        }
    }

    pub(super) fn lifetimes(
        &self,
        call: PassedCall,
        signature: (&'p [Type], &'p Type),
        ties: &ResultTies,
    ) -> SignatureLifetimes<'p> {
        let sharing = self.sharing(call, signature.0.len(), ties);
        SignatureLifetimes::new(self.program, signature, sharing)
    }

    pub(super) fn sharing_with_callback(&self, passed: CallbackInput) -> Option<SharingPositions> {
        let callee = passed.call.callee;
        let sharing = match self.trait_method(callee) {
            Some(method) => self.sharing_with_method_callback(method, passed.callback),
            None => self.sharing_with_function_callback(callee, passed.callback),
        };
        sharing.map(SharingPositions::whole)
    }

    fn sharing(&self, call: PassedCall, parameters: usize, ties: &ResultTies) -> SharingPositions {
        if let Some(method) = self.trait_method(call.callee) {
            return SharingPositions::whole(self.sharing_in_method(method, parameters));
        }
        if let Some((definition, lambda)) = self
            .definitions
            .called_definition(call.callee)
            .and_then(TypedDefinition::with_lambda)
        {
            return self.sharing_in_function(definition, lambda);
        }
        SharingPositions::whole(match ties.of(call) {
            Some(ties) => (0..parameters)
                .filter(|position| ties.tie_at(*position) == Some(PositionTie::Lent))
                .collect(),
            None => (0..parameters).collect(),
        })
    }

    fn sharing_in_method(&self, method: BindingId, parameters: usize) -> FxHashSet<usize> {
        let lifetimes = self.methods().lifetimes(method);
        if lifetimes.shares_lifetime() {
            return lifetimes.sharing_positions().clone();
        }
        match self.methods().receiver(method) {
            Some(ReceiverKind::Shared | ReceiverKind::Mutable) => FxHashSet::from_iter([RECEIVER]),
            _ => (0..parameters).collect(),
        }
    }

    fn sharing_in_function(
        &self,
        definition: &TypedDefinition,
        lambda: &TypedLambda,
    ) -> SharingPositions {
        match SignatureTies::of(self.program, definition, lambda) {
            SignatureTies::Named(sharing) => SharingPositions::whole(sharing)
                .leaving_the_outer_reference_of(lambda.positions_of(&self.untied_in(lambda))),
            SignatureTies::Elided => SharingPositions::whole((0..lambda.params.len()).collect()),
        }
    }

    fn untied_in(&self, lambda: &TypedLambda) -> FxHashSet<BindingId> {
        let untied = self.regions_of(lambda).untied_references();
        untied.into_keys().collect()
    }

    fn sharing_with_method_callback(
        &self,
        method: BindingId,
        callback: usize,
    ) -> Option<FxHashSet<usize>> {
        let lifetimes = self.methods().lifetimes(method);
        let is_elided = lifetimes.elided().contains(&callback);
        (!is_elided).then(|| lifetimes.sharing_positions().clone())
    }

    fn sharing_with_function_callback(
        &self,
        callee: &TypedExpr,
        callback: usize,
    ) -> Option<FxHashSet<usize>> {
        let definition = self.definitions.called_definition(callee)?;
        let TypedExprKind::Fn(lambda) = &definition.value.kind else {
            return None;
        };
        let callback = lambda.params.get(callback)?.binding;
        let ownership = &self.program.ownership;
        let higher_ranked = ownership
            .regions
            .of(ParameterRole::HigherRanked, lambda.as_ref());
        let has_its_own_lifetime = higher_ranked.contains(&callback)
            || ownership.stored_function_parameters.contains(&callback);
        (!has_its_own_lifetime).then(|| lambda.positions_of(&self.regions_of(lambda).sharing()))
    }

    fn regions_of<'l>(&'l self, lambda: &'l TypedLambda) -> ResultRegions<'l, TypedLambda> {
        ResultRegions::of(&self.program.ownership.regions, lambda)
    }

    fn trait_method(&self, callee: &TypedExpr) -> Option<BindingId> {
        let TypedExprKind::Leaf(TypedLeaf::Global(name, _)) = callee.kind else {
            return None;
        };
        let methods = self.program.declarations.traits().methods();
        methods.trait_defining(name).map(|_| name)
    }

    fn methods(&self) -> MethodElisions<'_, 'p> {
        MethodElisions::new(self.program, self.definitions, &self.elisions)
    }
}
