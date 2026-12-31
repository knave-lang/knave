use rustc_hash::FxHashSet;

use super::body_flows::BodyFlows;
use super::borrow_reach::BorrowReach;
use super::escaping_borrows::EscapingBorrows;
use super::kept_borrow_rules::KeptBorrowRules;
use super::known_functions::KnownFunctions;
use super::lending_closures::LendingClosures;
use super::lending_parameters::LendingParameters;
use super::region_rules::RegionRules;
use crate::core::BindingId;
use crate::ownership::aliases::LetAliases;
use crate::types::{
    DefinitionTable, GenericId, MentionedGenerics, OpaqueTypes, Type, TypeLifetimes, TypedBinder,
    TypedExpr, TypedLambda,
};

pub(super) struct ClosureTies<'a> {
    rules: &'a dyn RegionRules,
    aliases: &'a LetAliases<'a>,
    definitions: &'a DefinitionTable<'a>,
}

impl<'a> ClosureTies<'a> {
    pub(super) fn new(
        rules: &'a dyn RegionRules,
        aliases: &'a LetAliases<'a>,
        definitions: &'a DefinitionTable<'a>,
    ) -> Self {
        Self {
            rules,
            aliases,
            definitions,
        }
    }

    pub(super) fn of(
        &self,
        closure: &TypedLambda,
        ty: &Type,
        lending: &LendingClosures,
    ) -> FxHashSet<BindingId> {
        let Type::Function(_, parameters, result) = ty else {
            return FxHashSet::default();
        };
        if !self.can_write_signature(parameters, result) {
            return FxHashSet::default();
        }
        let rules = KeptBorrowRules::new(self.rules);
        let known = KnownFunctions::new(self.rules.program(), self.definitions, self.aliases);
        let captures = BorrowReach::of_captures(&rules, self.aliases, closure);
        if EscapingBorrows::new(&known, lending, &captures).may_leave(closure) {
            return FxHashSet::default();
        }
        if self.opaque_types().is_opaque(result) {
            self.of_opaque_result(closure, ty, &captures)
        } else {
            self.of_named_result(closure, &captures)
        }
    }

    fn can_write_signature(&self, parameters: &[Type], result: &Type) -> bool {
        let parts = || parameters.iter().chain(std::iter::once(result));
        !matches!(result, Type::Function(..))
            && !parts().any(Type::has_vars)
            && !parts().any(|part| TypeLifetimes::of(part).names_written())
            && !parameters
                .iter()
                .chain(self.named_parts(result))
                .any(|part| self.opaque_types().occur_in(part))
    }

    fn named_parts<'t>(&self, result: &'t Type) -> Vec<&'t Type> {
        if self.opaque_types().is_opaque(result) {
            result.parts().collect()
        } else {
            vec![result]
        }
    }

    fn of_named_result(
        &self,
        closure: &TypedLambda,
        captures: &BorrowReach,
    ) -> FxHashSet<BindingId> {
        if captures.result_may_borrow_the_source(closure) {
            return FxHashSet::default();
        }
        let flows = BodyFlows::of(self.rules, closure, None).flows;
        let cannot_name_a_result = (closure.params.iter())
            .filter(|param| flows.contains(&param.binding))
            .any(|param| self.is_function_of_a_borrow(&param.ty));
        if cannot_name_a_result {
            FxHashSet::default()
        } else {
            flows
        }
    }

    fn is_function_of_a_borrow(&self, ty: &Type) -> bool {
        matches!(ty, Type::Function(_, inputs, _)
            if inputs.iter().any(|input| self.rules.carries_borrow(input)))
    }

    fn of_opaque_result(
        &self,
        closure: &TypedLambda,
        ty: &Type,
        captures: &BorrowReach,
    ) -> FxHashSet<BindingId> {
        if captures.uses_the_source(closure) || !self.can_infer_generics(closure, ty) {
            return FxHashSet::default();
        }
        let reaching: Vec<&TypedBinder> = (closure.params.iter())
            .filter(|param| Self::is_function(param) || self.rules.carries_borrow(&param.ty))
            .filter(|param| {
                (captures.of_parameter(closure, param.binding))
                    .result_may_borrow_the_source(closure)
            })
            .collect();
        if reaching.iter().any(|param| Self::is_function(param)) {
            return FxHashSet::default();
        }
        let tied = reaching.iter().map(|param| param.binding).collect();
        if LendingParameters::new(captures.rules()).confirm(closure, &tied) {
            tied
        } else {
            FxHashSet::default()
        }
    }

    fn can_infer_generics(&self, closure: &TypedLambda, ty: &Type) -> bool {
        let inferred = MentionedGenerics::of(ty).into_ids();
        let is_inferred = |generic: &GenericId| {
            inferred.contains(generic) && self.rules.program().generics.contains_key(generic)
        };
        closure
            .body
            .expressions()
            .all(|expr| Self::mentions_only(expr, &is_inferred))
    }

    fn mentions_only(expr: &TypedExpr, is_inferred: &impl Fn(&GenericId) -> bool) -> bool {
        (MentionedGenerics::of(&expr.ty).into_ids().iter()).all(is_inferred)
            && expr
                .children()
                .into_iter()
                .all(|child| Self::mentions_only(child, is_inferred))
    }

    fn is_function(param: &TypedBinder) -> bool {
        matches!(param.ty, Type::Function(..))
    }

    fn opaque_types(&self) -> OpaqueTypes<'_> {
        OpaqueTypes::new(self.rules.program().declarations.types().rust_types())
    }
}
