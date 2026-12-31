use super::viewed_temporaries::ViewedTemporaries;
use crate::ownership::loans::loan_place::LoanPlace;
use crate::ownership::loans::loan_rules::LoanRules;
use crate::ownership::loans::scopes::temporaries::lasting_temporary::{
    LastingTemporary, TemporaryStorage,
};
use crate::ownership::promoted_constants::PromotedConstants;
use crate::ownership::{CancelledNegation, MatchedOwners};
use crate::types::{
    ClauseChoice, PassedCall, TypedDefinition, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram,
    TypedStructExpr,
};

pub struct DroppedTemporaries<'b> {
    rules: &'b LoanRules<'b>,
    clauses: ClauseChoice<'b>,
    constants: PromotedConstants<'b>,
    computed: MatchedOwners<'b>,
    viewed: ViewedTemporaries<'b>,
}

impl<'b> DroppedTemporaries<'b> {
    pub fn new(
        program: &'b TypedProgram,
        rules: &'b LoanRules<'b>,
        definition: &'b TypedDefinition,
    ) -> Self {
        let definitions = rules.drops().calls().definitions();
        Self {
            rules,
            clauses: ClauseChoice::new(program),
            constants: PromotedConstants::new(program),
            computed: MatchedOwners::new(program, definitions),
            viewed: ViewedTemporaries::new(definitions, &definition.value),
        }
    }

    pub fn include(&self, temporary: LastingTemporary<'_>) -> bool {
        let LastingTemporary { value, storage } = temporary;
        !self.rules.drops().places().are_named_by(value)
            && (storage == TemporaryStorage::Owner || self.is_dropped_unnamed(value))
    }

    fn is_dropped_unnamed(&self, value: &TypedExpr) -> bool {
        let written = self.written(value);
        let is_read_through_a_borrow = written.ty.is_reference() && !value.ty.is_reference();
        !is_read_through_a_borrow
            && match &written.kind {
                TypedExprKind::Leaf(TypedLeaf::Local(_)) => false,
                TypedExprKind::Leaf(_) => !self.constants.is_promoted(written),
                _ => self.is_no_constant(written),
            }
    }

    fn written<'e>(&self, value: &'e TypedExpr) -> &'e TypedExpr {
        LoanPlace::owner_at_the_root(CancelledNegation::written_value(value, &self.clauses))
    }

    fn is_no_constant(&self, value: &TypedExpr) -> bool {
        !self.constants.is_promoted(value)
            && (self.computed.are_computed_for(value)
                || self.owns_what_it_makes(value)
                || self.has_a_part_that_is_no_constant(value)
                || self.has_rival_results(value))
    }

    fn owns_what_it_makes(&self, value: &TypedExpr) -> bool {
        let makes_a_value = PassedCall::of(value).is_some()
            || matches!(
                value.kind,
                TypedExprKind::Leaf(_) | TypedExprKind::Assoc(..) | TypedExprKind::Control(_)
            );
        makes_a_value
            && !value.ty.is_reference()
            && self.rules.owned_types().move_when_read(&value.ty)
            && !self.viewed.include(value)
    }

    fn has_a_part_that_is_no_constant(&self, value: &TypedExpr) -> bool {
        let is_made_of_parts = matches!(
            value.kind,
            TypedExprKind::Struct(TypedStructExpr::New(..)) | TypedExprKind::Variant(..)
        );
        is_made_of_parts && (value.children().into_iter()).any(|part| self.is_no_constant(part))
    }

    fn has_rival_results(&self, value: &TypedExpr) -> bool {
        let TypedExprKind::Control(control) = &value.kind else {
            return false;
        };
        let results = control.results();
        let given = results.iter().filter(|result| self.is_given(result));
        given.count() > 1 || results.iter().any(|result| self.has_rival_results(result))
    }

    fn is_given(&self, result: &TypedExpr) -> bool {
        matches!(result.kind, TypedExprKind::Leaf(_))
            || self.constants.is_promoted(result)
            || self.computed.are_computed_for(result)
    }
}
