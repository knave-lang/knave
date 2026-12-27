use std::cell::RefCell;

use rustc_hash::{FxHashMap, FxHashSet};

use super::call_ties::CallTies;
use super::kept_by_result::KeptByResult;
use super::signature_ties::SignatureTies;
use super::tied_parts::TiedParts;
use crate::core::BindingId;
use crate::types::{
    Borrow, DefinitionTable, Lifetime, LifetimeTies, ParameterRole, PassedCall, Pipelines,
    PositionTie, Regions, ResultRegions, TemplateTies, Type, TypeLifetimes, TypedArgument,
    TypedDefinition, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf, TypedProgram,
};

pub struct ResultTies<'p> {
    program: &'p TypedProgram,
    definitions: DefinitionTable<'p>,
    pipelines: Pipelines<'p>,
    ties_by_function: RefCell<FxHashMap<BindingId, TemplateTies>>,
}

impl CallTies for ResultTies<'_> {
    fn of(&self, call: PassedCall<'_>) -> Option<TemplateTies> {
        if let TypedExprKind::Leaf(TypedLeaf::Local(closure)) = call.callee.kind {
            return self.closure_ties(closure);
        }
        match self
            .definitions
            .called_definition(call.callee)
            .and_then(TypedDefinition::with_lambda)
        {
            Some((definition, lambda)) => Some(self.remembered_ties(definition, lambda)),
            None => self
                .program
                .template_borrows
                .read_template(call.callee, None, |_, ties| ties.cloned()),
        }
    }

    fn lent_with_their_content(&self, call: PassedCall<'_>) -> Vec<usize> {
        if (call.arguments.iter()).any(Self::may_lend_as_mutable) {
            self.sharing_one_lifetime(call)
        } else {
            Vec::new()
        }
    }

    fn kept_by_the_result_of(&self, callee: &TypedExpr) -> KeptByResult {
        KeptByResult::Arguments(self.opaque_result_captures(callee))
    }
}

impl<'p> ResultTies<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            definitions: DefinitionTable::of(program),
            pipelines: Pipelines::new(program.declarations.types().rust_types()),
            ties_by_function: RefCell::default(),
        }
    }

    pub fn signature(&self, callee: &TypedExpr) -> Option<(SignatureTies, &'p Type)> {
        let (definition, lambda) = self
            .definitions
            .called_definition(callee)
            .and_then(TypedDefinition::with_lambda)?;
        let ties = SignatureTies::of(self.program, definition, lambda);
        Some((ties, &definition.value.ty))
    }

    fn closure_ties(&self, closure: BindingId) -> Option<TemplateTies> {
        let forms = self.regions().closure_forms();
        let lent = forms.lent_positions.get(&closure)?;
        Some(TemplateTies::new(lent, &[]))
    }

    fn may_lend_as_mutable(argument: &TypedArgument) -> bool {
        matches!(
            argument.borrow,
            Borrow::Mutable | Borrow::Reborrow | Borrow::Passthrough
        )
    }

    fn sharing_one_lifetime(&self, call: PassedCall<'_>) -> Vec<usize> {
        let Some((definition, lambda)) = self
            .definitions
            .called_definition(call.callee)
            .and_then(TypedDefinition::with_lambda)
        else {
            return Vec::new();
        };
        (lambda.params.iter().enumerate())
            .filter(|(_, parameter)| self.shares_one_lifetime_with_its_content(&parameter.ty))
            .map(|(position, _)| position)
            .filter(|position| {
                self.remembered_ties(definition, lambda).tie_at(*position)
                    == Some(PositionTie::Lent)
            })
            .collect()
    }

    fn shares_one_lifetime_with_its_content(&self, parameter: &Type) -> bool {
        matches!(
            parameter,
            Type::Mut(Lifetime::Elided, content) if self.program.borrow_lifetimes(content) > 0
        )
    }

    fn opaque_result_captures(&self, callee: &TypedExpr) -> Vec<usize> {
        let Some(parameters) = self.parameters_beside_an_opaque_result(callee) else {
            return Vec::new();
        };
        let captures_every_lifetime = self.pipelines.has_an_impl_parameter(parameters);
        parameters
            .iter()
            .enumerate()
            .filter(|(_, parameter)| {
                self.pipelines.may_hold_a_closure(parameter)
                    || matches!(parameter, Type::Generic(_))
                    || (captures_every_lifetime && parameter.is_reference())
            })
            .map(|(position, _)| position)
            .collect()
    }

    fn parameters_beside_an_opaque_result(&self, callee: &TypedExpr) -> Option<&'p [Type]> {
        let definition = self.definitions.called_definition(callee)?;
        let Type::Function(_, parameters, result) = &definition.value.ty else {
            return None;
        };
        self.pipelines
            .may_hold_a_closure(result)
            .then_some(parameters.as_slice())
    }

    fn remembered_ties(&self, definition: &TypedDefinition, lambda: &TypedLambda) -> TemplateTies {
        if let Some(known) = self.ties_by_function.borrow().get(&definition.binding) {
            return known.clone();
        }
        let ties = self.beneath_stored_lenders(definition, self.function_ties(definition, lambda));
        self.ties_by_function
            .borrow_mut()
            .insert(definition.binding, ties.clone());
        ties
    }

    fn function_ties(&self, definition: &TypedDefinition, lambda: &TypedLambda) -> TemplateTies {
        if let Some(written) = Self::written_result(definition) {
            let lent = self.signature_lent(lambda, written);
            return Self::without_partial_ties(lambda, written, lent);
        }
        let Some(result) = lambda.body.tail().map(|tail| &tail.ty) else {
            return TemplateTies::new(&[], &[]);
        };
        let mut lent = self.signature_lent(lambda, result);
        lent.extend(self.sharing_positions(lambda, result));
        if lent.is_empty() {
            return TemplateTies::default();
        }
        let content_alone = ResultRegions::of(self.regions(), lambda).lending_content_alone();
        if content_alone.is_empty() {
            return Self::without_partial_ties(lambda, result, lent);
        }
        let (content, lent) = lent
            .into_iter()
            .partition(|position| content_alone.contains(&lambda.params[*position].binding));
        Self::without_partial_ties(lambda, result, lent)
            | Self::content_ties(lambda, result, content)
    }

    fn content_ties(lambda: &TypedLambda, result: &Type, content: Vec<usize>) -> TemplateTies {
        let parameters: Vec<Type> = (lambda.params.iter())
            .map(|parameter| parameter.ty.clone())
            .collect();
        TemplateTies::holding(&parameters, Self::fully_tied(lambda, result, content))
    }

    fn beneath_stored_lenders(
        &self,
        definition: &TypedDefinition,
        ties: TemplateTies,
    ) -> TemplateTies {
        let Type::Function(_, parameters, _) = &definition.value.ty else {
            return ties;
        };
        let lenders = &self.program.ownership.stored_lenders;
        let (stored, lent): (Vec<usize>, Vec<usize>) = (0..parameters.len())
            .filter(|position| ties.tie_at(*position).is_some())
            .partition(|position| lenders.include(definition.binding, *position));
        if stored.is_empty() {
            return ties;
        }
        TemplateTies::new(&lent, &[]) | TemplateTies::holding(parameters, stored)
    }

    fn written_result(definition: &TypedDefinition) -> Option<&Type> {
        let Type::Function(_, _, result) = &definition.value.ty else {
            return None;
        };
        TypeLifetimes::of(result)
            .names_written()
            .then_some(result.as_ref())
    }

    fn without_partial_ties(lambda: &TypedLambda, result: &Type, lent: Vec<usize>) -> TemplateTies {
        TemplateTies::new(&Self::fully_tied(lambda, result, lent), &[])
    }

    fn fully_tied(lambda: &TypedLambda, result: &Type, mut positions: Vec<usize>) -> Vec<usize> {
        let tied = TiedParts::of_result(result);
        positions.retain(|position| !tied.ties_only_part_of(&lambda.params[*position].ty));
        positions
    }

    fn sharing_positions(&self, lambda: &TypedLambda, result: &Type) -> Vec<usize> {
        let flows = self.regions().of(ParameterRole::FlowsToResult, lambda);
        let sharing = self.sharing_while_borrowing(lambda, result);
        lambda
            .params
            .iter()
            .enumerate()
            .filter(|(_, parameter)| {
                flows.contains(&parameter.binding)
                    || (sharing.contains(&parameter.binding)
                        && self.program.type_holds_borrow(&parameter.ty))
            })
            .map(|(position, _)| position)
            .collect()
    }

    fn sharing_while_borrowing(&self, lambda: &TypedLambda, result: &Type) -> FxHashSet<BindingId> {
        if self.program.type_holds_borrow(result) {
            let regions = ResultRegions::of(self.regions(), lambda);
            let store_only = regions.store_only_targets();
            let mut sharing = regions.sharing();
            sharing.retain(|binding| !store_only.contains(binding));
            sharing
        } else {
            FxHashSet::default()
        }
    }

    fn signature_lent(&self, lambda: &TypedLambda, result: &Type) -> Vec<usize> {
        let lending = self.lending_parameters(lambda);
        let types: Vec<&Type> = lending.iter().map(|(_, ty)| *ty).collect();
        LifetimeTies::lent_positions(&types, result)
            .unwrap_or_default()
            .into_iter()
            .map(|index| lending[index].0)
            .collect()
    }

    fn lending_parameters<'l>(&self, lambda: &'l TypedLambda) -> Vec<(usize, &'l Type)> {
        ResultRegions::of(self.regions(), lambda)
            .lending_positions()
            .into_iter()
            .map(|position| (position, &lambda.params[position].ty))
            .collect()
    }

    fn regions(&self) -> &'p Regions {
        &self.program.ownership.regions
    }
}
