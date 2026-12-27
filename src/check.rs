mod carried_errors;
mod changed_copies;
mod checked_program;
mod final_errors;
mod ownership_run;
mod refused_check;
mod refused_program;
mod run_memory;

use std::marker::PhantomData;

use rustc_hash::{FxHashMap, FxHashSet};

use carried_errors::CarriedErrors;
use changed_copies::ChangedCopies;
use checked_program::CheckedProgram;
use final_errors::FinalErrors;
use ownership_run::{OwnershipRun, SkippedRun};
use refused_check::RefusedCheck;
use refused_program::RefusedProgram;
use run_memory::RunMemory;

use crate::core::BindingId;
use crate::diagnostic::Diagnostics;
use crate::expand::Program;
use crate::ownership::OwnershipGate;
use crate::types::{
    CheckRun, DefinitionGraph, DroppedInlineSchemes, EndlessInstantiationCheck, FormResult,
    FormResults, InferredCopies, InheritedRules, InstantiationReport, LearnedFacts, MainResult,
    ParameterBorrows, Pinning, RunRules, Type, TypedProgram,
};

pub struct ProgramChecker;

impl ProgramChecker {
    #[inline(never)]
    pub fn check<Gate: OwnershipGate>(program: &Program) -> Result<TypedProgram, Diagnostics> {
        CheckRuns::<Gate>::new(program, LearnedFacts::default())
            .typed()
            .and_then(MainResult::check)
            .and_then(EndlessInstantiationCheck::check)
    }

    fn check_with_every_function_reached<Gate: OwnershipGate>(
        program: &Program,
    ) -> Result<TypedProgram, Diagnostics> {
        CheckRuns::<Gate>::new(program, LearnedFacts::with_every_function_reached()).typed()
    }

    pub fn form_results(
        program: &Program,
        printer: BindingId,
    ) -> Result<Vec<FormResult>, Diagnostics> {
        let checked = CheckRun::new(program, &DefinitionGraph::of(program), RunRules::default())
            .check::<DroppedInlineSchemes>(&LearnedFacts::default())
            .map_err(|refused| Self::errors_only(refused.diagnostics))?;
        Ok(FormResults::of(&checked.program, printer))
    }

    fn errors_only(mut diagnostics: Diagnostics) -> Diagnostics {
        diagnostics.retain(|diagnostic| diagnostic.severity().is_error());
        diagnostics
    }
}

struct CheckRuns<'a, Gate: OwnershipGate> {
    program: &'a Program,
    graph: DefinitionGraph<'a>,
    blocked: FxHashSet<BindingId>,
    inferred_copies: InferredCopies,
    carried: CarriedErrors,
    pinning: Pinning,
    learned: RunMemory,
    inferred_expressions: usize,
    gate: PhantomData<Gate>,
}

impl<'a, Gate: OwnershipGate> CheckRuns<'a, Gate> {
    fn new(program: &'a Program, learned: LearnedFacts) -> Self {
        Self {
            program,
            graph: DefinitionGraph::of(program),
            blocked: FxHashSet::default(),
            inferred_copies: InferredCopies::default(),
            carried: CarriedErrors::default(),
            pinning: Pinning::default(),
            learned: RunMemory::starting_from(learned),
            inferred_expressions: 0,
            gate: PhantomData,
        }
    }

    fn typed(mut self) -> Result<TypedProgram, Diagnostics> {
        self.pinned().or_else(|refused| {
            let unreached = self.learned.latest.unreached().bodies_in(&self.graph);
            RefusedProgram::new(refused, unreached).judged_by(|| {
                ProgramChecker::check_with_every_function_reached::<Gate>(self.program)
            })
        })
    }

    fn pinned(&mut self) -> Result<TypedProgram, Diagnostics> {
        let first = self.open_run()?;
        let last = self.finish(first)?;
        let mut typed = (self.with_final_type_texts(last)).map_err(|refused| {
            std::mem::take(&mut self.carried).with_the_latest_run_added_to(refused)
        })?;
        typed.checking.inferred_expressions = self.inferred_expressions;
        self.without_carried_errors(typed)
    }

    fn without_carried_errors(&mut self, typed: TypedProgram) -> Result<TypedProgram, Diagnostics> {
        if self.carried.is_empty() {
            return Ok(typed);
        }
        let found =
            std::mem::take(&mut self.carried).with_the_latest_run_added_to(Diagnostics::default());
        FinalErrors::new(found, typed)
            .judged_by(|| ProgramChecker::check_with_every_function_reached::<Gate>(self.program))
    }

    fn with_final_type_texts(&mut self, last: CheckedProgram) -> Result<TypedProgram, Diagnostics> {
        let mut typed = last.program;
        if typed.type_texts.is_empty() {
            return Ok(typed);
        }
        let borrows = ParameterBorrows::of(&typed);
        let shown = if self.needs_unpinned_type_texts() {
            let unpinned = self.unpinned_types(last.inherited)?;
            self.inferred_expressions += unpinned.checking.inferred_expressions;
            borrows.shown_texts(&unpinned)
        } else {
            borrows.shown_texts(&typed)
        };
        let copies = typed.ownership.field_copies.placed();
        (typed.type_texts).adopt(&mut typed.modules, shown, copies);
        Ok(typed)
    }

    fn needs_unpinned_type_texts(&self) -> bool {
        self.pinning.pins_type_parameters()
    }

    fn unpinned_types(&self, inherited: InheritedRules) -> Result<TypedProgram, Diagnostics> {
        let run = self.run(self.pinning.literal_pins(), inherited);
        let start = &self.learned.without_pins;
        (start.or_from_nothing(|learned| run.check::<Gate::Schemes>(learned)))
            .map(|checked| checked.program)
            .map_err(|refused| refused.diagnostics)
    }

    fn finish(&mut self, first: CheckedProgram) -> Result<CheckedProgram, Diagnostics> {
        self.learn_from(&first);
        if self.is_settled(&first) {
            return Ok(first);
        }
        let latest = match self.pin_open_literals()? {
            Some(open) if open.program.literal_generics.is_empty() => return Ok(open),
            Some(open) => open,
            None => first,
        };
        self.pin_until_stable(&InheritedRules::after(
            &latest.instantiations,
            &latest.program,
        ))
    }

    fn learn_from(&mut self, first: &CheckedProgram) {
        self.learned.without_pins = first.learned.clone();
        self.learned.copies = InheritedRules::of_copies_in(&first.program);
        self.blocked = ChangedCopies::of(&first.program);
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

    fn pin_until_stable(
        &mut self,
        inherited: &InheritedRules,
    ) -> Result<CheckedProgram, Diagnostics> {
        loop {
            let checked = self.attempt(inherited.clone())?;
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
        self.attempt(InheritedRules::default())
    }

    fn attempt(&mut self, inherited: InheritedRules) -> Result<CheckedProgram, Diagnostics> {
        match self.typed_with_known_copies_on_refusal(inherited) {
            Ok(mut checked) => {
                self.inferred_expressions += checked.program.checking.inferred_expressions;
                self.learned.latest = checked.learned.clone();
                checked
                    .program
                    .warnings
                    .extend(self.program.warnings.clone());
                if !checked.ownership.is_skipped {
                    self.carried = std::mem::take(&mut self.carried)
                        .followed_by(checked.ownership.take_errors());
                }
                Ok(checked)
            }
            Err(mut refused) => {
                let unreached = refused.run.unreached.clone();
                self.learned.latest = self.learned.latest.knowing(unreached);
                (refused.run.diagnostics).extend(self.program.warnings.clone());
                Err(std::mem::take(&mut self.carried).with_the_latest_run_replaced_by(refused))
            }
        }
    }

    fn typed_with_known_copies_on_refusal(
        &self,
        inherited: InheritedRules,
    ) -> Result<CheckedProgram, RefusedCheck> {
        let copying = inherited.joined_by_copies_of(&self.learned.copies);
        (self.typed_and_owned(inherited)).or_else(|refused| match copying {
            Some(copying) => self.typed_and_owned(copying).map_err(|_| refused),
            None => Err(refused),
        })
    }

    fn typed_and_owned(&self, inherited: InheritedRules) -> Result<CheckedProgram, RefusedCheck> {
        let full = OwnershipRun::<Gate>::new(self.program, &self.graph);
        if self.skips_a_check() {
            let skipped = SkippedRun {
                pinned: &self.pinning,
                keeps_literals_open: inherited.keep_literals_open(),
                is_first: self.inferred_expressions == 0,
            };
            self.typed_and_owned_by(&full.skipping(skipped), inherited.clone())
                .or_else(|_| self.typed_and_owned_by(&full, inherited))
        } else {
            self.typed_and_owned_by(&full, inherited)
        }
    }

    fn skips_a_check(&self) -> bool {
        match std::env::var("KNAVE_CHECK_OPTION").as_deref() {
            Ok("today") => false,
            Ok("a") => self.inferred_expressions > 0,
            _ => true,
        }
    }

    fn typed_and_owned_by(
        &self,
        ownership: &OwnershipRun<'_, Gate>,
        inherited: InheritedRules,
    ) -> Result<CheckedProgram, RefusedCheck> {
        let run = self.run(self.pinning.pins(), inherited.clone());
        (self.learned.latest).or_from_nothing(|learned| {
            let owned = |learned: &LearnedFacts, copied: &InferredCopies| {
                ownership.owned(run.check::<Gate::Schemes>(learned)?, &inherited, copied)
            };
            owned(learned, &InferredCopies::default()).or_else(|refused| {
                match self.unlearned_copies(&refused) {
                    Some(copied) => owned(&learned.knowing(refused.run.unreached.clone()), copied),
                    None => Err(refused),
                }
            })
        })
    }

    fn unlearned_copies<'r>(&self, refused: &'r RefusedCheck) -> Option<&'r InferredCopies> {
        let copied = &refused.run.inferred_copies;
        (self.inferred_copies.is_empty() && !copied.is_empty()).then_some(copied)
    }

    fn run(&self, pins: &FxHashMap<BindingId, Type>, inherited: InheritedRules) -> CheckRun<'_> {
        let rules = RunRules {
            changed_structs: self.blocked.clone(),
            inferred_copies: self.inferred_copies.clone(),
            pins: pins.clone(),
            inherited,
        };
        CheckRun::new(self.program, &self.graph, rules)
    }
}

#[cfg(test)]
mod tests {
    use super::{CheckRuns, CheckedProgram, ProgramChecker};
    use crate::core::BindingId;
    use crate::ownership::EnforcedOwnership;
    use crate::types::{InheritedRules, LearnedFacts, TypedSource};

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
            (use kernel field)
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

        const SHARED_FIELD_READ: &str = "
            (defstruct chip :code int)
            (defstruct badge :code int)
            (defn code-of (x) (:code x))
            (defn main () (println (code-of (->chip 1)) (code-of (->badge 2))))";

        const CHAIN_OF_SHARED_FIELD_READS: &str = "
            (defstruct chip :code int)
            (defstruct badge :code int)
            (defstruct collar :mark chip)
            (defstruct strap :mark chip)
            (defstruct cat :band collar)
            (defstruct dog :band collar)
            (defn code-of (x) (:code (:mark (:band x))))
            (defn main ()
              (println
                (code-of (->cat (->collar (->chip 1))))
                (code-of (->dog (->collar (->chip 2))))))";

        const SHARED_FIELD_BESIDE_A_PIN: &str = "
            (defstruct cat :name string)
            (defstruct dog :name string)
            (defn yell (x) (upper-case (:name x)))
            (defn larger (left right) (if (> left right) left right))
            (defn main ()
              (println (yell (->cat (str \"tom\"))) (yell (->dog (str \"rex\"))))
              (println (larger (the u16 2024) (the u16 2019))))";

        const SHARED_FIELD_BESIDE_A_PINNED_TYPE_TEXT: &str = "
            (defstruct cat :name string)
            (defstruct dog :name string)
            (defn yell (x) (upper-case (:name x)))
            (defn wrap (x) (println (infer x)) (some x))
            (defn main ()
              (println (yell (->cat (str \"tom\"))) (yell (->dog (str \"rex\"))))
              (prn (wrap 1)))";

        const READ_THAT_AN_IN_PLACE_CHANGE_TURNS_INTO_A_BORROW: &str = "
            (use kernel field)
            (def add-one! (rust \"std::ops::AddAssign::add_assign({0}, 1)\" (fn ((mut i64)) unit)))
            (defstruct point :across i64)
            (defstruct cat :at point)
            (defstruct dog :at point)
            (defn across-of (x) (:across (:at x)))
            (defn place (x) (:at x))
            (defn shift! (spot) (add-one! (field spot across)))
            (defn main ()
              (local spot (->point 5))
              (shift! spot)
              (println (:across spot))
              (println (:across (place (->cat (->point 1)))) (:across (place (->dog (->point 2)))))
              (println (across-of (->cat (->point 1))) (across-of (->dog (->point 2)))))";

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

        const OPEN_COLLECTION_PASSED_ONE_TYPE: &str = "
            (defn put-first! (items item) (set! (at items 0) item))
            (defn main ()
              (local years (vec 2024))
              (local days (vec 12))
              (put-first! (mut years) 2025)
              (put-first! (mut days) 13)
              (println (len years) (len days)))";

        const OPEN_COLLECTION_PASSED_ONLY_SEQUENCES: &str = "
            (defn put-first! (items item) (set! (at items 0) item))
            (defn main ()
              (local years (vec 2024))
              (local names (vec \"Ana\"))
              (put-first! (mut years) 2025)
              (put-first! (mut names) \"Leo\")
              (println (len years) (len names)))";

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
            CheckRuns::new(self.source.program(), LearnedFacts::default())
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

        fn rounds_of_the_unpinned_run(&self) -> usize {
            let (mut runs, first) = self.learned_runs();
            runs.finish(first).expect("the source checks");
            let unpinned = runs.unpinned_types(InheritedRules::default());
            unpinned.expect("the source checks").checking.rounds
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

        fn rounds_of_the_open_run(&self) -> usize {
            self.open_run(&mut self.runs()).program.checking.rounds
        }

        fn rounds_of_the_open_and_pin_runs(&self) -> [usize; 2] {
            let (mut runs, open) = self.learned_runs();
            let pinned = self.open_run(&mut runs);
            [open, pinned].map(|run| run.program.checking.rounds)
        }

        fn inferred_expressions_of_the_open_and_defaulting_runs(&self) -> [usize; 2] {
            let (mut runs, open) = self.learned_runs();
            let inherited = InheritedRules::after(&open.instantiations, &open.program);
            let defaulted = runs.attempt(inherited).expect("the source checks");
            [open, defaulted].map(|run| run.program.checking.inferred_expressions)
        }
    }

    #[test]
    fn a_run_after_the_open_run_repeats_no_round_for_a_shared_field() {
        let fixture = RunsFixture::new(RunsFixture::SHARED_FIELD_BESIDE_A_PIN);
        assert_eq!(fixture.rounds_of_the_open_and_pin_runs(), [2, 1]);
    }

    #[test]
    fn a_chain_of_shared_fields_adds_no_round_per_link() {
        let one_link = RunsFixture::new(RunsFixture::SHARED_FIELD_READ);
        let chain = RunsFixture::new(RunsFixture::CHAIN_OF_SHARED_FIELD_READS);
        assert_eq!(
            chain.rounds_of_the_open_run(),
            one_link.rounds_of_the_open_run()
        );
    }

    #[test]
    fn the_unpinned_run_repeats_no_round_for_a_shared_field() {
        let fixture = RunsFixture::new(RunsFixture::SHARED_FIELD_BESIDE_A_PINNED_TYPE_TEXT);
        assert_eq!(fixture.rounds_of_the_unpinned_run(), 1);
    }

    #[test]
    fn a_run_that_a_learned_read_fails_starts_again_from_nothing() {
        let source = RunsFixture::READ_THAT_AN_IN_PLACE_CHANGE_TURNS_INTO_A_BORROW;
        let borrowed =
            "(type place (where ((a (has :at (ref point)))) (fn ((ref a)) (ref point))))";
        let signatures = RunsFixture::new(source).checked_signatures();
        assert!(signatures.contains(borrowed));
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
    fn the_round_for_a_field_of_two_structs_adds_to_the_work_of_the_last_round() {
        let one_round = RunsFixture::new(RunsFixture::READ_OF_A_FIELD_OF_ONE_STRUCT);
        let two_rounds = RunsFixture::new(RunsFixture::READ_OF_A_FIELD_OF_TWO_STRUCTS);
        assert_eq!(
            two_rounds.inferred_expressions_of_the_open_run(),
            2 * one_round.inferred_expressions_of_the_open_run()
        );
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
    fn the_round_for_a_vector_base_adds_to_the_work_of_the_last_round() {
        let one_round = RunsFixture::new(RunsFixture::OPEN_COLLECTION_PASSED_ONE_TYPE);
        let two_rounds = RunsFixture::new(RunsFixture::OPEN_COLLECTION_PASSED_ONLY_SEQUENCES);
        assert_eq!(one_round.rounds_of_the_open_run(), 1);
        assert_eq!(two_rounds.rounds_of_the_open_run(), 2);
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
