use std::cell::RefCell;

use rustc_hash::{FxHashMap, FxHashSet};

mod emitted_parameters;
pub mod parameters_by_copy;

use self::emitted_parameters::EmittedParameters;
use self::parameters_by_copy::ParametersByCopy;
use super::call_ties::CallTies;
use super::closure_results::ClosureResults;
use super::kept_by_result::KeptByResult;
use super::signature_ties::SignatureTies;
use super::tied_parts::TiedParts;
use crate::core::BindingId;
use crate::types::{
    DefinitionTable, LifetimeTies, ParameterRole, PassedCall, Pipelines, Regions, ResultRegions,
    TemplateTies, Type, TypeLifetimes, TypedBinder, TypedDefinition, TypedExpr, TypedExprKind,
    TypedLambda, TypedLeaf, TypedProgram,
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

    fn kept_by_the_result_of(&self, callee: &TypedExpr) -> KeptByResult {
        self.opaque_result_captures(callee)
    }

    fn makes_an_opaque_closure(&self, callee: &TypedExpr) -> bool {
        (self.definitions.called_definition(callee)).is_some_and(|definition| {
            ClosureResults::new(self.program, &self.definitions)
                .are_held_in_the_result_of(definition)
        })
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

    fn opaque_result_captures(&self, callee: &TypedExpr) -> KeptByResult {
        let Some((definition, parameters)) = self.maker_of_an_opaque_result(callee) else {
            return KeptByResult::default();
        };
        let emitted = EmittedParameters::new(self.program).of(definition, parameters);
        let mut values = self.captured_values(&emitted);
        let borrows = self.lendable_borrows(definition, parameters);
        if self.pipelines.has_an_impl_parameter(&emitted) {
            values.extend(borrows);
            return KeptByResult::of_values(values);
        }
        KeptByResult::Arguments {
            values,
            borrows: self.lent_to_the_result(definition, borrows),
        }
    }

    fn maker_of_an_opaque_result(
        &self,
        callee: &TypedExpr,
    ) -> Option<(&'p TypedDefinition, &'p [Type])> {
        let definition = self.definitions.called_definition(callee)?;
        let Type::Function(_, parameters, result) = &definition.value.ty else {
            return None;
        };
        (self.pipelines.may_hold_a_closure(result)).then_some((definition, parameters.as_slice()))
    }

    fn captured_values(&self, parameters: &[Type]) -> Vec<usize> {
        parameters
            .iter()
            .enumerate()
            .filter(|(_, parameter)| {
                self.pipelines.may_hold_a_closure(parameter)
                    || matches!(parameter, Type::Generic(_))
            })
            .map(|(position, _)| position)
            .collect()
    }

    fn lendable_borrows(&self, definition: &TypedDefinition, parameters: &[Type]) -> Vec<usize> {
        let by_copy = ParametersByCopy::new(self.program);
        let binders = definition.value.lambda_value().map(|lambda| &lambda.params);
        (0..parameters.len())
            .filter(|position| {
                binders.is_none_or(|binders| {
                    let binder = &binders[*position];
                    !self.infers_a_change_of(binder) && !by_copy.include(binder)
                })
            })
            .collect()
    }

    fn infers_a_change_of(&self, parameter: &TypedBinder) -> bool {
        !parameter.annotated && self.changes(parameter)
    }

    fn changes(&self, parameter: &TypedBinder) -> bool {
        (self.program.ownership.parameter_modes).changes(parameter.binding)
    }

    fn lent_to_the_result(&self, definition: &TypedDefinition, borrows: Vec<usize>) -> Vec<usize> {
        let Some(lambda) = definition.value.lambda_value() else {
            return Vec::new();
        };
        let lending = ResultRegions::of(self.regions(), lambda).lending_positions();
        borrows
            .into_iter()
            .filter(|position| {
                lending.contains(position) && !self.changes(&lambda.params[*position])
            })
            .collect()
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
        Self::without_partial_ties(lambda, result, lent)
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

    fn without_partial_ties(
        lambda: &TypedLambda,
        result: &Type,
        mut lent: Vec<usize>,
    ) -> TemplateTies {
        let tied = TiedParts::of_result(result);
        lent.retain(|position| !tied.ties_only_part_of(&lambda.params[*position].ty));
        TemplateTies::new(&lent, &[])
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
