use rustc_hash::FxHashMap;

use super::mode_demands::ModeDemands;
use super::mode_walk::ModeWalk;
use super::passing::ParamMode;
use super::tail_calls::TailCalls;
use super::tail_recurrence::TailRecurrence;
use super::ty::Type;
use super::typed::{
    TypedBinder, TypedDefinition, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf,
};
use super::vector_parameters::VectorParameters;
use crate::core::BindingId;
use crate::source::Span;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct VectorModes {
    functions: FxHashMap<BindingId, Vec<ParamMode>>,
}

struct VectorModeDemands<'a> {
    functions: &'a VectorModes,
    vectors: &'a VectorParameters<'a>,
    modes: FxHashMap<BindingId, ParamMode>,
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
        while self.raise_modes(&functions, vectors) {}
    }

    pub(super) fn changes_argument_at(&self, callee: &TypedExpr, position: usize) -> bool {
        let TypedExprKind::Leaf(TypedLeaf::Global(function, _)) = callee.kind else {
            return false;
        };
        self.modes_of(function).get(position) == Some(&ParamMode::Mut)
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

    fn raise_modes(
        &mut self,
        functions: &[(BindingId, &TypedLambda)],
        vectors: &VectorParameters<'_>,
    ) -> bool {
        let mut raised = false;
        for (binding, lambda) in functions {
            let modes = VectorModeDemands::new(self, vectors).modes_of(*binding, lambda);
            raised |= self.functions[binding] != modes;
            self.functions.insert(*binding, modes);
        }
        raised
    }

    fn modes_of(&self, function: BindingId) -> Vec<ParamMode> {
        self.functions.get(&function).cloned().unwrap_or_default()
    }

    pub(super) fn forget(&mut self, function: BindingId) {
        self.functions.remove(&function);
    }
}

impl<'a> VectorModeDemands<'a> {
    fn new(functions: &'a VectorModes, vectors: &'a VectorParameters<'a>) -> Self {
        Self {
            functions,
            vectors,
            modes: FxHashMap::default(),
        }
    }

    fn modes_of(mut self, function: BindingId, lambda: &TypedLambda) -> Vec<ParamMode> {
        let current = self.functions.modes_of(function);
        let parameters = lambda.params.iter().map(|parameter| parameter.binding);
        self.modes = parameters.clone().zip(current.iter().copied()).collect();
        let recurrence = TailRecurrence::of(function, lambda, current);
        ModeWalk::new(&mut self, recurrence).body(&lambda.body);
        parameters.map(|parameter| self.modes[&parameter]).collect()
    }
}

impl ModeDemands for VectorModeDemands<'_> {
    fn callee_modes(&mut self, callee: BindingId) -> Vec<ParamMode> {
        self.functions.modes_of(callee)
    }

    fn tracks(&self, binding: BindingId) -> bool {
        self.modes.contains_key(&binding)
    }

    fn require(&mut self, binding: BindingId, mode: ParamMode, _span: Span) {
        let required = self.modes.entry(binding).or_insert(mode);
        *required = (*required).max(mode);
    }

    fn moves_when_owned(&self, ty: &Type) -> bool {
        self.vectors.may_be_a_vector(ty)
    }

    fn moves_out_of_its_owner(&self, _part: &Type) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::{VectorModes, VectorParameters};
    use crate::types::generic_registry::GenericRegistry;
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
            let generics = GenericRegistry::default();
            let vectors = VectorParameters::new(rust_types, &generics, &unifier);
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
    fn a_vector_that_is_changed_and_returned_is_moved() {
        let mode = ModesFixture::first_mode("(defn probe (years) (push! years 2020) years)");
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

    #[test]
    fn a_vector_that_recurs_and_gains_an_item_is_changed() {
        let mode = ModesFixture::first_mode(
            "(defn probe (years rounds)
               (push! years rounds)
               (if (> rounds 0) (recur years (- rounds 1)) (println rounds)))",
        );
        assert_eq!(mode, ParamMode::Mut);
    }

    #[test]
    fn a_changed_vector_whose_match_binder_is_kept_is_moved() {
        let mode = ModesFixture::first_mode(
            "(defn probe (years) (push! years 1) (match years (kept kept)))",
        );
        assert_eq!(mode, ParamMode::Own);
    }

    #[test]
    fn a_parameter_beside_a_changed_vector_is_borrowed_when_a_part_is_kept() {
        let fixture = ModesFixture::record(
            "(defstruct garage :cars (vec int))
             (defn probe (years garage)
               (push! years 1)
               (let (kept (:cars garage)) (println (len kept))))",
        );
        assert_eq!(fixture.modes_of("probe"), [ParamMode::Mut, ParamMode::Ref]);
    }

    #[test]
    fn a_vector_passed_to_a_function_of_any_type_takes_its_mode() {
        let mode = ModesFixture::first_mode(
            "(defn show (years) (println (len years)))
             (defn probe (years) (push! years 1) (show years))",
        );
        assert_eq!(mode, ParamMode::Mut);
    }
}
