use rustc_hash::{FxHashMap, FxHashSet};

use super::PassedCall;
use crate::core::{BindingId, ReferenceKind};
use crate::types::ty::Type;
use crate::types::typed::{TypedDefinition, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf};

#[derive(Default)]
pub(in crate::types) struct ChangedParameters {
    functions: FxHashMap<BindingId, FxHashSet<usize>>,
}

impl ChangedParameters {
    pub(in crate::types) fn record_group<'d>(
        &mut self,
        group: impl Iterator<Item = &'d TypedDefinition>,
    ) {
        let functions: Vec<_> = group
            .filter_map(|definition| Some((definition.binding, definition.value.lambda_value()?)))
            .filter(|(_, lambda)| Self::infers_a_parameter(lambda))
            .collect();
        while self.extend(&functions) {}
    }

    pub(in crate::types) fn include(&self, function: BindingId, position: usize) -> bool {
        (self.functions.get(&function)).is_some_and(|changed| changed.contains(&position))
    }

    fn infers_a_parameter(lambda: &TypedLambda) -> bool {
        lambda.params.iter().any(|parameter| !parameter.annotated)
    }

    fn extend(&mut self, functions: &[(BindingId, &TypedLambda)]) -> bool {
        let mut grew = false;
        for (function, lambda) in functions {
            let changed = self.positions_changed_in(lambda);
            let known = self.functions.entry(*function).or_default();
            grew |= changed.len() > known.len();
            *known = changed;
        }
        grew
    }

    fn positions_changed_in(&self, lambda: &TypedLambda) -> FxHashSet<usize> {
        let mut roots = FxHashSet::default();
        for expr in lambda.body.expressions() {
            self.collect_changed_roots(expr, &mut roots);
        }
        (lambda.params.iter().enumerate())
            .filter(|(_, parameter)| roots.contains(&parameter.binding))
            .map(|(position, _)| position)
            .collect()
    }

    fn collect_changed_roots(&self, expr: &TypedExpr, roots: &mut FxHashSet<BindingId>) {
        if let TypedExprKind::Borrow(ReferenceKind::Mutable, place) = &expr.kind {
            roots.extend(place.place_root());
        }
        if let Some(call) = PassedCall::of(expr) {
            roots.extend(self.roots_changed_by(call));
        }
        for child in expr.children() {
            self.collect_changed_roots(child, roots);
        }
    }

    fn roots_changed_by<'e>(&self, call: PassedCall<'e>) -> impl Iterator<Item = BindingId> {
        (call.arguments.iter().enumerate())
            .filter(move |(position, _)| self.are_changed_by(call.callee, *position))
            .filter_map(|(_, argument)| argument.value.place_root())
    }

    fn are_changed_by(&self, callee: &TypedExpr, position: usize) -> bool {
        let parameters = callee.ty.parameters().unwrap_or_default();
        let changes_as_written = matches!(parameters.get(position), Some(Type::Mut(..)));
        changes_as_written
            || matches!(
                callee.kind,
                TypedExprKind::Leaf(TypedLeaf::Global(function)) if self.include(function, position)
            )
    }
}

#[cfg(test)]
mod tests {
    use super::ChangedParameters;
    use crate::types::{TypedProgram, TypedSource};

    struct ChangesFixture {
        program: TypedProgram,
        changes: ChangedParameters,
    }

    impl ChangesFixture {
        fn record(text: &str) -> Self {
            let program = TypedSource::expand(text).typed();
            let mut changes = ChangedParameters::default();
            let modules = program.modules.iter();
            changes.record_group(modules.flat_map(|module| &module.definitions));
            Self { program, changes }
        }

        fn changes_at(&self, name: &str, position: usize) -> bool {
            let mut functions = self.changes.functions.keys();
            let function = functions
                .find(|binding| self.program.bindings.get(**binding).name() == name)
                .expect("the function infers a parameter");
            self.changes.include(*function, position)
        }
    }

    #[test]
    fn only_the_parameter_that_a_set_changes_is_recorded() {
        let changes = ChangesFixture::record("(defn probe! (place value) (set! place value))");
        assert!(changes.changes_at("probe!", 0));
        assert!(!changes.changes_at("probe!", 1));
    }

    #[test]
    fn a_change_reaches_each_function_of_a_recursive_group() {
        let changes = ChangesFixture::record(
            "(defn probe! (place value rounds)
               (if (> rounds 0) (put! place value (- rounds 1)) (println rounds)))
             (defn put! (place value rounds)
               (set! place value)
               (probe! place value rounds))",
        );
        assert!(changes.changes_at("probe!", 0));
        assert!(!changes.changes_at("probe!", 1));
    }

    #[test]
    fn a_parameter_lent_with_mut_is_changed() {
        let changes = ChangesFixture::record(
            "(defn put! (place value) (set! place value))
             (defn probe! (place value) (put! (mut place) value))",
        );
        assert!(changes.changes_at("probe!", 0));
    }
}
