use std::cell::{OnceCell, RefCell};
use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use super::call_ties::CallTies;
use super::emitted_signatures::{EmittedTies, FunctionLocals, KeptPart};
use super::kept_by_result::KeptByResult;
use super::loan_slots::{
    CalleeSignatures, FlowSource, FunctionResult, PassedFunctions, SlotLinks, SlotMove,
    TemplateLinks,
};
use super::signature_ties::SignatureTies;
use crate::core::BindingId;
use crate::types::{
    LifetimeTies, ParameterRole, Parameterized, PassedCall, Pipelines, ProgramDefinitions, Regions,
    ResultRegions, TemplateTies, Type, TypedDefinition, TypedExpr, TypedExprKind, TypedLambda,
    TypedLeaf, TypedProgram,
};

pub struct ResultTies<'p> {
    program: &'p TypedProgram,
    callees: CalleeSignatures<'p>,
    pipelines: Pipelines<'p>,
    ties_by_function: RefCell<FxHashMap<BindingId, TemplateTies>>,
    links_by_parameter: RefCell<FxHashMap<(BindingId, usize), Rc<SlotLinks>>>,
    links_by_template: TemplateLinks,
    passed_functions: OnceCell<FxHashSet<BindingId>>,
    function_locals: OnceCell<FunctionLocals>,
}

impl CallTies for ResultTies<'_> {
    fn of(&self, call: PassedCall<'_>) -> Option<TemplateTies> {
        if let TypedExprKind::Leaf(TypedLeaf::Local(closure)) = call.callee.kind {
            return (self.closure_ties(closure))
                .or_else(|| self.passed_function_ties(closure, &call.callee.ty));
        }
        match self.callees.function(call.callee) {
            Some((definition, lambda)) => Some(self.remembered_ties(definition, lambda)),
            None => self
                .program
                .templates
                .borrows
                .read_template(call.callee, None, |_, ties| ties.cloned()),
        }
    }

    fn kept_until_the_call<'e>(
        &'e self,
        call: PassedCall<'e>,
        position: usize,
    ) -> Option<KeptPart<'e>> {
        let locals = (self.function_locals).get_or_init(|| FunctionLocals::of(self.program));
        let callee = locals.function(call.callee);
        match self.of(PassedCall { callee, ..call }) {
            Some(ties) if ties.tie_at(position).is_some() => Some(KeptPart::NamedBy(callee)),
            _ => {
                let emitted = EmittedTies::new(self.program, locals);
                match self.callees.definition(callee) {
                    Some(definition) => emitted.kept_by_a_name(definition, callee, position),
                    None => emitted.kept_by_a_value(callee, position),
                }
            }
        }
    }

    fn leave_out(&self, callee: &TypedExpr, position: usize) -> bool {
        self.callees.leave_out(callee, position)
    }

    fn references_declared(&self, callee: &TypedExpr, position: usize) -> usize {
        (self.callees.function(callee))
            .and_then(|(_, lambda)| lambda.params.get(position))
            .map_or(0, |parameter| parameter.ty.depth_of_references_and_muts())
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
            links_by_template: TemplateLinks::default(),
            passed_functions: OnceCell::new(),
            function_locals: OnceCell::new(),
        }
    }

    pub fn program(&self) -> &'p TypedProgram {
        self.program
    }

    pub fn signature(&self, callee: &TypedExpr) -> Option<(SignatureTies, &'p Type)> {
        let (definition, lambda) = self.callees.function(callee)?;
        let ties = SignatureTies::of(self.program, definition, lambda);
        Some((ties, &definition.value.ty))
    }

    pub fn links(&self, callee: &TypedExpr, position: usize) -> Rc<SlotLinks> {
        match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(function, _)) => {
                self.function_links((*function, position), callee)
            }
            TypedExprKind::Leaf(TypedLeaf::Rust(template)) if !template.has_written_type() => {
                let parameter = (Rc::clone(&template.template), position);
                let find = || self.callees.links(callee, position);
                (self.links_by_template).remembered(parameter, &callee.ty, find)
            }
            _ => Rc::new(self.callees.links(callee, position)),
        }
    }

    pub fn links_through(
        &self,
        callee: &TypedExpr,
        source: FlowSource,
        passed: &PassedFunctions,
    ) -> SlotLinks {
        self.callees.links_through(callee, source, passed)
    }

    pub fn links_to_a_part(&self, callee: &TypedExpr, position: usize) -> Rc<SlotLinks> {
        if self.callees.function_ties_only_part_of(callee, position) {
            self.links(callee, position)
        } else {
            Rc::new(SlotMove::STAY.into())
        }
    }

    fn function_links(&self, parameter: (BindingId, usize), callee: &TypedExpr) -> Rc<SlotLinks> {
        if let Some(known) = self.links_by_parameter.borrow().get(&parameter) {
            return Rc::clone(known);
        }
        let links = Rc::new(self.callees.links(callee, parameter.1));
        self.links_by_parameter
            .borrow_mut()
            .insert(parameter, Rc::clone(&links));
        links
    }

    fn closure_ties(&self, closure: BindingId) -> Option<TemplateTies> {
        let forms = self.regions().closure_forms();
        let lent = forms.lent_positions.get(&closure)?;
        Some(TemplateTies::new(lent, &[]))
    }

    fn passed_function_ties(&self, function: BindingId, ty: &Type) -> Option<TemplateTies> {
        let Type::Function(_, parameters, result) = ty else {
            return None;
        };
        let lent = LifetimeTies::lent_positions(parameters, result)?;
        (self.passed_functions())
            .contains(&function)
            .then(|| TemplateTies::new(&lent, &[]))
    }

    fn passed_functions(&self) -> &FxHashSet<BindingId> {
        self.passed_functions.get_or_init(|| {
            (ProgramDefinitions::new(self.program).judged_of_user())
                .filter_map(TypedDefinition::with_lambda)
                .flat_map(|(_, lambda)| lambda.parameter_bindings())
                .collect()
        })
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
        let ties = self.beneath_stored_lenders(definition, self.function_ties(definition, lambda));
        self.ties_by_function
            .borrow_mut()
            .insert(definition.binding, ties.clone());
        ties
    }

    fn function_ties(&self, definition: &TypedDefinition, lambda: &TypedLambda) -> TemplateTies {
        let function_result = FunctionResult::of(definition);
        let Some(result) = function_result.tying(lambda) else {
            return TemplateTies::default();
        };
        let mut lent = self.signature_lent(lambda, result);
        if function_result.written().is_none() {
            lent.extend(self.sharing_positions(lambda, result));
        }
        TemplateTies::new(&lent, &[])
    }

    fn beneath_stored_lenders(
        &self,
        definition: &TypedDefinition,
        ties: TemplateTies,
    ) -> TemplateTies {
        let Type::Function(_, parameters, _) = &definition.value.ty else {
            return ties;
        };
        let lenders = &self.program.ownership.lasting_lenders.parameters;
        let (stored, lent): (Vec<usize>, Vec<usize>) = (0..parameters.len())
            .filter(|position| ties.tie_at(*position).is_some())
            .partition(|position| lenders.include(definition.binding, *position));
        if stored.is_empty() {
            return ties;
        }
        TemplateTies::new(&lent, &[]) | TemplateTies::holding(parameters, stored)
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
            let untied = regions.untied_references();
            let mut sharing = regions.sharing();
            sharing.retain(|binding| !untied.contains_key(binding));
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
