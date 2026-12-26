use super::agreed_removals::{AgreedRemovals, ProgramRemovals};
use super::declared_functions::DeclaredFunctions;
use super::function_declaration::FunctionDeclaration;
use super::keyed_candidates::KeyedCandidates;
use super::linted_program::LintedProgram;
use super::module_alone_search::ModuleAloneSearch;
use super::needless_type_trial::{ByValueRewrites, NeedlessTypeTrial};
use super::needless_type_warnings::NeedlessTypeWarnings;
use super::probed_refusals::ProbedRefusals;
use super::program_position::ProgramPosition;
use super::program_run::ProgramRun;
use super::removal::Removal;
use super::removal_search::RemovalSearch;
use crate::core::BindingId;
use crate::diagnostic::Diagnostics;
use crate::expand::Program;
use crate::project::LintLevel;
use crate::types::TypedProgram;

pub struct NeedlessTypeLint<'r, Run: ProgramRun> {
    run: &'r mut Run,
}

impl<'r, Run: ProgramRun> NeedlessTypeLint<'r, Run> {
    pub fn new(run: &'r mut Run) -> Self {
        Self { run }
    }

    pub fn warnings(
        &mut self,
        level: Option<LintLevel>,
        programs: &mut [LintedProgram<'_>],
    ) -> Diagnostics {
        if level == Some(LintLevel::Allow) {
            return Diagnostics::default();
        }
        let keyed = self.keyed(programs);
        let keyed = ProbedRefusals::of(&*self.run, programs, &keyed).left_out_of(keyed);
        let agreed = AgreedRemovals::settle(self, programs, &keyed);
        let mut warnings = Diagnostics::default();
        for (linted, warned) in programs.iter().zip(agreed.warned_once()) {
            let by_value = warned.kept.unwrap_or_default();
            warnings.extend(
                NeedlessTypeWarnings::new(linted.program).of(&warned.candidates, &by_value),
            );
        }
        warnings
    }

    fn keyed(&self, programs: &[LintedProgram<'_>]) -> Vec<KeyedCandidates<FunctionDeclaration>> {
        programs
            .iter()
            .map(|linted| {
                let candidates = DeclaredFunctions::new(linted.program).candidates();
                KeyedCandidates::new(candidates, linted.program, &*self.run)
            })
            .collect()
    }

    fn program_search(
        &mut self,
        program: &mut Program,
        declared: &TypedProgram,
        tried: &[BindingId],
    ) -> Removal<ByValueRewrites> {
        if tried.is_empty() {
            return Removal::default();
        }
        let mut trial = NeedlessTypeTrial::new(&mut *self.run, program, declared);
        RemovalSearch::new(&mut trial).jointly_removable(tried)
    }

    fn accepted_by_modules(
        &mut self,
        position: ProgramPosition,
        program: &Program,
        removable: &[BindingId],
    ) -> Vec<BindingId> {
        let declared = DeclaredFunctions::new(program);
        let mut refused = Vec::new();
        for library in declared.library_declarations(removable) {
            let accepted =
                ModuleAloneSearch::new(&mut *self.run, position).removable_names(&library);
            let refused_names: Vec<String> = library
                .names
                .into_iter()
                .filter(|name| !accepted.contains(name))
                .collect();
            refused.extend(
                declared
                    .named_in(&library.module, &refused_names)
                    .iter()
                    .map(|declaration| declaration.function),
            );
        }
        removable
            .iter()
            .copied()
            .filter(|function| !refused.contains(function))
            .collect()
    }
}

impl<Run: ProgramRun> ProgramRemovals for NeedlessTypeLint<'_, Run> {
    type Candidate = FunctionDeclaration;
    type Kept = ByValueRewrites;

    fn removal(
        &mut self,
        position: ProgramPosition,
        linted: &mut LintedProgram<'_>,
        mut tried: Vec<BindingId>,
    ) -> Removal<ByValueRewrites> {
        loop {
            let removal = self.program_search(linted.program, linted.declared, &tried);
            let accepted = self.accepted_by_modules(position, linted.program, &removal.removable);
            if accepted.len() == removal.removable.len() {
                return removal;
            }
            tried = accepted;
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::lint::declaration_need::DeclarationNeed;
    use crate::lint::trial_lint_fixture::{Emission, ScriptedRun, TrialLintFixture};
    use crate::project::LintLevel;

    const TWICE: &str = "(type twice (fn (int) int))

(defn twice (x) (* 2 x))

(defn main () (println (twice 4)))
";

    const TWICE_AND_READ: &str = "(type twice (fn (int) int))

(defn twice (x) (* 2 x))

(type read-0 (fn (int) int))

(defn read-0 (x) (* 3 x))

(defn main () (println (read-0 (twice 4))))
";

    const DISTANCE: &str = "(defstruct point :x int :y int)

(type distance (fn ((ref point) (ref point)) int))

(defn distance (from to) (+ (- (:x to) (:x from)) (- (:y to) (:y from))))

(defn main () (println (distance (->point :x 1 :y 2) (->point :x 4 :y 6))))
";

    const FIRST_WORD: &str = "(type first-word (where ('a) (fn ((ref 'a str)) (ref 'a str))))

(defn first-word (text) text)

(defn main () (println (first-word \"knave\")))
";

    const LABEL_SIZE: &str = "(type label-size (fn ((own str)) int))

(defn label-size (label) (len label))

(defn main () (println (label-size (str \"pear\"))))
";

    #[test]
    fn a_declaration_that_inference_gives_warns() {
        let titles = TrialLintFixture::expand(TWICE)
            .type_warning_titles(ScriptedRun::emitting(Emission::Unchanged));
        assert_eq!(titles, ["`twice` does not need its `type` declaration"]);
    }

    #[test]
    fn an_allowed_level_runs_no_trial() {
        let (titles, checks) = TrialLintFixture::expand(TWICE).type_warning_titles_at(
            Some(LintLevel::Allow),
            ScriptedRun::emitting(Emission::Unchanged),
        );
        assert_eq!((titles.len(), checks), (0, 0));
    }

    #[test]
    fn a_denied_level_runs_the_trials() {
        let (titles, checks) = TrialLintFixture::expand(TWICE).type_warning_titles_at(
            Some(LintLevel::Deny),
            ScriptedRun::emitting(Emission::Unchanged),
        );
        assert_eq!((titles.len(), checks), (1, 1));
    }

    macro_rules! scaled_library {
        () => {
            "(type scale (fn (int) int))

(defn scale (n) (* n 3))

(type triple (fn (int) int))

(defn triple (n) (scale n))
"
        };
    }

    const SCALED_ENTRY: &str = concat!(
        scaled_library!(),
        "
(defn serve () (triple 2))

(defn main () (println (serve)))
"
    );

    const SCALED_TESTS: &str = concat!(
        scaled_library!(),
        "
(defn test-triple () (triple 2))

(defn main () (println (test-triple)))
"
    );

    #[test]
    fn a_declaration_needed_only_while_a_refused_partner_is_removed_warns() {
        let run = ScriptedRun::emitting(Emission::Unchanged)
            .failing_without(DeclarationNeed::of(&["scale"], "serve"))
            .failing_without(DeclarationNeed::of(&["scale", "triple"], "test-triple"));
        let (titles, checks) = TrialLintFixture::expand(SCALED_ENTRY)
            .type_warning_titles_in_two_programs(SCALED_TESTS, run);
        assert_eq!(titles, ["`triple` does not need its `type` declaration"]);
        assert_eq!(checks, 4);
    }

    #[test]
    fn a_key_that_a_later_program_refuses_starts_another_round() {
        let run = ScriptedRun::emitting(Emission::Unchanged)
            .failing_without(DeclarationNeed::of(&["scale"], "test-triple"));
        let (titles, checks) = TrialLintFixture::expand(SCALED_ENTRY)
            .type_warning_titles_in_two_programs(SCALED_TESTS, run);
        assert_eq!(titles, ["`triple` does not need its `type` declaration"]);
        assert_eq!(checks, 6);
    }

    #[test]
    fn a_declaration_that_writes_a_lifetime_runs_no_trial() {
        let (titles, checks) = TrialLintFixture::expand(FIRST_WORD).type_warning_titles_at(
            Some(LintLevel::Warn),
            ScriptedRun::emitting(Emission::Unchanged),
        );
        assert_eq!((titles.len(), checks), (0, 0));
    }

    #[test]
    fn a_declaration_that_two_programs_hold_warns_once() {
        let (titles, checks) = TrialLintFixture::expand(TWICE)
            .type_warning_titles_in_two_programs(TWICE, ScriptedRun::emitting(Emission::Unchanged));
        assert_eq!(titles, ["`twice` does not need its `type` declaration"]);
        assert_eq!(checks, 2);
    }

    #[test]
    fn a_declaration_that_the_first_program_refuses_gets_no_trial_in_the_second() {
        let first_program_trial = 1;
        let run = ScriptedRun::emitting(Emission::Unchanged).failing_check(first_program_trial);
        let (titles, checks) =
            TrialLintFixture::expand(TWICE).type_warning_titles_in_two_programs(TWICE, run);
        assert_eq!((titles.len(), checks), (0, 1));
    }

    #[test]
    fn a_declaration_that_the_first_program_accepts_is_tried_in_the_second() {
        let second_program_trial = 2;
        let run = ScriptedRun::emitting(Emission::Unchanged).failing_check(second_program_trial);
        let (titles, checks) =
            TrialLintFixture::expand(TWICE).type_warning_titles_in_two_programs(TWICE, run);
        assert_eq!((titles.len(), checks), (0, 2));
    }

    #[test]
    fn declarations_whose_bodies_fail_alone_run_no_trial() {
        let (titles, checks) = TrialLintFixture::failing_alone(20)
            .type_warning_titles_at(None, ScriptedRun::emitting(Emission::Unchanged));
        assert_eq!((titles.len(), checks), (0, 0));
    }

    #[test]
    fn a_declaration_whose_body_fails_alone_in_one_program_gets_no_trial_in_the_other() {
        let run = ScriptedRun::emitting(Emission::Unchanged);
        let (titles, checks) = TrialLintFixture::failing_alone(1)
            .type_warning_titles_in_two_programs(TWICE_AND_READ, run);
        assert_eq!(titles, ["`twice` does not need its `type` declaration"]);
        assert_eq!(checks, 1);
    }

    #[test]
    fn a_declaration_whose_removal_changes_only_the_rust_stays_silent() {
        let titles = TrialLintFixture::expand(TWICE)
            .type_warning_titles(ScriptedRun::emitting(Emission::DifferentEachTime));
        assert!(titles.is_empty(), "{titles:?}");
    }

    #[test]
    fn a_declaration_whose_removal_turns_owned_text_into_a_view_stays_silent() {
        let titles = TrialLintFixture::expand(LABEL_SIZE)
            .type_warning_titles(ScriptedRun::emitting(Emission::Unchanged));
        assert!(titles.is_empty(), "{titles:?}");
    }

    #[test]
    fn a_by_value_declaration_warns_when_its_rewrite_checks() {
        let titles = TrialLintFixture::expand(DISTANCE)
            .type_warning_titles(ScriptedRun::emitting(Emission::Unchanged));
        assert_eq!(titles, ["`distance` does not need its `type` declaration"]);
    }

    #[test]
    fn a_by_value_declaration_stays_when_its_rewrite_does_not_check() {
        let stripped_then_rewritten = 2;
        let run = ScriptedRun::emitting(Emission::Unchanged).failing_check(stripped_then_rewritten);
        let titles = TrialLintFixture::expand(DISTANCE).type_warning_titles(run);
        assert!(titles.is_empty(), "{titles:?}");
    }

    #[test]
    fn an_exported_declaration_stays_silent_when_its_module_does_not_expand_alone() {
        let titles = TrialLintFixture::expand_needless_type_fixture("exported_warns")
            .type_warning_titles(ScriptedRun::emitting(Emission::Unchanged));
        assert!(titles.is_empty(), "{titles:?}");
    }
}
