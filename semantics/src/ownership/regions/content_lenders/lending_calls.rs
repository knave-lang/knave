use super::place_parts::PlaceParts;
use super::result_sources::ResultSources;
use crate::core::BindingId;
use crate::ownership::regions::region_rules::RegionRules;
use crate::types::{
    Borrow, DefinitionTable, PassedCall, PositionTie, Type, TypedArgument, TypedDefinition,
    TypedExpr, TypedExprKind, TypedLambda, TypedLeaf,
};

pub(super) struct LendingCalls<'a> {
    rules: &'a dyn RegionRules,
    definitions: &'a DefinitionTable<'a>,
}

pub(super) enum PlaceLoan {
    Lasting,
    PassedOn(BindingId, usize),
}

impl<'a> LendingCalls<'a> {
    pub(super) fn new(rules: &'a dyn RegionRules, definitions: &'a DefinitionTable<'a>) -> Self {
        Self { rules, definitions }
    }

    pub(super) fn function(&self, function: BindingId) -> Option<&'a TypedLambda> {
        let definition = self.definitions.definition(function)?;
        definition.with_lambda().map(|(_, lambda)| lambda)
    }

    pub(super) fn loans_in(&self, lambda: &TypedLambda, place: &PlaceParts) -> Vec<PlaceLoan> {
        let calls = ResultSources::of(self.rules, lambda).calls();
        (calls.into_iter())
            .flat_map(|call| self.loans_of(call, place))
            .collect()
    }

    fn loans_of(&self, call: PassedCall<'_>, place: &PlaceParts) -> Vec<PlaceLoan> {
        (call.arguments.iter().enumerate())
            .filter(|(position, argument)| {
                (self.lent_type(call, *position, argument)).is_some_and(|lent| place.include(lent))
            })
            .filter_map(|(position, _)| self.loan(call.callee, position))
            .collect()
    }

    fn lent_type<'t>(
        &self,
        call: PassedCall<'t>,
        position: usize,
        argument: &'t TypedArgument,
    ) -> Option<&'t Type>
    where
        'a: 't,
    {
        let declared = (self.called(call.callee))
            .and_then(|(_, lambda)| lambda.params.get(position))
            .map(|parameter| &parameter.ty)
            .or_else(|| call.parameter(position))?;
        if !declared.is_reference() {
            return None;
        }
        if declared.is_concrete() {
            return Some(declared.referent());
        }
        Some(Self::place_passed_by(argument))
    }

    fn place_passed_by(argument: &TypedArgument) -> &Type {
        if matches!(argument.borrow, Borrow::Shared | Borrow::Mutable) {
            &argument.value.ty
        } else {
            argument.value.ty.referent()
        }
    }

    fn called(&self, callee: &TypedExpr) -> Option<(&'a TypedDefinition, &'a TypedLambda)> {
        self.definitions.called_definition(callee)?.with_lambda()
    }

    fn loan(&self, callee: &TypedExpr, position: usize) -> Option<PlaceLoan> {
        let Some((definition, lambda)) = self.called(callee) else {
            return self
                .may_be_lent_to_unknown(callee, position)
                .then_some(PlaceLoan::Lasting);
        };
        let parameter = lambda.params.get(position)?;
        if matches!(parameter.ty, Type::Mut(..)) {
            return Some(PlaceLoan::PassedOn(definition.binding, position));
        }
        let parameters = self.rules.callee_visit(definition.binding).parameters;
        (parameters.sharing(lambda).contains(&parameter.binding)).then_some(PlaceLoan::Lasting)
    }

    fn may_be_lent_to_unknown(&self, callee: &TypedExpr, position: usize) -> bool {
        if matches!(callee.kind, TypedExprKind::Leaf(TypedLeaf::Local(_))) {
            return true;
        }
        let templates = &self.rules.program().templates.borrows;
        templates.read_template(callee, true, |_, ties| {
            ties.is_none_or(|ties| {
                matches!(
                    ties.tie_at(position),
                    Some(PositionTie::Lent | PositionTie::LentOutermost)
                )
            })
        })
    }
}
