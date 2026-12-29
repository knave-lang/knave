use std::cell::RefCell;
use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use super::body_flows::BodyFlows;
use super::callee_parameters::{CalleeParameters, OpenCallees};
use super::callee_visit::CalleeVisit;
use super::definition_stores::DefinitionStores;
use super::lambda_flows::{FunctionFlows, LambdaFlows};
use super::parameter_joins::ParameterJoins;
use super::region_rules::RegionRules;
use super::remembered_stores::RememberedStores;
use super::store_sites::StoreSites;
use super::value_parameters::ValueParameters;
use crate::core::BindingId;
use crate::types::{
    DefinitionTable, MentionedGenerics, StoredFlows, TailCalls, Type, TypedExprKind, TypedLambda,
    TypedProgram,
};

pub(super) struct ResultBorrows<'a> {
    program: &'a TypedProgram,
    definitions: &'a DefinitionTable<'a>,
    parameters_by_callee: RefCell<FxHashMap<BindingId, CalleeParameters>>,
    open_callees: RefCell<OpenCallees>,
    remembered_stores: RememberedStores,
    no_stores: Rc<DefinitionStores>,
    value_parameters: ValueParameters<'a>,
}

impl<'a> ResultBorrows<'a> {
    pub fn new(program: &'a TypedProgram, definitions: &'a DefinitionTable<'a>) -> Self {
        Self {
            program,
            definitions,
            parameters_by_callee: RefCell::new(FxHashMap::default()),
            open_callees: RefCell::new(OpenCallees::default()),
            remembered_stores: RememberedStores::default(),
            no_stores: Rc::default(),
            value_parameters: ValueParameters::new(program, definitions),
        }
    }

    pub fn analyse(&self, lambda: &TypedLambda) -> LambdaFlows {
        BodyFlows::of(self, lambda, None)
    }

    pub fn analyse_shared_arguments(&self, lambda: &TypedLambda) -> FxHashSet<BindingId> {
        BodyFlows::of_shared_arguments(self, lambda)
    }

    pub fn analyse_function(&self, function: BindingId, lambda: &TypedLambda) -> FunctionFlows {
        ParameterJoins::of_function(self, lambda, &TailCalls::of(Some(function), lambda))
    }

    fn definition_stores(&self, definition: BindingId) -> Rc<DefinitionStores> {
        if let Some(stores) = self.remembered_stores.of(definition) {
            return stores;
        }
        let stores = match self.callee_lambda(definition) {
            Some(lambda) if self.may_receive_store(lambda) => {
                self.remembered_stores.settle(definition, || {
                    DefinitionStores::new(self.stored_by(definition, lambda), lambda)
                })
            }
            _ => Rc::clone(&self.no_stores),
        };
        self.remembered_stores.remember(definition, &stores);
        stores
    }

    fn stored_by(&self, definition: BindingId, lambda: &TypedLambda) -> StoredFlows {
        let stored = self.stored_at_sites(lambda);
        if stored.looked_up_keys().is_empty() {
            return stored;
        }
        let function = self.analyse_function(definition, lambda);
        stored
            .tying_whole(&function.flows.flows)
            .tying_whole(&function.reassigned_parameters)
    }

    fn stored_at_sites(&self, lambda: &TypedLambda) -> StoredFlows {
        let sites = StoreSites::of(self, lambda);
        if sites.is_empty() {
            return StoredFlows::default();
        }
        ParameterJoins::of_stores(self, lambda, &sites)
    }

    fn may_receive_store(&self, lambda: &TypedLambda) -> bool {
        lambda
            .params
            .iter()
            .any(|param| self.referent_holds_borrow(&param.ty))
    }

    fn referent_holds_borrow(&self, ty: &Type) -> bool {
        match ty {
            Type::Ref(..) => false,
            Type::Mut(_, referent) => self.program.type_holds_borrow(referent),
            owned => self.program.type_holds_borrow(owned),
        }
    }

    fn visit(&self, callee: BindingId, lambda: &TypedLambda) -> CalleeVisit {
        let order = self.open_callees.borrow_mut().open(callee);
        let visit = self.proposed_visit(callee, lambda, order);
        if visit.earliest_reached == Some(order) {
            self.settle_group(order);
            return self.settled_visit(callee);
        }
        visit
    }

    fn proposed_visit(&self, callee: BindingId, lambda: &TypedLambda, order: usize) -> CalleeVisit {
        let analysed = BodyFlows::of(self, lambda, Some(order));
        let parameters = analysed.parameters(lambda);
        self.open_callees.borrow_mut().widen(callee, &parameters);
        CalleeVisit {
            parameters,
            earliest_reached: analysed.earliest_reached,
        }
    }

    fn settled_visit(&self, callee: BindingId) -> CalleeVisit {
        let parameters = self.parameters_by_callee.borrow().get(&callee).cloned();
        CalleeVisit::settled(parameters.unwrap_or_default())
    }

    fn settle_group(&self, order: usize) {
        let group = self.open_callees.borrow().group_from(order);
        if self.open_callees.borrow().any_assumed(&group) {
            self.reach_fixed_point(&group);
        }
        let settled = self.open_callees.borrow_mut().close(&group);
        self.parameters_by_callee.borrow_mut().extend(settled);
    }

    fn reach_fixed_point(&self, group: &[BindingId]) {
        while self.widen_group(group) {}
    }

    fn widen_group(&self, group: &[BindingId]) -> bool {
        let grown: Vec<bool> = group
            .iter()
            .map(|callee| self.widen_member(*callee))
            .collect();
        grown.contains(&true)
    }

    fn widen_member(&self, callee: BindingId) -> bool {
        let Some(lambda) = self.callee_lambda(callee) else {
            return false;
        };
        let analysed = BodyFlows::of(self, lambda, None);
        let parameters = analysed.parameters(lambda);
        self.open_callees.borrow_mut().widen(callee, &parameters)
    }

    fn holds_results_of(callee: &Type, position: usize) -> bool {
        let callback = (callee.parameters()).and_then(|parameters| parameters.get(position));
        let returned = callback.and_then(Type::function_result);
        let result = callee.function_result();
        returned.zip(result).is_some_and(|(returned, result)| {
            (MentionedGenerics::of(returned).ids().iter()).any(|generic| result.mentions(*generic))
        })
    }

    fn callee_lambda(&self, callee: BindingId) -> Option<&'a TypedLambda> {
        match &self.definitions.definition(callee)?.value.kind {
            TypedExprKind::Fn(lambda) => Some(lambda),
            _ => None,
        }
    }
}

impl RegionRules for ResultBorrows<'_> {
    fn program(&self) -> &TypedProgram {
        self.program
    }

    fn carries_borrow(&self, ty: &Type) -> bool {
        self.program.type_holds_borrow(ty) || ty.is_held_as_view()
    }

    fn callee_visit(&self, callee: BindingId) -> CalleeVisit {
        let settled = self.parameters_by_callee.borrow().get(&callee).cloned();
        if let Some(parameters) = settled {
            return CalleeVisit::settled(parameters);
        }
        let open = self.open_callees.borrow().order(callee);
        if let Some(order) = open {
            return CalleeVisit {
                parameters: self.open_callees.borrow_mut().assume(callee),
                earliest_reached: Some(order),
            };
        }
        match self.callee_lambda(callee) {
            Some(lambda) => self.visit(callee, lambda),
            None => CalleeVisit::default(),
        }
    }

    fn stores_of(&self, definition: BindingId) -> Rc<DefinitionStores> {
        self.definition_stores(definition)
    }

    fn result_may_hold_results_of(&self, callee: BindingId, position: usize) -> bool {
        self.definitions
            .definition(callee)
            .is_some_and(|definition| Self::holds_results_of(&definition.scheme.body, position))
    }

    fn is_parameter_of_a_value(&self, parameter: BindingId) -> bool {
        self.value_parameters.contain(parameter)
    }
}
