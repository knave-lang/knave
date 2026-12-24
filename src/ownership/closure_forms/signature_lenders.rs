use std::rc::Rc;

use rustc_hash::FxHashSet;

use super::signature_lifetimes::{SharingPositions, SignatureLifetimes};
use crate::core::BindingId;
use crate::ownership::call_ties::CallTies;
use crate::ownership::result_ties::ResultTies;
use crate::ownership::signature_ties::SignatureTies;
use crate::ownership::signatures::{MethodElisions, MethodLifetimes, TraitMethodElisions};
use crate::types::{
    DefinitionTable, Parameterized, PassedCall, PositionTie, ReceiverKind, ResultRegions, Type,
    TypedDefinition, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf, TypedProgram,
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

    pub(super) fn declare_a_function(&self, callee: &TypedExpr) -> bool {
        self.trait_method(callee).is_some() || !self.program.template_borrows.is_template(callee)
    }

    pub(super) fn method_lifetimes(&self, callee: &TypedExpr) -> Option<Rc<MethodLifetimes>> {
        self.trait_method(callee)
            .map(|method| self.methods().lifetimes(method))
    }

    fn sharing(&self, call: PassedCall, parameters: usize, ties: &ResultTies) -> SharingPositions {
        if let Some(method) = self.trait_method(call.callee) {
            return SharingPositions::whole(self.sharing_in_method(method, parameters));
        }
        if let Some((definition, lambda)) = self.called_function(call.callee) {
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
            return (0..parameters)
                .filter(|position| lifetimes.takes_shared_lifetime(*position))
                .collect();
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
                .leaving_the_outer_reference_of(self.store_only_targets(lambda)),
            SignatureTies::Elided => SharingPositions::whole((0..lambda.params.len()).collect()),
        }
    }

    fn store_only_targets(&self, lambda: &TypedLambda) -> FxHashSet<usize> {
        let regions = &self.program.ownership.regions;
        let targets = ResultRegions::of(regions, lambda).store_only_targets();
        (lambda.parameter_bindings().enumerate())
            .filter(|(_, parameter)| targets.contains(parameter))
            .map(|(position, _)| position)
            .collect()
    }

    fn called_function(
        &self,
        callee: &TypedExpr,
    ) -> Option<(&'p TypedDefinition, &'p TypedLambda)> {
        let definition = self.definitions.called_definition(callee)?;
        Some((definition, definition.value.lambda_value()?))
    }

    fn trait_method(&self, callee: &TypedExpr) -> Option<BindingId> {
        let TypedExprKind::Leaf(TypedLeaf::Global(name)) = callee.kind else {
            return None;
        };
        let methods = self.program.declarations.traits().methods();
        methods.trait_defining(name).map(|_| name)
    }

    fn methods(&self) -> MethodElisions<'_, 'p> {
        MethodElisions::new(self.program, self.definitions, &self.elisions)
    }
}
