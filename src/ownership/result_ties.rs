mod compiler_signature;

use std::borrow::Cow;
use std::cell::RefCell;

use rustc_hash::FxHashMap;

use super::signature_ties::SignatureTies;
use super::signatures::LentParameters;
use super::tied_parts::TiedParts;
use crate::core::{BindingId, RustTemplate};
use crate::types::{
    DefinitionTable, ParameterRole, Pipelines, RecordedClosures, Regions, SyntheticTemplate,
    TemplateTies, Type, TypeLifetimes, TypedDefinition, TypedExpr, TypedExprKind, TypedLambda,
    TypedLeaf, TypedProgram,
};
use compiler_signature::CompilerSignature;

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
        if let TypedExprKind::Leaf(TypedLeaf::Local(closure)) = callee.kind {
            return self.closure_ties(closure);
        }
        let called = self.definitions.called_definition(callee);
        match called.and_then(TypedDefinition::with_lambda) {
            Some((definition, lambda)) => Some(self.remembered_ties(definition, lambda)),
            None => self
                .program
                .template_borrows
                .read_template(callee, None, |_, ties| ties.cloned()),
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

    pub fn only_guesses_the_ties_of(&self, callee: &TypedExpr) -> bool {
        self.definitions
            .called_definition(callee)
            .and_then(TypedDefinition::with_lambda)
            .and_then(|(_, lambda)| self.lent_to_the_tail(lambda))
            .is_some_and(|lent| lent.are_guessed())
    }

    fn closure_ties(&self, closure: BindingId) -> Option<TemplateTies> {
        let forms = self.regions().closure_forms();
        let lent = forms.lent_positions.get(&closure)?;
        Some(TemplateTies::new(lent, &[]))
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
            let lent = self.lent_to(lambda, written).of_the_signature();
            return Self::without_partial_ties(lambda, written, lent);
        }
        match self.lent_to_the_tail(lambda) {
            Some(lent) => Self::without_partial_ties(lambda, lent.result, lent.positions()),
            None => TemplateTies::new(&[], &[]),
        }
    }

    fn lent_to_the_tail<'l>(&'l self, lambda: &'l TypedLambda) -> Option<LentParameters<'l>> {
        let tail = lambda.body.tail()?;
        Some(self.lent_to(lambda, &tail.ty))
    }

    fn lent_to<'l>(&'l self, lambda: &'l TypedLambda, result: &'l Type) -> LentParameters<'l> {
        LentParameters {
            program: self.program,
            lambda,
            result,
        }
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

    fn regions(&self) -> &'p Regions {
        &self.program.ownership.regions
    }
}
