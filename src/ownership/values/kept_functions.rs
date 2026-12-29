use rustc_hash::{FxHashMap, FxHashSet};

use super::function_parameter::FunctionParameter;
use super::function_receivers::{FunctionReceiver, FunctionReceivers};
use super::function_uses::FunctionUses;
use super::value_place::ValuePlace;
use super::value_site::ValueSite;
use crate::core::BindingId;
use crate::types::{
    PassedCall, TemplateBorrows, Type, TypedBinder, TypedBodyItem, TypedDefinition, TypedExpr,
    TypedExprKind, TypedLambda, TypedLeaf, TypedModule,
};

pub(super) struct KeptFunctions<'a> {
    receivers: FunctionReceivers<'a>,
    parameters: FxHashSet<FunctionParameter>,
    locals: FxHashSet<BindingId>,
}

impl<'a> KeptFunctions<'a> {
    pub(super) fn of(modules: &[TypedModule], templates: &'a TemplateBorrows) -> Self {
        let receivers = FunctionReceivers::new(modules, templates);
        let parameters = Self::keeping_parameters(modules, &receivers);
        Self {
            receivers,
            parameters,
            locals: FxHashSet::default(),
        }
    }

    fn keeping_parameters(
        modules: &[TypedModule],
        receivers: &FunctionReceivers,
    ) -> FxHashSet<FunctionParameter> {
        let mut uses: FxHashMap<FunctionParameter, FunctionUses> = (modules.iter())
            .flat_map(|module| &module.definitions)
            .filter_map(TypedDefinition::with_lambda)
            .flat_map(|(definition, lambda)| Self::uses_in(definition, lambda, receivers))
            .filter(|(_, uses)| !uses.is_stored())
            .collect();
        loop {
            let kept: FxHashSet<FunctionParameter> = uses.keys().copied().collect();
            uses.retain(|_, uses| uses.stays_in(&kept));
            if uses.len() == kept.len() {
                return kept;
            }
        }
    }

    fn uses_in<'p>(
        definition: &'p TypedDefinition,
        lambda: &'p TypedLambda,
        receivers: &'p FunctionReceivers<'p>,
    ) -> impl Iterator<Item = (FunctionParameter, FunctionUses<'p>)> {
        (lambda.params.iter().enumerate())
            .filter(|(_, param)| matches!(param.ty, Type::Function(..) | Type::Generic(_)))
            .map(move |(position, param)| {
                let parameter = FunctionParameter {
                    function: definition.binding,
                    position,
                };
                let uses = FunctionUses::of(param.binding, receivers, &lambda.body.items);
                (parameter, uses)
            })
    }

    pub(super) fn argument_places(&self, call: &TypedExpr) -> Vec<ValuePlace> {
        let Some(PassedCall { callee, arguments }) = PassedCall::of(call) else {
            return Vec::new();
        };
        if self.assigns_an_unkept_function(call) {
            return vec![ValuePlace::unsure(ValueSite::Argument); arguments.len()];
        }
        (0..arguments.len())
            .map(|position| self.argument_place(callee, position))
            .collect()
    }

    fn assigns_an_unkept_function(&self, call: &TypedExpr) -> bool {
        let TypedExprKind::Assign(assignment) = &call.kind else {
            return false;
        };
        let assigned = &assignment.place().value;
        matches!(assigned.ty.referent(), Type::Function(..))
            && matches!(assigned.kind, TypedExprKind::Leaf(TypedLeaf::Local(local)) if !self.locals.contains(&local))
    }

    fn argument_place(&self, callee: &TypedExpr, position: usize) -> ValuePlace {
        match self.receivers.of_argument(callee, position) {
            FunctionReceiver::Field(field) => ValuePlace::keeping(ValueSite::Field(field)),
            FunctionReceiver::Template => ValuePlace::keeping(ValueSite::Argument),
            FunctionReceiver::Parameter(parameter) if self.parameters.contains(&parameter) => {
                ValuePlace::keeping(ValueSite::Argument)
            }
            FunctionReceiver::Parameter(_) | FunctionReceiver::Unknown => {
                ValuePlace::unsure(ValueSite::Argument)
            }
        }
    }

    pub(super) fn let_place(&self, binder: &TypedBinder, after: &[TypedBodyItem]) -> ValuePlace {
        let site = ValueSite::Local(binder.binding);
        let uses = FunctionUses::of(binder.binding, &self.receivers, after);
        if uses.stays_in(&self.parameters) {
            ValuePlace::keeping(site)
        } else {
            ValuePlace::unsure(site)
        }
    }

    pub(super) fn keep_in(&mut self, local: BindingId) {
        self.locals.insert(local);
    }

    pub(super) fn are_called_by(&self, callee: &TypedExpr) -> bool {
        matches!(callee.kind, TypedExprKind::Leaf(TypedLeaf::Local(local)) if self.locals.contains(&local))
    }
}
