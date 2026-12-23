use std::marker::PhantomData;

use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::{BindingId, StructDerives};
use crate::diagnostic::Diagnostics;
use crate::expand::Program;
use crate::ownership::{InPlaceChanges, OwnershipGate, OwnershipVerdict, PostponedErrors};
use crate::types::{
    DefinitionGraph, DroppedInlineSchemes, EndlessInstantiationCheck, FieldReadSettlement,
    FormResult, FormResults, InferredCopies, InstantiationReport, LiteralDefaults, LiteralRule,
    MainResult, OpenProgram, OpenSchemes, ParameterBorrows, Pinning, Refusals, RefusedSignatures,
    RefusedTypes, SignatureTrial, SingleInstantiations, SuggestedScheme, Type, TypeChecker,
    TypedProgram,
};

pub struct ProgramChecker;

impl ProgramChecker {
    #[inline(never)]
    pub fn check<Gate: OwnershipGate>(program: &Program) -> Result<TypedProgram, Diagnostics> {
        let mut runs = CheckRuns::<Gate>::new(program, LiteralAssumptions::default());
        match runs.typed() {
            Ok(typed) => Self::whole_program(typed),
            Err(errors) => Err(Self::with_tried_signatures(runs, errors)),
        }
    }

    fn whole_program(typed: TypedProgram) -> Result<TypedProgram, Diagnostics> {
        MainResult::check(typed).and_then(EndlessInstantiationCheck::check)
    }

    fn with_tried_signatures<Gate: OwnershipGate>(
        mut runs: CheckRuns<'_, Gate>,
        mut errors: Diagnostics,
    ) -> Diagnostics {
        let refused_types = Self::refused_types(&runs, &errors);
        if !refused_types.is_empty() {
            runs = CheckRuns::new(
                runs.program,
                LiteralAssumptions::refusing_types(refused_types),
            );
            errors = runs.typed().err().unwrap_or_default();
        }
        let refused = Self::refused_signatures(&runs, &errors);
        if refused.is_empty() {
            return errors;
        }
        let assumptions = runs.assumptions.refusing(refused);
        CheckRuns::<Gate>::new(runs.program, assumptions).errors()
    }

    fn refused_types<Gate: OwnershipGate>(
        runs: &CheckRuns<'_, Gate>,
        errors: &Diagnostics,
    ) -> RefusedTypes {
        let trial = Self::signature_trial(runs, errors);
        let shown = (runs.literal_defaults).type_trials_shown_in(errors, &runs.program.bindings);
        (shown.into_iter())
            .map(|trials| {
                let place = trials.place();
                let refused = trials.count_refused(|signature| {
                    Self::adds_an_error::<Gate>(&trial, place.function, signature)
                });
                (place, refused)
            })
            .collect()
    }

    fn refused_signatures<Gate: OwnershipGate>(
        runs: &CheckRuns<'_, Gate>,
        errors: &Diagnostics,
    ) -> RefusedSignatures {
        let trial = Self::signature_trial(runs, errors);
        let shown = (runs.literal_defaults).advice_shown_in(errors, &runs.program.bindings);
        (shown.into_iter())
            .map(|(place, advice)| {
                let refused = advice.count_refused(|signature| {
                    Self::adds_an_error::<Gate>(&trial, place.function, signature)
                });
                (place, refused)
            })
            .collect()
    }

    fn signature_trial<'a, Gate: OwnershipGate>(
        runs: &CheckRuns<'a, Gate>,
        errors: &Diagnostics,
    ) -> SignatureTrial<'a> {
        let open_schemes = runs.literal_defaults.open_schemes().clone();
        SignatureTrial::new(runs.program, open_schemes, errors)
    }

    fn adds_an_error<Gate: OwnershipGate>(
        trial: &SignatureTrial<'_>,
        function: BindingId,
        signature: &SuggestedScheme,
    ) -> bool {
        trial.adds_an_error(function, signature, |tried, open_schemes| {
            CheckRuns::<Gate>::new(tried, LiteralAssumptions::opening(open_schemes)).errors()
        })
    }

    pub fn form_results(
        program: &Program,
        printer: BindingId,
    ) -> Result<Vec<FormResult>, Diagnostics> {
        let typed = TypeChecker::check::<DroppedInlineSchemes>(
            program,
            &DefinitionGraph::of(program),
            &FxHashSet::default(),
            &InferredCopies::default(),
            &FxHashMap::default(),
            LiteralRule::default(),
            &OpenSchemes::default(),
        )
        .map_err(Self::errors_only)?;
        Ok(FormResults::of(&typed, printer))
    }

    fn errors_only(mut diagnostics: Diagnostics) -> Diagnostics {
        diagnostics.retain(|diagnostic| diagnostic.severity().is_error());
        diagnostics
    }
}

#[derive(Default)]
struct LiteralAssumptions {
    open_schemes: OpenSchemes,
    refusals: Refusals,
}

impl LiteralAssumptions {
    fn opening(open_schemes: OpenSchemes) -> Self {
        Self {
            open_schemes,
            ..Self::default()
        }
    }

    fn refusing_types(types: RefusedTypes) -> Self {
        Self {
            refusals: Refusals {
                types,
                ..Refusals::default()
            },
            ..Self::default()
        }
    }

    fn refusing(mut self, signatures: RefusedSignatures) -> Self {
        self.refusals.signatures = signatures;
        self
    }
}

#[derive(Default)]
struct HeldErrors {
    postponed: PostponedErrors,
    part_moves: Diagnostics,
}

impl HeldErrors {
    fn is_empty(&self) -> bool {
        self.postponed.is_empty() && self.part_moves.is_empty()
    }

    fn confirmed_by(self, ownership: &mut OwnershipVerdict) -> Self {
        let postponed = std::mem::take(&mut ownership.postponed);
        Self {
            postponed: self.postponed.confirmed_by(postponed),
            part_moves: std::mem::take(&mut ownership.part_moves).into_all(),
        }
    }

    fn joined_to_warnings(self, warnings: Diagnostics) -> Diagnostics {
        let mut errors = self.postponed.joined_to(warnings);
        errors.extend(self.part_moves);
        errors
    }

    fn joined_to_errors(self, errors: Diagnostics) -> Diagnostics {
        self.postponed.joined_to(errors)
    }
}

struct CheckRuns<'a, Gate: OwnershipGate> {
    program: &'a Program,
    graph: DefinitionGraph<'a>,
    blocked: FxHashSet<BindingId>,
    inferred_copies: InferredCopies,
    held_errors: HeldErrors,
    pinning: Pinning,
    assumptions: LiteralAssumptions,
    literal_defaults: LiteralDefaults,
    inferred_expressions: usize,
    gate: PhantomData<Gate>,
}

struct CheckedProgram {
    program: TypedProgram,
    ownership: OwnershipVerdict,
    instantiations: InstantiationReport,
    literals: LiteralRule,
}

impl CheckedProgram {
    fn open_program(&self) -> OpenProgram<'_> {
        OpenProgram::new(&self.instantiations, &self.program)
    }
}

impl<'a, Gate: OwnershipGate> CheckRuns<'a, Gate> {
    fn new(program: &'a Program, assumptions: LiteralAssumptions) -> Self {
        Self {
            program,
            graph: DefinitionGraph::of(program),
            blocked: FxHashSet::default(),
            inferred_copies: InferredCopies::default(),
            held_errors: HeldErrors::default(),
            pinning: Pinning::default(),
            assumptions,
            literal_defaults: LiteralDefaults::default(),
            inferred_expressions: 0,
            gate: PhantomData,
        }
    }

    fn typed(&mut self) -> Result<TypedProgram, Diagnostics> {
        let first = self.open_run()?;
        let last = self.finish(first)?;
        let mut typed = self.with_final_type_texts(last)?;
        typed.checking.inferred_expressions = self.inferred_expressions;
        self.without_held_errors(typed)
    }

    fn errors(mut self) -> Diagnostics {
        (self.typed().and_then(ProgramChecker::whole_program).err()).unwrap_or_default()
    }

    fn without_held_errors(&mut self, typed: TypedProgram) -> Result<TypedProgram, Diagnostics> {
        if self.held_errors.is_empty() {
            return Ok(typed);
        }
        Err(std::mem::take(&mut self.held_errors).joined_to_warnings(typed.warnings))
    }

    fn with_final_type_texts(&mut self, last: CheckedProgram) -> Result<TypedProgram, Diagnostics> {
        let mut typed = last.program;
        if typed.type_texts.is_empty() {
            return Ok(typed);
        }
        let borrows = ParameterBorrows::of(&typed);
        let shown = if self.needs_unpinned_type_texts() {
            let unpinned = self.check_types(self.pinning.literal_pins(), last.literals)?;
            self.inferred_expressions += unpinned.checking.inferred_expressions;
            borrows.shown_texts(&unpinned)
        } else {
            borrows.shown_texts(&typed)
        };
        typed.type_texts.adopt(&mut typed.modules, shown);
        Ok(typed)
    }

    fn needs_unpinned_type_texts(&self) -> bool {
        self.pinning.pins_type_parameters()
    }

    fn finish(&mut self, first: CheckedProgram) -> Result<CheckedProgram, Diagnostics> {
        self.learn_from(&first);
        if self.is_settled(&first) {
            return Ok(first);
        }
        let pinned = match self.pin_open_literals()? {
            Some(pinned) if pinned.program.literal_generics.is_empty() => return Ok(pinned),
            pinned => pinned,
        };
        let latest = pinned.as_ref().unwrap_or(&first);
        self.literal_defaults = LiteralDefaults::of(
            latest.open_program(),
            first.open_program(),
            &self.assumptions.refusals,
        );
        self.pin_until_stable()
    }

    fn learn_from(&mut self, first: &CheckedProgram) {
        self.blocked = Self::inferred_copy_changed(&first.program);
        self.inferred_copies = first.ownership.inferred_copies.clone();
        self.pinning.extend(Pinning::of(&first.instantiations));
    }

    fn is_settled(&self, first: &CheckedProgram) -> bool {
        self.blocked.is_empty()
            && self.inferred_copies.is_empty()
            && self.pinning.is_empty()
            && first.program.literal_generics.is_empty()
    }

    fn pin_open_literals(&mut self) -> Result<Option<CheckedProgram>, Diagnostics> {
        if self.pinning.is_empty() {
            return Ok(None);
        }
        loop {
            let open = self.open_run()?;
            let next = self.new_pins(&open.instantiations);
            if next.is_empty() {
                return Ok(Some(open));
            }
            self.pinning.extend(next);
        }
    }

    fn pin_until_stable(&mut self) -> Result<CheckedProgram, Diagnostics> {
        loop {
            let checked = self.defaulting_run()?;
            let next = self.new_pins(&checked.instantiations);
            if next.is_empty() {
                return Ok(checked);
            }
            self.pinning.extend(next);
        }
    }

    fn new_pins(&self, report: &InstantiationReport) -> Pinning {
        Pinning::of(report).unknown_to(&self.pinning)
    }

    fn open_run(&mut self) -> Result<CheckedProgram, Diagnostics> {
        self.attempt(LiteralRule::default())
    }

    fn defaulting_run(&mut self) -> Result<CheckedProgram, Diagnostics> {
        self.attempt(LiteralRule::defaulting(self.literal_defaults.clone()))
    }

    fn attempt(&mut self, literals: LiteralRule) -> Result<CheckedProgram, Diagnostics> {
        match self.typed_and_owned(literals) {
            Ok(mut checked) => {
                self.inferred_expressions += checked.program.checking.inferred_expressions;
                checked
                    .program
                    .warnings
                    .extend(self.program.warnings.clone());
                self.held_errors =
                    std::mem::take(&mut self.held_errors).confirmed_by(&mut checked.ownership);
                Ok(checked)
            }
            Err(mut diagnostics) => {
                diagnostics.extend(self.program.warnings.clone());
                Err(std::mem::take(&mut self.held_errors).joined_to_errors(diagnostics))
            }
        }
    }

    fn typed_and_owned(&self, literals: LiteralRule) -> Result<CheckedProgram, Diagnostics> {
        let mut typed = self.check_types(self.pinning.pins(), literals.clone())?;
        let instantiations = InstantiationReport::of(self.program, &self.graph, &typed);
        FieldReadSettlement::new(&instantiations, self.program).settle(&mut typed)?;
        typed.ownership.single_instantiations =
            Self::single_instantiations(&instantiations, &typed);
        let ownership = Self::check_ownership(&mut typed)?;
        Ok(CheckedProgram {
            program: typed,
            ownership,
            instantiations,
            literals,
        })
    }

    fn single_instantiations(
        report: &InstantiationReport,
        typed: &TypedProgram,
    ) -> SingleInstantiations {
        let definitions = typed.modules.iter().flat_map(|module| &module.definitions);
        let substitution = definitions
            .filter_map(|definition| report.one_type(definition.binding))
            .flatten()
            .collect();
        SingleInstantiations::new(substitution)
    }

    fn check_types(
        &self,
        pins: &FxHashMap<BindingId, Type>,
        literals: LiteralRule,
    ) -> Result<TypedProgram, Diagnostics> {
        TypeChecker::check::<Gate::Schemes>(
            self.program,
            &self.graph,
            &self.blocked,
            &self.inferred_copies,
            pins,
            literals,
            &self.assumptions.open_schemes,
        )
    }

    fn check_ownership(typed: &mut TypedProgram) -> Result<OwnershipVerdict, Diagnostics> {
        let mut diagnostics = std::mem::take(&mut typed.unnameable_types);
        match Gate::verdict(typed) {
            Ok(verdict) if diagnostics.is_empty() => return Ok(verdict),
            Ok(verdict) => {
                diagnostics.extend(verdict.postponed);
                diagnostics.extend(verdict.part_moves.into_decided());
            }
            Err(ownership_errors) => diagnostics.extend(ownership_errors),
        }
        diagnostics.extend(std::mem::take(&mut typed.warnings));
        Err(diagnostics)
    }

    fn inferred_copy_changed(typed: &TypedProgram) -> FxHashSet<BindingId> {
        InPlaceChanges::of(typed)
            .into_iter()
            .filter(|binding| {
                typed
                    .declarations
                    .types()
                    .structs()
                    .get(*binding)
                    .is_some_and(|definition| {
                        definition.written_derive.is_none()
                            && definition.derives.contains(&StructDerives::COPY)
                    })
                    || typed
                        .declarations
                        .types()
                        .enums()
                        .get(*binding)
                        .is_some_and(|definition| {
                            definition.written_derive.is_none()
                                && definition.derives.contains(&StructDerives::COPY)
                        })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::{CheckRuns, CheckedProgram, LiteralAssumptions, ProgramChecker};
    use crate::core::BindingId;
    use crate::ownership::EnforcedOwnership;
    use crate::types::{LiteralDefaults, Refusals, TypedSource};

    struct RunsFixture {
        source: TypedSource,
    }

    impl RunsFixture {
        const WRITTEN_TYPES: &str = "
            (defn greet ((name str)) (println \"hello \" name))
            (defn main () (greet \"Ana\"))";

        const UNUSED_OPEN_LITERAL: &str = "
            (defn triple (n) (* n 3))
            (defn main () (println \"Leaf\"))";

        const GENERIC_USED_AT_ONE_TYPE: &str = "
            (defn larger (left right) (if (> left right) left right))
            (defn main () (println (larger (the u16 2024) (the u16 2019))))";

        const TYPE_TEXT_OF_A_PINNED_GENERIC: &str = "
            (defn wrap (x) (println (infer x)) (some x))
            (defn main () (prn (wrap 1)))";

        const TYPE_TEXT_OF_A_PINNED_LITERAL: &str = "
            (defn bump (x) (println (infer x)) (+ x 1))
            (defn main () (prn (bump (the u16 2))))";

        const CLOSURE_IN_AN_OPERAND: &str = "
            (defn text () (infer (map (iter (vec 1)) (fn (x) x))))
            (defn main () (println (text)))";

        const STRUCT_CHANGED_IN_PLACE: &str = "
            (def add-one! (rust \"std::ops::AddAssign::add_assign({0}, 1)\" (fn ((mut i64)) unit)))
            (defstruct tally :total i64)
            (defn bump-tally! (t) (add-one! (field t total)))
            (defn main ()
              (local t (->tally 5))
              (bump-tally! t)
              (println (:total t)))";

        const COPIED_GENERIC_BESIDE_A_PIN: &str = "
            (defn twice (x) (pair x x))
            (defn port () 8080)
            (defn listen ((p u16)) p)
            (defn main ()
              (let-match ((pair left right) (twice 7)) (println left right))
              (let-match ((pair left right) (twice 2.5)) (println left right))
              (println (listen (port))))";

        const READ_OF_A_FIELD_OF_TWO_STRUCTS: &str = "
            (defstruct cat :name string)
            (defstruct dog :name string)
            (defn yell (x) (upper-case (:name x)))
            (defn main ()
              (println (yell (->cat (str \"tom\"))))
              (println (:name (->dog (str \"rex\")))))";

        const READ_OF_A_FIELD_OF_ONE_STRUCT: &str = "
            (defstruct cat :name string)
            (defstruct dog :tag string)
            (defn yell (x) (upper-case (:name x)))
            (defn main ()
              (println (yell (->cat (str \"tom\"))))
              (println (:tag (->dog (str \"rex\")))))";

        const IF_WITH_LITERAL_BRANCHES: &str = "
            (defn pick (x) (if x 1 2))
            (defn main () (println (pick true)))";

        const IF_WITH_A_NESTED_IF: &str = "
            (defn pick (x) (if x (if x 1 2) 2))
            (defn main () (println (pick true)))";

        const LOCAL_WITHOUT_A_WRITTEN_TYPE: &str = "
            (defn main () (let (year 2025) (println year)))";

        const LOCAL_WITH_A_WRITTEN_TYPE: &str = "
            (defn main () (let ((year int) 2025) (println year)))";

        const RECURSIVE_IMPL_WITHOUT_A_BODY_BOUND: &str = "
            (defstruct (chain a) :value a :depth int)
            (deftrait walk (walk (fn ((ref self)) bool)))
            (impl walk (chain a)
              (walk (link)
                (if (= (:depth link) 0)
                  true
                  (walk (ref (->chain (identity (:depth link)) 0))))))
            (defn main () (println (walk (ref (->chain 1 1)))))";

        const RECURSIVE_IMPL_WITH_A_BODY_BOUND: &str = "
            (defstruct (chain a) :value a :depth int)
            (deftrait walk (walk (fn ((ref self)) bool)))
            (impl walk (chain a)
              (walk (link)
                (if (= (:depth link) 0)
                  true
                  (walk (ref (->chain (clone (:value link)) 0))))))
            (defn main () (println (walk (ref (->chain 1 1)))))";

        fn prelude_definitions(source: &TypedSource) -> Vec<BindingId> {
            source
                .program()
                .modules
                .iter()
                .filter(|module| module.is_embedded())
                .flat_map(|module| module.definitions())
                .map(|(binding, _)| binding)
                .collect()
        }

        fn new(text: &str) -> Self {
            Self {
                source: TypedSource::expand(text),
            }
        }

        fn runs(&self) -> CheckRuns<'_, EnforcedOwnership> {
            CheckRuns::new(self.source.program(), LiteralAssumptions::default())
        }

        fn open_run(&self, runs: &mut CheckRuns<EnforcedOwnership>) -> CheckedProgram {
            runs.open_run().expect("the source checks")
        }

        fn learned_runs(&self) -> (CheckRuns<'_, EnforcedOwnership>, CheckedProgram) {
            let mut runs = self.runs();
            let first = self.open_run(&mut runs);
            runs.learn_from(&first);
            (runs, first)
        }

        fn settles_after_the_open_run(&self) -> bool {
            let (runs, first) = self.learned_runs();
            runs.is_settled(&first)
        }

        fn learned_pin_count(&self) -> usize {
            self.learned_runs().0.pinning.pins().len()
        }

        fn needs_unpinned_type_texts(&self) -> bool {
            let mut runs = self.runs();
            let first = self.open_run(&mut runs);
            runs.finish(first).expect("the source checks");
            runs.needs_unpinned_type_texts()
        }

        fn inferred_expressions_of_the_unpinned_run(&self) -> usize {
            let mut runs = self.runs();
            let first = self.open_run(&mut runs);
            let last = runs.finish(first).expect("the source checks");
            let before = runs.inferred_expressions;
            runs.with_final_type_texts(last).expect("the source checks");
            runs.inferred_expressions - before
        }

        fn type_text_walks(&self) -> usize {
            self.runs()
                .typed()
                .expect("the source checks")
                .checking
                .type_text_walks
        }

        fn closure_type_count(&self) -> usize {
            self.runs()
                .typed()
                .expect("the source checks")
                .closure_types
                .len()
        }

        fn learned_in_place_change_count(&self) -> usize {
            self.learned_runs().0.blocked.len()
        }

        fn learns_inferred_copies(&self) -> bool {
            !self.learned_runs().0.inferred_copies.is_empty()
        }

        fn open_signatures(&self) -> String {
            self.open_run(&mut self.runs()).program.entry_signatures()
        }

        fn checked_signatures(&self) -> String {
            self.runs()
                .typed()
                .expect("the source checks")
                .entry_signatures()
        }

        fn checked_inferred_expressions(&self) -> usize {
            self.runs()
                .typed()
                .expect("the source checks")
                .checking
                .inferred_expressions
        }

        fn inferred_expressions_of_the_open_run(&self) -> usize {
            let open = self.open_run(&mut self.runs());
            open.program.checking.inferred_expressions
        }

        fn inferred_expressions_of_the_open_and_defaulting_runs(&self) -> [usize; 2] {
            let (mut runs, open) = self.learned_runs();
            runs.literal_defaults = LiteralDefaults::of(
                open.open_program(),
                open.open_program(),
                &Refusals::default(),
            );
            let defaulted = runs.defaulting_run().expect("the source checks");
            [open, defaulted].map(|run| run.program.checking.inferred_expressions)
        }
    }

    #[test]
    fn a_program_with_written_types_settles_after_the_open_run() {
        assert!(RunsFixture::new(RunsFixture::WRITTEN_TYPES).settles_after_the_open_run());
    }

    #[test]
    fn an_unused_open_literal_needs_a_defaulting_run() {
        assert!(!RunsFixture::new(RunsFixture::UNUSED_OPEN_LITERAL).settles_after_the_open_run());
    }

    #[test]
    fn the_checked_program_counts_the_inferred_expressions_of_every_run() {
        let fixture = RunsFixture::new(RunsFixture::UNUSED_OPEN_LITERAL);
        let separate_runs: usize = fixture
            .inferred_expressions_of_the_open_and_defaulting_runs()
            .iter()
            .sum();
        assert_eq!(fixture.checked_inferred_expressions(), separate_runs);
    }

    #[test]
    fn each_operand_of_an_if_counts_as_an_inferred_expression() {
        let flat = RunsFixture::new(RunsFixture::IF_WITH_LITERAL_BRANCHES);
        let nested = RunsFixture::new(RunsFixture::IF_WITH_A_NESTED_IF);
        let operands_of_an_if = 3;
        assert_eq!(
            nested.inferred_expressions_of_the_open_run(),
            flat.inferred_expressions_of_the_open_run() + operands_of_an_if
        );
    }

    #[test]
    fn the_value_of_a_local_with_a_written_type_counts_as_an_inferred_expression() {
        let inferred = RunsFixture::new(RunsFixture::LOCAL_WITHOUT_A_WRITTEN_TYPE);
        let written = RunsFixture::new(RunsFixture::LOCAL_WITH_A_WRITTEN_TYPE);
        assert_eq!(
            written.inferred_expressions_of_the_open_run(),
            inferred.inferred_expressions_of_the_open_run()
        );
    }

    #[test]
    fn the_rounds_for_a_field_of_two_structs_add_to_the_work_of_the_last_round() {
        let one_round = RunsFixture::new(RunsFixture::READ_OF_A_FIELD_OF_ONE_STRUCT);
        let three_rounds = RunsFixture::new(RunsFixture::READ_OF_A_FIELD_OF_TWO_STRUCTS);
        let last_two_rounds = 2 * one_round.inferred_expressions_of_the_open_run();
        assert!(three_rounds.inferred_expressions_of_the_open_run() > last_two_rounds);
    }

    #[test]
    fn the_round_for_an_impl_body_bound_adds_to_the_work_of_the_last_round() {
        let one_round = RunsFixture::new(RunsFixture::RECURSIVE_IMPL_WITHOUT_A_BODY_BOUND);
        let two_rounds = RunsFixture::new(RunsFixture::RECURSIVE_IMPL_WITH_A_BODY_BOUND);
        assert_eq!(
            two_rounds.inferred_expressions_of_the_open_run(),
            2 * one_round.inferred_expressions_of_the_open_run()
        );
    }

    #[test]
    fn the_defaulting_run_changes_the_open_literal_signature() {
        let fixture = RunsFixture::new(RunsFixture::UNUSED_OPEN_LITERAL);
        let defaulted = "(type triple (fn (int) int))";
        assert!(!fixture.open_signatures().contains(defaulted));
        assert!(fixture.checked_signatures().contains(defaulted));
    }

    #[test]
    fn a_generic_used_at_one_type_needs_a_pin_run() {
        let fixture = RunsFixture::new(RunsFixture::GENERIC_USED_AT_ONE_TYPE);
        assert_eq!(fixture.learned_pin_count(), 1);
    }

    #[test]
    fn the_pin_run_changes_the_generic_signature() {
        let fixture = RunsFixture::new(RunsFixture::GENERIC_USED_AT_ONE_TYPE);
        let pinned = "(type larger (fn (u16 u16) u16))";
        assert!(!fixture.open_signatures().contains(pinned));
        assert!(fixture.checked_signatures().contains(pinned));
    }

    #[test]
    fn a_pinned_generic_without_a_type_text_runs_no_unpinned_check() {
        let fixture = RunsFixture::new(RunsFixture::GENERIC_USED_AT_ONE_TYPE);
        assert_eq!(fixture.inferred_expressions_of_the_unpinned_run(), 0);
    }

    #[test]
    fn a_type_text_in_a_pinned_generic_needs_an_unpinned_run() {
        let fixture = RunsFixture::new(RunsFixture::TYPE_TEXT_OF_A_PINNED_GENERIC);
        assert!(fixture.needs_unpinned_type_texts());
        assert!(fixture.inferred_expressions_of_the_unpinned_run() > 0);
    }

    #[test]
    fn a_program_with_no_infer_form_walks_for_no_type_text() {
        let fixture = RunsFixture::new(RunsFixture::WRITTEN_TYPES);
        assert_eq!(fixture.type_text_walks(), 0);
    }

    #[test]
    fn a_program_with_an_infer_form_walks_for_its_type_texts() {
        let fixture = RunsFixture::new(RunsFixture::CLOSURE_IN_AN_OPERAND);
        assert!(fixture.type_text_walks() > 0);
    }

    #[test]
    fn a_closure_in_an_operand_gives_no_definition_a_closure_type() {
        let fixture = RunsFixture::new(RunsFixture::CLOSURE_IN_AN_OPERAND);
        assert_eq!(fixture.closure_type_count(), 0);
    }

    #[test]
    fn a_type_text_beside_only_literal_pins_needs_no_unpinned_run() {
        let fixture = RunsFixture::new(RunsFixture::TYPE_TEXT_OF_A_PINNED_LITERAL);
        assert!(!fixture.needs_unpinned_type_texts());
    }

    #[test]
    fn the_unpinned_run_keeps_the_pinned_signature() {
        let fixture = RunsFixture::new(RunsFixture::TYPE_TEXT_OF_A_PINNED_GENERIC);
        assert!(
            fixture
                .checked_signatures()
                .contains("(type wrap (fn (int) (option int)))")
        );
    }

    #[test]
    fn the_open_run_finds_the_in_place_changes_that_the_next_run_reads() {
        let fixture = RunsFixture::new(RunsFixture::STRUCT_CHANGED_IN_PLACE);
        assert_eq!(fixture.learned_in_place_change_count(), 1);
    }

    #[test]
    fn every_prelude_definition_passes_the_type_and_ownership_checks() {
        let mut source = TypedSource::expand(RunsFixture::WRITTEN_TYPES);
        for binding in RunsFixture::prelude_definitions(&source) {
            source.check_also(binding);
        }
        assert!(ProgramChecker::check::<EnforcedOwnership>(source.program()).is_ok());
    }

    #[test]
    fn the_open_run_infers_the_copies_that_the_next_run_reads() {
        let fixture = RunsFixture::new(RunsFixture::COPIED_GENERIC_BESIDE_A_PIN);
        assert!(fixture.learns_inferred_copies());
    }
}
