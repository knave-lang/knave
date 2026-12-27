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
            if changed.len() > self.functions.get(function).map_or(0, FxHashSet::len) {
                self.functions.insert(*function, changed);
                grew = true;
            }
        }
        grew
    }

    fn positions_changed_in(&self, lambda: &TypedLambda) -> FxHashSet<usize> {
        let mut roots = FxHashSet::default();
        for expr in lambda.body.expressions() {
            self.collect_changed_roots(expr, &mut roots);
        }
        if roots.is_empty() {
            return FxHashSet::default();
        }
        (lambda.params.iter().enumerate())
            .filter(|(_, parameter)| roots.contains(&parameter.binding))
            .map(|(position, _)| position)
            .collect()
    }

    fn collect_changed_roots(&self, expr: &TypedExpr, roots: &mut FxHashSet<BindingId>) {
        match &expr.kind {
            TypedExprKind::Leaf(_) => {}
            TypedExprKind::Borrow(ReferenceKind::Mutable, place) => {
                roots.extend(place.place_root());
                self.collect_changed_roots(place, roots);
            }
            _ => match PassedCall::of(expr) {
                Some(call) => self.collect_roots_changed_by(call, roots),
                None => (expr.children().into_iter())
                    .for_each(|child| self.collect_changed_roots(child, roots)),
            },
        }
    }

    fn collect_roots_changed_by(&self, call: PassedCall<'_>, roots: &mut FxHashSet<BindingId>) {
        let parameters = call.callee.ty.parameters().unwrap_or_default();
        let changed = self.positions_changed_by(call.callee);
        for (position, argument) in call.arguments.iter().enumerate() {
            let changes_as_written = matches!(parameters.get(position), Some(Type::Mut(..)));
            if changes_as_written || changed.is_some_and(|changed| changed.contains(&position)) {
                roots.extend(argument.value.place_root());
            }
            self.collect_changed_roots(&argument.value, roots);
        }
        if !matches!(call.callee.kind, TypedExprKind::Leaf(_)) {
            self.collect_changed_roots(call.callee, roots);
        }
    }

    fn positions_changed_by(&self, callee: &TypedExpr) -> Option<&FxHashSet<usize>> {
        match callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(function, _)) => self.functions.get(&function),
            _ => None,
        }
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
            let modules = self.program.modules.iter();
            let function = (modules.flat_map(|module| &module.definitions))
                .map(|definition| definition.binding)
                .find(|binding| self.program.bindings.get(*binding).name() == name)
                .expect("the function is defined");
            self.changes.include(function, position)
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
