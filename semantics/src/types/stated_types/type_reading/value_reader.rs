use rustc_hash::FxHashMap;

use crate::core::{BindingId, FieldLabel};
use crate::types::stated_types::constructed_types::ConstructedTypes;
use crate::types::stated_types::holes::OpenTypes;
use crate::types::stated_types::pattern_names::PatternNames;
use crate::types::stated_types::stating_rules::StatingRules;
use crate::types::ty::Type;
use crate::types::typed::{TypedExpr, TypedPattern};

pub(super) struct ReadingState<'r, R> {
    pub(super) rules: &'r R,
    pub(super) constructed: ConstructedTypes<'r>,
    pub(super) open: OpenTypes<'r>,
    pub(super) locals: FxHashMap<BindingId, Type>,
    pub(super) rounds: Vec<Vec<Type>>,
}

pub(super) trait ValueReader<'r> {
    type Rules: StatingRules + 'r;

    fn read(&mut self, expr: &TypedExpr) -> Type;

    fn state(&mut self) -> &mut ReadingState<'r, Self::Rules>;

    fn meet(&mut self, left: &Type, right: &Type) {
        self.state().open.holes.meet(left, right);
    }

    fn name_parts(&mut self, pattern: &TypedPattern, matched: &Type) {
        let state = self.state();
        let mut names = PatternNames::new(&state.constructed, &mut state.open.holes);
        let names = names.of(pattern, matched);
        state.locals.extend(names);
    }

    fn owner(&mut self, structure: BindingId) -> Type {
        let state = self.state();
        state.constructed.owner(structure, &mut state.open.holes)
    }

    fn variant(&mut self, variant: BindingId) -> (Type, Vec<Type>) {
        let state = self.state();
        state.constructed.variant(variant, &mut state.open.holes)
    }

    fn field(&mut self, owner: &Type, label: &FieldLabel) -> Option<Type> {
        let state = self.state();
        state.constructed.field(owner, label, &state.open.holes)
    }
}
