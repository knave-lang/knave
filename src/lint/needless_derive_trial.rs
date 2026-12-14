use super::declaration_edits::DeclarationEdits;
use super::declared_derives::DeclaredDerives;
use super::derived_traits::DerivedTraits;
use super::program_run::ProgramRun;
use super::removal_trial::{RemovalTrial, TrialVerdict};
use super::trial_face::TrialFace;
use super::trial_program::TrialProgram;
use crate::core::BindingId;
use crate::expand::Program;
use crate::types::{InferableDerives, TypedProgram};

pub struct NeedlessDeriveTrial<'r, Run: ProgramRun> {
    run: &'r mut Run,
    program: TrialProgram<'r>,
    declared: TrialFace<&'r TypedProgram>,
    inferable: InferableDerives,
}

impl<'r, Run: ProgramRun> NeedlessDeriveTrial<'r, Run> {
    pub fn new(run: &'r mut Run, program: &'r mut Program, declared: &'r TypedProgram) -> Self {
        let inferable = DeclaredDerives::new(program, declared).inferable();
        let program = TrialProgram::new(program);
        let declared = TrialFace::new(declared, program.definitions());
        Self {
            run,
            program,
            declared,
            inferable,
        }
    }

    fn keeps_the_face(&mut self, stripped: &mut TrialFace) -> bool {
        let definitions = self.program.definitions();
        self.declared
            .changed_signatures(stripped, definitions)
            .is_empty()
            && DeriveAttributes::removed_from(self.declared.rust(&*self.run))
                == DeriveAttributes::removed_from(stripped.rust(&*self.run))
    }
}

impl<Run: ProgramRun> RemovalTrial for NeedlessDeriveTrial<'_, Run> {
    type Kept = ();

    fn verdict(&mut self, removed: &[BindingId]) -> TrialVerdict<()> {
        let modules = DeclarationEdits::new(self.program.written()).without_derives(removed);
        let Ok(stripped) = self.program.checked_with(modules, &mut *self.run) else {
            return TrialVerdict::Rejected(Vec::new());
        };
        let changed = TraitChanges {
            declared: DerivedTraits::new(self.declared.typed()),
            stripped: DerivedTraits::new(&stripped),
            inferable: &self.inferable,
        }
        .changed_among(removed);
        if !changed.is_empty() {
            return TrialVerdict::Rejected(changed);
        }
        if self.keeps_the_face(&mut TrialFace::new(stripped, self.program.definitions())) {
            TrialVerdict::Kept(())
        } else {
            TrialVerdict::Rejected(Vec::new())
        }
    }
}

struct TraitChanges<'t> {
    declared: DerivedTraits<'t>,
    stripped: DerivedTraits<'t>,
    inferable: &'t InferableDerives,
}

impl TraitChanges<'_> {
    fn changed_among(&self, removed: &[BindingId]) -> Vec<BindingId> {
        removed
            .iter()
            .copied()
            .filter(|target| self.loses_a_trait(*target) || self.gains_a_seen_trait(*target))
            .collect()
    }

    fn loses_a_trait(&self, target: BindingId) -> bool {
        let kept = self.stripped.of(target);
        self.declared
            .of(target)
            .iter()
            .any(|given| !kept.contains(given))
    }

    fn gains_a_seen_trait(&self, target: BindingId) -> bool {
        let given = self.declared.of(target);
        self.stripped
            .of(target)
            .iter()
            .any(|gained| !given.contains(gained) && !self.inferable.adds_unseen(*gained))
    }
}

struct DeriveAttributes;

impl DeriveAttributes {
    const OPENING: &str = "#[derive(";

    fn removed_from(rust: &Option<String>) -> Option<String> {
        rust.as_ref().map(|code| {
            code.lines()
                .filter(|line| !line.trim_start().starts_with(Self::OPENING))
                .collect::<Vec<_>>()
                .join("\n")
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::lint::trial_lint_fixture::{Emission, ScriptedRun, TrialLintFixture};

    struct BadgeForm;

    impl BadgeForm {
        fn listing(traits: &str) -> TrialLintFixture {
            TrialLintFixture::expand(&format!(
                "(defstruct badge :name string :level int)

(derive badge {traits})

(defn main () (println (= (->badge :name (str \"ana\") :level 2) (->badge :name (str \"bo\") :level 3))))
"
            ))
        }

        fn rejection(traits: &str, emission: Emission) -> Option<Vec<String>> {
            Self::listing(traits).derive_trial_rejection(ScriptedRun::emitting(emission))
        }
    }

    #[test]
    fn a_removal_that_keeps_every_trait_and_the_rust_is_kept() {
        assert_eq!(
            BadgeForm::rejection("clone partial-eq", Emission::Unchanged),
            None
        );
    }

    #[test]
    fn a_removal_whose_rust_differs_only_in_derive_lines_is_kept() {
        assert_eq!(
            BadgeForm::rejection("clone partial-eq", Emission::DeriveLinesDifferEachTime),
            None
        );
    }

    #[test]
    fn a_removal_whose_rust_differs_blames_no_form() {
        assert_eq!(
            BadgeForm::rejection("clone partial-eq", Emission::DifferentEachTime),
            Some(Vec::new())
        );
    }

    #[test]
    fn a_removal_that_loses_a_listed_trait_blames_its_form() {
        assert_eq!(
            BadgeForm::rejection("clone partial-eq debug", Emission::Unchanged),
            Some(vec![String::from("badge")])
        );
    }

    #[test]
    fn a_removal_that_adds_clone_blames_its_form() {
        assert_eq!(
            BadgeForm::rejection("partial-eq", Emission::Unchanged),
            Some(vec![String::from("badge")])
        );
    }

    #[test]
    fn a_removal_that_fails_to_check_blames_no_form() {
        let run = ScriptedRun::emitting(Emission::Unchanged).failing_check(1);
        let rejection = BadgeForm::listing("clone partial-eq").derive_trial_rejection(run);
        assert_eq!(rejection, Some(Vec::new()));
    }
}
