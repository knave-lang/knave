use std::cell::RefCell;

use rustc_hash::{FxHashMap, FxHashSet};

use super::call_ties::{CallTies, CalledSignature};
use super::kept_by_result::KeptByResult;
use super::regions::{KeepingTypes, Store, StoredArguments};
use super::separate_borrows::SeparateBorrows;
use super::signature_ties::SignatureTies;
use super::tied_parts::TiedParts;
use crate::core::{BindingId, TemplatePlaceholders};
use crate::types::{
    DefinitionTable, GenericId, LifetimeTies, ParameterRole, PassedCall, Pipelines, Regions,
    ResultRegions, TemplateTies, Type, TypeLifetimes, TypedDefinition, TypedExpr, TypedLambda,
    TypedProgram,
};

pub struct ResultTies<'p> {
    program: &'p TypedProgram,
    definitions: DefinitionTable<'p>,
    pipelines: Pipelines<'p>,
    ties_by_function: RefCell<FxHashMap<BindingId, TemplateTies>>,
}

impl CallTies for ResultTies<'_> {
    fn of(&self, call: PassedCall<'_>) -> Option<TemplateTies> {
        match self.called_function(call.callee) {
            Some((definition, lambda)) => Some(self.remembered_ties(definition, lambda)),
            None => self
                .program
                .template_borrows
                .read_template(call.callee, None, |_, ties| ties.cloned()),
        }
    }

    fn kept_by_the_result_of(&self, callee: &TypedExpr) -> KeptByResult {
        KeptByResult::Arguments(self.opaque_result_captures(callee))
    }

    fn signature_of(&self, callee: &TypedExpr) -> Option<CalledSignature<'_>> {
        let value = &self.definitions.called_definition(callee)?.value;
        let instantiations = &self.program.ownership.single_instantiations;
        Some(if value.lambda_value().is_none() {
            CalledSignature::Template(&value.ty)
        } else if SeparateBorrows::new(instantiations).exist_in(&value.ty) {
            CalledSignature::Emitted(instantiations.settled(&value.ty))
        } else {
            CalledSignature::Joined
        })
    }

    fn stores(&self, callee: &TypedExpr) -> Vec<Store> {
        match self.called_function(callee) {
            Some((_, lambda)) => self.stores_of_function(lambda),
            None => StoredArguments::of(&callee.ty).stores_of_items(self),
        }
    }

    fn reborrows(&self, callee: &TypedExpr, position: usize) -> bool {
        let declared = (self.definitions.called_definition(callee))
            .and_then(|definition| definition.value.ty.parameters()?.get(position));
        declared.is_some_and(|parameter| self.is_emitted_as_a_reference(parameter))
            || self.program.template_borrows.receives(callee, position)
    }

    fn reads_a_field(&self, callee: &TypedExpr) -> bool {
        let templates = &self.program.template_borrows;
        templates.read_template(callee, false, |parsed, _| {
            TemplatePlaceholders::of(parsed).are_read_by_field()
        })
    }
}

impl KeepingTypes for ResultTies<'_> {
    fn keep_a_borrow(&self, ty: &Type) -> bool {
        self.program.type_holds_borrow(ty) || self.may_keep_a_closure(ty)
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

    pub fn may_keep_a_closure(&self, ty: &Type) -> bool {
        self.pipelines.may_hold_a_closure(ty)
    }

    pub fn signature(&self, callee: &TypedExpr) -> Option<(SignatureTies, &'p Type)> {
        let (definition, lambda) = self.called_function(callee)?;
        let ties = SignatureTies::of(self.program, definition, lambda);
        Some((ties, &definition.value.ty))
    }

    fn stores_of_function(&self, lambda: &TypedLambda) -> Vec<Store> {
        if !lambda
            .params
            .iter()
            .any(|parameter| matches!(parameter.ty, Type::Mut(..)))
        {
            return Vec::new();
        }
        let parameters: Vec<&Type> = lambda
            .params
            .iter()
            .map(|parameter| &parameter.ty)
            .collect();
        let mut stores = StoredArguments::sharing_a_type_variable(&parameters);
        stores.retain(|store| {
            matches!(parameters[store.value], Type::Generic(generic) if self.stays_generic(*generic))
        });
        stores.extend(Store::between(&self.regions().stored(lambda), lambda));
        stores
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

    fn called_function(
        &self,
        callee: &TypedExpr,
    ) -> Option<(&'p TypedDefinition, &'p TypedLambda)> {
        let definition = self.definitions.called_definition(callee)?;
        Some((definition, definition.value.lambda_value()?))
    }

    fn remembered_ties(&self, definition: &TypedDefinition, lambda: &TypedLambda) -> TemplateTies {
        if let Some(known) = self.ties_by_function.borrow().get(&definition.binding) {
            return known.clone();
        }
        let ties = self.function_ties(definition, lambda);
        self.ties_by_function
            .borrow_mut()
            .insert(definition.binding, ties.clone());
        ties
    }

    fn function_ties(&self, definition: &TypedDefinition, lambda: &TypedLambda) -> TemplateTies {
        if let Some(written) = Self::written_result(definition) {
            let lent = self.signature_lent(lambda, written);
            return self.without_partial_ties(lambda, written, lent);
        }
        let Some(result) = lambda.body.tail().map(|tail| &tail.ty) else {
            return TemplateTies::new(&[], &[]);
        };
        let mut lent = self.signature_lent(lambda, result);
        lent.extend(self.sharing_positions(lambda, result));
        self.without_partial_ties(lambda, result, lent)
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
        &self,
        lambda: &TypedLambda,
        result: &Type,
        mut lent: Vec<usize>,
    ) -> TemplateTies {
        let tied = TiedParts::of_result(result);
        lent.retain(|position| !tied.ties_only_part_of(&lambda.params[*position].ty));
        let sharing = self.positions_sharing_a_generic(lambda, &tied);
        let ties = TemplateTies::new(&lent, &[]);
        if sharing.is_empty() {
            return ties;
        }
        let parameters: Vec<Type> = (lambda.params.iter())
            .map(|parameter| parameter.ty.clone())
            .collect();
        ties | TemplateTies::holding(&parameters, sharing)
    }

    fn positions_sharing_a_generic(&self, lambda: &TypedLambda, tied: &TiedParts) -> Vec<usize> {
        (lambda.params.iter().enumerate())
            .filter(|(_, parameter)| {
                (tied.generics_shared_with(&parameter.ty).into_iter())
                    .any(|generic| self.stays_generic(generic))
            })
            .map(|(position, _)| position)
            .collect()
    }

    fn is_emitted_as_a_reference(&self, parameter: &Type) -> bool {
        let instantiations = &self.program.ownership.single_instantiations;
        match parameter {
            Type::Generic(generic) => {
                (instantiations.type_of(*generic)).is_some_and(|only| only.is_reference())
            }
            _ => parameter.is_reference(),
        }
    }

    fn stays_generic(&self, generic: GenericId) -> bool {
        let instantiations = &self.program.ownership.single_instantiations;
        instantiations.type_of(generic).is_none()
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
