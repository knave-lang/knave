use std::cell::RefCell;
use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use super::call_ties::CallTies;
use super::callee_signatures::CalleeSignatures;
use super::kept_by_result::KeptByResult;
use super::loan_slots::SlotLinks;
use super::signature_ties::SignatureTies;
use crate::core::BindingId;
use crate::types::{
    LifetimeTies, ParameterRole, PassedCall, Pipelines, Regions, ResultRegions, TemplateTies, Type,
    TypedDefinition, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf, TypedProgram,
};

pub struct ResultTies<'p> {
    program: &'p TypedProgram,
    callees: CalleeSignatures<'p>,
    pipelines: Pipelines<'p>,
    ties_by_function: RefCell<FxHashMap<BindingId, TemplateTies>>,
    links_by_parameter: RefCell<FxHashMap<(BindingId, usize), Rc<SlotLinks>>>,
}

impl CallTies for ResultTies<'_> {
    fn of(&self, call: PassedCall<'_>) -> Option<TemplateTies> {
        match self.callees.function(call.callee) {
            Some((definition, lambda)) => Some(self.remembered_ties(definition, lambda)),
            None => self
                .program
                .template_borrows
                .read_template(call.callee, None, |_, ties| ties.cloned()),
        }
    }

    fn links(&self, callee: &TypedExpr, position: usize) -> Rc<SlotLinks> {
        let TypedExprKind::Leaf(TypedLeaf::Global(function)) = callee.kind else {
            return Rc::new(self.callees.links(callee, position));
        };
        let parameter = (function, position);
        if let Some(known) = self.links_by_parameter.borrow().get(&parameter) {
            return Rc::clone(known);
        }
        let links = Rc::new(self.callees.links(callee, position));
        self.links_by_parameter
            .borrow_mut()
            .insert(parameter, Rc::clone(&links));
        links
    }

    fn kept_by_the_result_of(&self, callee: &TypedExpr) -> KeptByResult {
        KeptByResult::Arguments(self.opaque_result_captures(callee))
    }
}

impl<'p> ResultTies<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            callees: CalleeSignatures::new(program),
            pipelines: Pipelines::new(program.declarations.types().rust_types()),
            ties_by_function: RefCell::default(),
            links_by_parameter: RefCell::default(),
        }
    }

    pub fn signature(&self, callee: &TypedExpr) -> Option<(SignatureTies, &'p Type)> {
        let (definition, lambda) = self.callees.function(callee)?;
        let ties = SignatureTies::of(self.program, definition, lambda);
        Some((ties, &definition.value.ty))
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
        let definition = self.callees.definition(callee)?;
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
        let ties = self.function_ties(definition, lambda);
        self.ties_by_function
            .borrow_mut()
            .insert(definition.binding, ties.clone());
        ties
    }

    fn function_ties(&self, definition: &TypedDefinition, lambda: &TypedLambda) -> TemplateTies {
        let Some(result) = CalleeSignatures::tying_result(definition, lambda) else {
            return TemplateTies::default();
        };
        let mut lent = self.signature_lent(lambda, result);
        if CalleeSignatures::written_result(definition).is_none() {
            lent.extend(self.sharing_positions(lambda, result));
        }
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
