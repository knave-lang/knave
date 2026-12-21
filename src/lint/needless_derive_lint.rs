use super::agreed_removals::{AgreedRemovals, ProgramRemovals};
use super::declared_derives::DeclaredDerives;
use super::derive_declaration::DeriveDeclaration;
use super::keyed_candidates::KeyedCandidates;
use super::linted_program::LintedProgram;
use super::needless_derive_trial::NeedlessDeriveTrial;
use super::problems::LintProblems;
use super::program_position::ProgramPosition;
use super::program_run::ProgramRun;
use super::removal::Removal;
use super::removal_search::RemovalSearch;
use crate::core::BindingId;
use crate::diagnostic::{Diagnostic, Diagnostics};
use crate::expand::Program;
use crate::project::LintLevel;

pub struct NeedlessDeriveLint<'r, Run: ProgramRun> {
    run: &'r mut Run,
}

impl<'r, Run: ProgramRun> NeedlessDeriveLint<'r, Run> {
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
        let agreed = AgreedRemovals::settle(self, programs, &keyed);
        let mut warnings = Diagnostics::default();
        for (linted, warned) in programs.iter().zip(agreed.warned_once()) {
            for form in warned.candidates {
                if warned.warned.contains(&form.target) {
                    warnings.push(Self::warning(linted.program, form));
                }
            }
        }
        warnings
    }

    fn keyed(&self, programs: &[LintedProgram<'_>]) -> Vec<KeyedCandidates<DeriveDeclaration>> {
        programs
            .iter()
            .map(|linted| {
                let candidates = DeclaredDerives::new(linted.program, linted.declared).candidates();
                KeyedCandidates::new(candidates, linted.program, &*self.run)
            })
            .collect()
    }

    fn warning(program: &Program, form: &DeriveDeclaration) -> Diagnostic {
        let name = program.bindings.get(form.target).name();
        LintProblems::needless_derive(name, form.span)
    }
}

impl<Run: ProgramRun> ProgramRemovals for NeedlessDeriveLint<'_, Run> {
    type Candidate = DeriveDeclaration;
    type Kept = ();

    fn removal(
        &mut self,
        _position: ProgramPosition,
        linted: &mut LintedProgram<'_>,
        tried: Vec<BindingId>,
    ) -> Removal<()> {
        if tried.is_empty() {
            return Removal::default();
        }
        let mut trial = NeedlessDeriveTrial::new(&mut *self.run, linted.program, linted.declared);
        RemovalSearch::new(&mut trial).jointly_removable(&tried)
    }
}

#[cfg(test)]
mod tests {
    use crate::lint::trial_lint_fixture::{Emission, ScriptedRun, TrialLintFixture};
    use crate::project::LintLevel;

    struct DeriveForms;

    impl DeriveForms {
        const REMOVABLE_FORMS: usize = 50;

        fn badge_listing(traits: &str) -> String {
            format!(
                "(defstruct badge :name string :level int)

(derive badge {traits})

(defn main () (println (:level (->badge :name (str \"ana\") :level 2))))
"
            )
        }

        fn removable(count: usize) -> String {
            let forms: String = (0..count)
                .map(|index| {
                    format!("(defstruct tag-{index} :label string)\n(derive tag-{index} clone partial-eq)\n")
                })
                .collect();
            let uses: String = (0..count)
                .map(|index| format!(" (println (:label (->tag-{index} :label (str \"t\"))))"))
                .collect();
            format!("{forms}\n(defn main (){uses})\n")
        }

        fn titles_and_checks(source: &str, level: Option<LintLevel>) -> (usize, usize) {
            let (titles, checks) = TrialLintFixture::expand(source)
                .derive_warning_titles_at(level, ScriptedRun::emitting(Emission::Unchanged));
            (titles.len(), checks)
        }

        fn warned(source: &str) -> (usize, usize) {
            Self::titles_and_checks(source, Some(LintLevel::Warn))
        }
    }

    #[test]
    fn a_form_that_inference_gives_warns_after_one_check() {
        let source = DeriveForms::badge_listing("clone partial-eq");
        let (titles, checks) = TrialLintFixture::expand(&source).derive_warning_titles_at(
            Some(LintLevel::Warn),
            ScriptedRun::emitting(Emission::Unchanged),
        );
        assert_eq!(titles, ["`badge` does not need its `derive` form"]);
        assert_eq!(checks, 1);
    }

    #[test]
    fn fifty_removable_forms_take_one_whole_program_check() {
        let source = DeriveForms::removable(DeriveForms::REMOVABLE_FORMS);
        assert_eq!(
            DeriveForms::warned(&source),
            (DeriveForms::REMOVABLE_FORMS, 1)
        );
    }

    #[test]
    fn a_form_listing_a_trait_inference_never_gives_runs_no_trial() {
        for traits in ["clone debug", "clone partial-eq partial-ord", "clone ord"] {
            let source = DeriveForms::badge_listing(traits);
            assert_eq!(DeriveForms::warned(&source), (0, 0), "{traits}");
        }
    }

    #[test]
    fn a_form_on_a_type_changed_in_place_runs_no_trial() {
        let source = "(defstruct counter :label string :count int)

(derive counter clone)

(defn bump! (counter) (set! (:count counter) (+ (:count counter) 1)))

(defn main () (let (tally (->counter :label (str \"visits\") :count 0)) (bump! tally) (println (:count tally))))
";
        assert_eq!(DeriveForms::warned(source), (0, 0));
    }

    #[test]
    fn a_form_on_a_copy_type_runs_no_trial() {
        let source = "(defstruct point :x int :y int)

(derive point clone copy)

(defn main () (println (:x (->point :x 1 :y 2))))
";
        assert_eq!(DeriveForms::warned(source), (0, 0));
    }

    #[test]
    fn an_allowed_level_runs_no_trial() {
        let source = DeriveForms::badge_listing("clone partial-eq");
        assert_eq!(
            DeriveForms::titles_and_checks(&source, Some(LintLevel::Allow)),
            (0, 0)
        );
    }

    #[test]
    fn a_form_whose_removal_fails_stays_silent() {
        let source = DeriveForms::badge_listing("clone partial-eq");
        let run = ScriptedRun::emitting(Emission::Unchanged).failing_check(1);
        let (titles, checks) =
            TrialLintFixture::expand(&source).derive_warning_titles_at(Some(LintLevel::Warn), run);
        assert_eq!((titles.len(), checks), (0, 1));
    }

    #[test]
    fn a_form_that_a_macro_wrote_runs_no_trial() {
        let source = "(defrule comparable ((name) (derive name clone partial-eq)))

(defstruct badge :name string :level int)

(comparable badge)

(defn main () (println (:level (->badge :name (str \"ana\") :level 2))))
";
        assert_eq!(DeriveForms::warned(source), (0, 0));
    }
}
