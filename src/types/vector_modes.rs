use rustc_hash::FxHashMap;

use super::argument_context::ArgumentContext;
use super::passing::{ParamMode, PassedCall};
use super::rust_types::RustTypeTable;
use super::tail_calls::TailCalls;
use super::ty::Type;
use super::typed::{
    TypedArgument, TypedBinder, TypedControl, TypedDefinition, TypedExpr, TypedExprKind,
    TypedLambda, TypedLeaf,
};
use super::unifier::Unifier;
use crate::core::{BindingId, ReferenceKind};

#[derive(Default)]
pub(super) struct VectorModes {
    functions: FxHashMap<BindingId, Vec<ParamMode>>,
}

struct ParameterModeWalk<'a> {
    functions: &'a VectorModes,
    modes: FxHashMap<BindingId, ParamMode>,
}

pub(super) struct VectorParameters<'a> {
    rust_types: &'a RustTypeTable,
    unifier: &'a Unifier,
}

impl<'a> VectorParameters<'a> {
    pub(super) fn new(rust_types: &'a RustTypeTable, unifier: &'a Unifier) -> Self {
        Self {
            rust_types,
            unifier,
        }
    }

    fn has_inferred_mode(&self, parameter: &TypedBinder) -> bool {
        let ty = self.unifier.resolve(&parameter.ty);
        !parameter.annotated
            && matches!(ty, Type::Named(binding, _) if self.rust_types.is_vector(binding))
    }

    fn function_inferring_a_mode<'d>(
        &self,
        definition: &'d TypedDefinition,
    ) -> Option<(BindingId, &'d TypedLambda)> {
        let lambda = definition.value.lambda_value()?;
        let mut parameters = lambda.params.iter();
        parameters
            .any(|parameter| self.has_inferred_mode(parameter))
            .then_some((definition.binding, lambda))
    }
}

impl VectorModes {
    pub(super) fn record_group<'d>(
        &mut self,
        group: impl Iterator<Item = &'d TypedDefinition>,
        vectors: &VectorParameters<'_>,
    ) {
        let functions: Vec<_> = group
            .filter_map(|definition| vectors.function_inferring_a_mode(definition))
            .collect();
        for (binding, lambda) in &functions {
            let modes = Self::initial_modes(*binding, lambda);
            self.functions.insert(*binding, modes);
        }
        while self.raise_modes(&functions) {}
    }

    pub(super) fn changes_vector_at(&self, callee: &TypedExpr, position: usize) -> bool {
        self.mode_at(callee, position) == Some(ParamMode::Mut)
    }

    fn initial_modes(function: BindingId, lambda: &TypedLambda) -> Vec<ParamMode> {
        let rebuilt = TailCalls::of(Some(function), lambda).rebuilt_parameters(lambda);
        let initial = |parameter: &TypedBinder| {
            if parameter.annotated || rebuilt.contains(&parameter.binding) {
                ParamMode::Own
            } else {
                ParamMode::Ref
            }
        };
        lambda.params.iter().map(initial).collect()
    }

    fn raise_modes(&mut self, functions: &[(BindingId, &TypedLambda)]) -> bool {
        let mut raised = false;
        for (binding, lambda) in functions {
            let modes = ParameterModeWalk::modes_of(self, *binding, lambda);
            raised |= self.functions[binding] != modes;
            self.functions.insert(*binding, modes);
        }
        raised
    }

    fn mode_at(&self, callee: &TypedExpr, position: usize) -> Option<ParamMode> {
        let TypedExprKind::Leaf(TypedLeaf::Global(function)) = callee.kind else {
            return None;
        };
        self.functions.get(&function)?.get(position).copied()
    }
}

impl<'a> ParameterModeWalk<'a> {
    fn modes_of(
        functions: &'a VectorModes,
        function: BindingId,
        lambda: &TypedLambda,
    ) -> Vec<ParamMode> {
        let parameters = lambda.params.iter().map(|parameter| parameter.binding);
        let current = functions.functions[&function].iter().copied();
        let mut walk = Self {
            functions,
            modes: parameters.clone().zip(current).collect(),
        };
        walk.moved(lambda.body.expressions().collect());
        parameters.map(|parameter| walk.modes[&parameter]).collect()
    }

    fn expr(&mut self, expr: &TypedExpr, context: ParamMode) {
        if let Some(PassedCall { callee, arguments }) = PassedCall::of(expr) {
            return self.call(callee, arguments);
        }
        match &expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => self.require(*binding, context),
            TypedExprKind::Control(control) => self.control(expr, control, context),
            TypedExprKind::Borrow(ReferenceKind::Mutable, place) => {
                self.expr(place, ParamMode::Mut)
            }
            TypedExprKind::Borrow(ReferenceKind::Shared, place) => self.expr(place, ParamMode::Ref),
            _ => self.moved(expr.children()),
        }
    }

    fn control(&mut self, expr: &TypedExpr, control: &TypedControl, context: ParamMode) {
        let results = control.results();
        let (returned, moved) = expr.children().into_iter().partition::<Vec<_>, _>(|child| {
            results.iter().any(|result| std::ptr::eq(*result, *child))
        });
        for result in returned {
            self.expr(result, context);
        }
        self.moved(moved);
    }

    fn moved(&mut self, values: Vec<&TypedExpr>) {
        for value in values {
            self.expr(value, ParamMode::Own);
        }
    }

    fn call(&mut self, callee: &TypedExpr, arguments: &[TypedArgument]) {
        self.expr(callee, ParamMode::Ref);
        for (position, argument) in arguments.iter().enumerate() {
            let mode = self.functions.mode_at(callee, position);
            let context = ArgumentContext::new(argument, mode);
            self.expr(&argument.value, context.mode());
        }
    }

    fn require(&mut self, binding: BindingId, context: ParamMode) {
        if let Some(mode) = self.modes.get_mut(&binding) {
            *mode = (*mode).max(context);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{VectorModes, VectorParameters};
    use crate::types::unifier::Unifier;
    use crate::types::{ParamMode, TypedProgram, TypedSource};

    struct ModesFixture {
        program: TypedProgram,
        modes: VectorModes,
    }

    impl ModesFixture {
        fn record(text: &str) -> Self {
            let program = TypedSource::expand(text).typed();
            let mut modes = VectorModes::default();
            let unifier = Unifier::default();
            let rust_types = program.declarations.types().rust_types();
            let vectors = VectorParameters::new(rust_types, &unifier);
            let modules = program.modules.iter();
            modes.record_group(modules.flat_map(|module| &module.definitions), &vectors);
            Self { program, modes }
        }

        fn first_mode(text: &str) -> ParamMode {
            Self::record(text).modes_of("probe")[0]
        }

        fn modes_of(&self, name: &str) -> &[ParamMode] {
            let bindings = &self.program.bindings;
            let recorded = self.modes.functions.iter();
            recorded
                .filter(|(binding, _)| bindings.get(**binding).name() == name)
                .map(|(_, modes)| modes.as_slice())
                .next()
                .expect("the function has a vector parameter with no written type")
        }
    }

    #[test]
    fn a_vector_that_is_only_read_is_borrowed() {
        let mode = ModesFixture::first_mode(
            "(type size (fn ((ref (vec int))) int))
             (defn size (years) (len years))
             (defn probe (years) (size years))",
        );
        assert_eq!(mode, ParamMode::Ref);
    }

    #[test]
    fn a_vector_that_gains_an_item_is_changed() {
        let mode = ModesFixture::first_mode("(defn probe (years) (push! years 2020) (len years))");
        assert_eq!(mode, ParamMode::Mut);
    }

    #[test]
    fn a_vector_lent_mutably_in_the_source_is_changed() {
        let mode = ModesFixture::first_mode(
            "(defn probe (years) (let (lent (mut years)) (push! lent 2020)))",
        );
        assert_eq!(mode, ParamMode::Mut);
    }

    #[test]
    fn a_vector_lent_in_the_source_is_borrowed() {
        let mode = ModesFixture::first_mode(
            "(defn probe (years) (let (lent (ref years)) (len (the (ref (vec int)) lent))))",
        );
        assert_eq!(mode, ParamMode::Ref);
    }

    #[test]
    fn a_vector_changed_in_a_closure_is_changed() {
        let mode = ModesFixture::first_mode(
            "(defn probe (years) (for-each (range 1 3) (fn (year) (push! years year))))",
        );
        assert_eq!(mode, ParamMode::Mut);
    }

    #[test]
    fn a_vector_that_is_changed_and_returned_is_moved() {
        let mode = ModesFixture::first_mode("(defn probe (years) (push! years 2020) years)");
        assert_eq!(mode, ParamMode::Own);
    }

    #[test]
    fn a_vector_returned_from_a_branch_is_moved() {
        let mode = ModesFixture::first_mode(
            "(defn probe (years) (push! years 2020) (if (empty? years) (vec) years))",
        );
        assert_eq!(mode, ParamMode::Own);
    }

    #[test]
    fn a_vector_lent_from_a_branch_is_not_moved() {
        let mode = ModesFixture::first_mode(
            "(defn probe (years) (push! years 1) (len (ref (if (empty? years) years years))))",
        );
        assert_eq!(mode, ParamMode::Mut);
    }

    #[test]
    fn a_vector_stored_in_another_vector_is_moved() {
        let mode = ModesFixture::first_mode("(defn probe (years) (push! years 1) (vec years))");
        assert_eq!(mode, ParamMode::Own);
    }

    #[test]
    fn a_vector_with_a_written_type_is_moved() {
        let fixture = ModesFixture::record(
            "(defn probe ((kept (vec int)) years) (push! years (len kept)) (println (len kept)))",
        );
        assert_eq!(fixture.modes_of("probe"), [ParamMode::Own, ParamMode::Mut]);
    }

    #[test]
    fn a_vector_replaced_by_a_tail_call_is_moved() {
        let mode = ModesFixture::first_mode(
            "(defn probe (years rounds)
               (push! years rounds)
               (if (> rounds 0) (probe (vec 1) (- rounds 1)) (len years)))",
        );
        assert_eq!(mode, ParamMode::Own);
    }

    #[test]
    fn a_vector_passed_to_a_function_that_changes_it_is_changed() {
        let mode = ModesFixture::first_mode(
            "(defn probe (years) (add-year! years))
             (defn add-year! (years) (push! years 2020))",
        );
        assert_eq!(mode, ParamMode::Mut);
    }

    #[test]
    fn a_change_reaches_each_function_of_a_recursive_group() {
        let mode = ModesFixture::first_mode(
            "(defn probe (years rounds)
               (if (> rounds 0) (add-year! years (- rounds 1)) (println \"done\")))
             (defn add-year! (years rounds)
               (push! years rounds)
               (probe years rounds))",
        );
        assert_eq!(mode, ParamMode::Mut);
    }
}
