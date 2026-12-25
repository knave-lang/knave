use std::borrow::Cow;
use std::cell::RefCell;

use rustc_hash::{FxHashMap, FxHashSet};

use super::compiler_signature::CompilerSignature;
use super::signature_ties::SignatureTies;
use super::tied_parts::TiedParts;
use crate::core::{BindingId, RustTemplate};
use crate::types::{
    DefinitionTable, LifetimeTies, ParameterRole, Pipelines, RecordedClosures, Regions,
    ResultRegions, SyntheticTemplate, TemplateTies, Type, TypeLifetimes, TypedDefinition,
    TypedExpr, TypedExprKind, TypedLambda, TypedLeaf, TypedProgram,
};

pub struct ResultTies<'p> {
    program: &'p TypedProgram,
    definitions: DefinitionTable<'p>,
    pipelines: Pipelines<'p>,
    ties_by_function: RefCell<FxHashMap<BindingId, TemplateTies>>,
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

    pub fn of(&self, callee: &TypedExpr) -> Option<TemplateTies> {
        match self.called_function(callee) {
            Some((definition, lambda)) => Some(self.remembered_ties(definition, lambda)),
            None => self
                .program
                .template_borrows
                .read_template(callee, None, |_, ties| ties.cloned()),
        }
    }

    pub fn signature(&self, callee: &TypedExpr) -> Option<(SignatureTies, &'p Type)> {
        let (definition, lambda) = self.called_function(callee)?;
        let ties = SignatureTies::of(self.program, definition, lambda);
        Some((ties, &definition.value.ty))
    }

    pub fn only_guesses_the_ties_of(&self, callee: &TypedExpr) -> bool {
        let Some((definition, lambda)) = self.called_function(callee) else {
            return false;
        };
        let result = lambda.body.tail().map(|tail| &tail.ty);
        Self::written_result(definition).is_none()
            && result.is_some_and(|result| {
                self.leaves_ties_to_the_record(lambda, result)
                    && self.sharing_positions(lambda, result).is_empty()
            })
    }

    pub fn opaque_result_captures(&self, callee: &TypedExpr) -> Vec<usize> {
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

    pub fn declared_type(&self, callee: &TypedExpr) -> Option<Cow<'p, Type>> {
        match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Rust(template)) => {
                match SyntheticTemplate::that_wrote(template) {
                    Some(written) => CompilerSignature::of(written, &callee.ty).map(Cow::Owned),
                    None => self.written_type(template).map(Cow::Borrowed),
                }
            }
            _ => {
                let definition = self.definitions.called_definition(callee)?;
                Some(Cow::Borrowed(&definition.value.ty))
            }
        }
    }

    fn written_type(&self, template: &RustTemplate) -> Option<&'p Type> {
        let templates = self.program.template_borrows.inline();
        let scheme = templates.tied_scheme(&template.template)?;
        Some(&scheme.body)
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
        let mut lent = self.sharing_positions(lambda, result);
        if lent.is_empty() || !self.leaves_ties_to_the_record(lambda, result) {
            lent.extend(self.signature_lent(lambda, result));
        }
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

    pub fn closure_parameters_reaching_the_result(
        &self,
        lambda: &TypedLambda,
        closure_type: &Type,
    ) -> impl Iterator<Item = BindingId> {
        RecordedClosures::new(self.program)
            .includes(closure_type)
            .then(|| self.regions().of(ParameterRole::FlowsToResult, lambda))
            .into_iter()
            .flatten()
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

    fn leaves_ties_to_the_record(&self, lambda: &TypedLambda, result: &Type) -> bool {
        !TypeLifetimes::of(result).names_written()
            && (self.lending_parameters(lambda).into_iter())
                .any(|(_, parameter)| self.hides_a_lifetime(parameter))
    }

    fn hides_a_lifetime(&self, ty: &Type) -> bool {
        match ty {
            Type::Named(named, _) if self.program.has_lifetime_parameter(*named) => true,
            _ => ty
                .parts()
                .into_iter()
                .any(|part| self.hides_a_lifetime(part)),
        }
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
