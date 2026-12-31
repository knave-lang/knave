mod edited_program;
mod given_edits;
mod trial_run;

pub(super) use edited_program::{AnnotatedCopies, EditedProgram};
use given_edits::GivenEdits;
use trial_run::TrialRun;

use crate::diagnostic::{Diagnostic, Diagnostics, ProposedEdit, TrialFactsAccess};

pub(super) struct EditTrials<'d, Edited> {
    found: &'d Diagnostics,
    program: Edited,
    alone: Vec<(&'d ProposedEdit, TrialRun)>,
    given: GivenEdits<'d>,
}

impl<'d, Edited: EditedProgram> EditTrials<'d, Edited> {
    pub(super) fn new(found: &'d Diagnostics, program: Edited) -> Self {
        Self {
            found,
            program,
            alone: Vec::new(),
            given: GivenEdits::none(found),
        }
    }

    pub(super) fn advised(mut self) -> Diagnostics {
        let (at_their_parameter, elsewhere): (Vec<_>, Vec<_>) = (self.found.into_iter())
            .partition(|error| TrialFactsAccess::of(error).edits().are_at_their_parameter());
        for error in at_their_parameter.into_iter().chain(elsewhere) {
            self.try_edits_of(error);
        }
        (self.found.into_iter())
            .filter_map(|error| self.given.advised(error))
            .collect()
    }

    fn try_edits_of(&mut self, error: &'d Diagnostic) {
        if self.given.fix(error) {
            return;
        }
        let further = (TrialFactsAccess::of(error).edits().iter())
            .find_map(|edit| self.with_further(edit, error));
        if let Some(given) = further {
            self.given = given;
        }
    }

    fn with_further(
        &mut self,
        edit: &'d ProposedEdit,
        error: &'d Diagnostic,
    ) -> Option<GivenEdits<'d>> {
        let is_open = !self.given.write_a_parameter_of(edit) && self.program.takes_as_text(edit);
        if !is_open || !self.alone(edit).fixes(error) {
            return None;
        }
        let edits: Vec<_> = self.given.edits().chain([edit]).collect();
        let run = self.together(&edits);
        let keeps_each_fix = (self.found.into_iter())
            .filter(|known| self.given.settle(known))
            .chain([error])
            .all(|fixed| run.fixes(fixed));
        keeps_each_fix.then(|| self.given.followed_by((edit, error), run))
    }

    fn together(&mut self, edits: &[&'d ProposedEdit]) -> TrialRun {
        match edits {
            [edit] => self.alone(edit).clone(),
            _ => TrialRun::of(self.program.errors_with(edits), self.found),
        }
    }

    fn alone(&mut self, edit: &'d ProposedEdit) -> &TrialRun {
        let known = (self.alone.iter()).position(|(tried, _)| tried.is_the_edit_of(edit));
        let position = known.unwrap_or_else(|| {
            let run = TrialRun::of(self.program.errors_with(&[edit]), self.found);
            self.alone.push((edit, run));
            self.alone.len() - 1
        });
        &self.alone[position].1
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::{EditTrials, EditedProgram};
    use crate::core::{BindingId, TypeExpr, TypeExprKind};
    use crate::diagnostic::{
        Diagnostic, DiagnosticCode, Diagnostics, Help, Label, ProposedEdit, ProposedEdits,
        Severity, TrialFacts, TrialFactsAccess,
    };
    use crate::source::{SourceId, Span};

    struct TrialsFixture {
        found: Diagnostics,
        left_after: Vec<(Vec<&'static str>, Diagnostics)>,
        checked: RefCell<Vec<Vec<String>>>,
    }

    impl EditedProgram for &TrialsFixture {
        fn takes_as_text(&self, edit: &ProposedEdit) -> bool {
            edit.help.message() != TrialsFixture::OF_A_MACRO
        }

        fn errors_with(&self, edits: &[&ProposedEdit]) -> Diagnostics {
            self.check(edits)
        }
    }

    impl TrialsFixture {
        const READ: &str = "borrow what `once` reads";
        const CHANGED: &str = "borrow what `once` changes";
        const OTHER: &str = "borrow what `twice` reads";
        const LAST: &str = "borrow what `thrice` reads";
        const OF_A_MACRO: &str = "borrow what a macro names";
        const OWN: &str = "clone the value";
        const LENDER: BindingId = BindingId::from_index(7);
        const OTHER_FUNCTION: BindingId = BindingId::from_index(8);
        const ONCE: u32 = 1;
        const TWICE: u32 = 2;
        const THRICE: u32 = 3;
        const FIRST: usize = 10;
        const SECOND: usize = 20;
        const THIRD: usize = 25;
        const NEW: usize = 30;

        fn of(found: impl IntoIterator<Item = Diagnostic>) -> Self {
            Self {
                found: found.into_iter().collect(),
                left_after: Vec::new(),
                checked: RefCell::default(),
            }
        }

        fn leaving<const EDITS: usize, const LEFT: usize>(
            mut self,
            edits: [&'static str; EDITS],
            left: [usize; LEFT],
        ) -> Self {
            let left = left.into_iter().map(Self::error).collect();
            self.left_after.push((edits.to_vec(), left));
            self
        }

        fn error(place: usize) -> Diagnostic {
            let span = Span::new(SourceId::new(0), place..place + 1);
            Diagnostic::error(
                DiagnosticCode::USE_AFTER_MOVE,
                "moved",
                Label::new(span, "here"),
            )
            .with_help(Self::OWN)
        }

        fn at_the_parameter<const EDITS: usize>(
            place: usize,
            edits: [(&str, u32); EDITS],
        ) -> Diagnostic {
            let edits = ProposedEdits::at_their_parameter(Self::edits(edits));
            TrialFactsAccess::recorded_on(Self::error(place), TrialFacts::new(edits, Vec::new()))
        }

        fn elsewhere<const EDITS: usize>(place: usize, edits: [(&str, u32); EDITS]) -> Diagnostic {
            let edits = ProposedEdits::elsewhere(Self::edits(edits));
            TrialFactsAccess::recorded_on(Self::error(place), TrialFacts::new(edits, Vec::new()))
        }

        fn given_to(function: BindingId, place: usize) -> Diagnostic {
            let facts = TrialFacts::new(ProposedEdits::default(), vec![function]);
            TrialFactsAccess::recorded_on(Self::error(place), facts)
        }

        fn edits<const EDITS: usize>(edits: [(&str, u32); EDITS]) -> Vec<ProposedEdit> {
            let span = Span::new(SourceId::new(0), 0..1);
            (edits.into_iter())
                .map(|(help, parameter)| ProposedEdit {
                    help: Help::new(help.to_owned()),
                    function: Self::LENDER,
                    types: vec![(
                        BindingId::from_index(parameter),
                        TypeExpr::new(TypeExprKind::Hole, span),
                    )],
                })
                .collect()
        }

        fn check(&self, edits: &[&ProposedEdit]) -> Diagnostics {
            let helps: Vec<&str> = edits.iter().map(|edit| edit.help.message()).collect();
            (self.checked.borrow_mut()).push(helps.iter().map(|help| (*help).to_owned()).collect());
            let left = self.left_after.iter().find(|(tried, _)| *tried == helps);
            left.unwrap_or_else(|| panic!("no result is written for {helps:?}"))
                .1
                .clone()
        }

        fn advice(&self) -> Vec<(usize, String)> {
            let advised = EditTrials::new(&self.found, self).advised();
            (advised.in_source_order().into_iter())
                .map(|error| {
                    let help = error.helps()[0].message().to_owned();
                    (error.primary().span().range().start, help)
                })
                .collect()
        }

        fn helps<const ERRORS: usize>(errors: [(usize, &str); ERRORS]) -> Vec<(usize, String)> {
            (errors.into_iter())
                .map(|(place, help)| (place, help.to_owned()))
                .collect()
        }

        fn of_two_parameters() -> Self {
            Self::of([
                Self::at_the_parameter(Self::FIRST, [(Self::READ, Self::ONCE)]),
                Self::at_the_parameter(Self::SECOND, [(Self::OTHER, Self::TWICE)]),
            ])
            .leaving([Self::READ], [Self::SECOND])
            .leaving([Self::OTHER], [Self::FIRST])
        }
    }

    type Fixture = TrialsFixture;

    #[test]
    fn an_edit_that_leaves_no_error_becomes_the_help() {
        let edits = [(Fixture::READ, Fixture::ONCE)];
        let trials = Fixture::of([Fixture::at_the_parameter(Fixture::FIRST, edits)])
            .leaving([Fixture::READ], []);
        assert_eq!(
            trials.advice(),
            Fixture::helps([(Fixture::FIRST, Fixture::READ)])
        );
    }

    #[test]
    fn an_edit_that_adds_an_error_gives_way_to_the_next_one() {
        let edits = [
            (Fixture::READ, Fixture::ONCE),
            (Fixture::CHANGED, Fixture::ONCE),
        ];
        let trials = Fixture::of([Fixture::at_the_parameter(Fixture::FIRST, edits)])
            .leaving([Fixture::READ], [Fixture::NEW])
            .leaving([Fixture::CHANGED], []);
        assert_eq!(
            trials.advice(),
            Fixture::helps([(Fixture::FIRST, Fixture::CHANGED)])
        );
    }

    #[test]
    fn an_error_that_its_edit_leaves_keeps_its_own_help() {
        let edits = [(Fixture::READ, Fixture::ONCE)];
        let trials = Fixture::of([Fixture::at_the_parameter(Fixture::FIRST, edits)])
            .leaving([Fixture::READ], [Fixture::FIRST]);
        assert_eq!(
            trials.advice(),
            Fixture::helps([(Fixture::FIRST, Fixture::OWN)])
        );
    }

    #[test]
    fn a_warning_that_an_edit_leaves_is_no_new_error() {
        let edits = [(Fixture::READ, Fixture::ONCE)];
        let mut trials = Fixture::of([Fixture::at_the_parameter(Fixture::FIRST, edits)]);
        let warning = Fixture::error(Fixture::NEW).into_severity(Severity::Warning);
        (trials.left_after).push((vec![Fixture::READ], warning.into()));
        assert_eq!(
            trials.advice(),
            Fixture::helps([(Fixture::FIRST, Fixture::READ)])
        );
    }

    #[test]
    fn one_error_at_the_parameter_reports_an_edit_that_fixes_two() {
        let edits = [(Fixture::READ, Fixture::ONCE)];
        let trials = Fixture::of([
            Fixture::elsewhere(Fixture::FIRST, edits),
            Fixture::at_the_parameter(Fixture::SECOND, edits),
        ])
        .leaving([Fixture::READ], []);
        assert_eq!(
            trials.advice(),
            Fixture::helps([(Fixture::SECOND, Fixture::READ)])
        );
        assert_eq!(trials.checked.borrow().len(), 1);
    }

    #[test]
    fn an_error_that_a_given_edit_leaves_stays_with_its_own_help() {
        let edits = [(Fixture::READ, Fixture::ONCE)];
        let trials = Fixture::of([
            Fixture::at_the_parameter(Fixture::FIRST, edits),
            Fixture::elsewhere(Fixture::SECOND, edits),
        ])
        .leaving([Fixture::READ], [Fixture::SECOND]);
        assert_eq!(
            trials.advice(),
            Fixture::helps([
                (Fixture::FIRST, Fixture::READ),
                (Fixture::SECOND, Fixture::OWN)
            ])
        );
    }

    #[test]
    fn a_further_edit_is_given_when_both_check_together() {
        let trials = Fixture::of_two_parameters().leaving([Fixture::READ, Fixture::OTHER], []);
        assert_eq!(
            trials.advice(),
            Fixture::helps([
                (Fixture::FIRST, Fixture::READ),
                (Fixture::SECOND, Fixture::OTHER)
            ])
        );
    }

    #[test]
    fn a_further_edit_that_adds_an_error_beside_the_given_one_is_not_given() {
        let trials =
            Fixture::of_two_parameters().leaving([Fixture::READ, Fixture::OTHER], [Fixture::NEW]);
        assert_eq!(
            trials.advice(),
            Fixture::helps([
                (Fixture::FIRST, Fixture::READ),
                (Fixture::SECOND, Fixture::OWN)
            ])
        );
    }

    #[test]
    fn an_edit_is_checked_without_the_ones_that_were_not_given() {
        let trials = Fixture::of([
            Fixture::at_the_parameter(Fixture::FIRST, [(Fixture::READ, Fixture::ONCE)]),
            Fixture::at_the_parameter(Fixture::SECOND, [(Fixture::OTHER, Fixture::TWICE)]),
            Fixture::at_the_parameter(Fixture::THIRD, [(Fixture::LAST, Fixture::THRICE)]),
        ])
        .leaving([Fixture::READ], [Fixture::SECOND, Fixture::THIRD])
        .leaving([Fixture::OTHER], [Fixture::FIRST, Fixture::THIRD])
        .leaving([Fixture::LAST], [Fixture::FIRST, Fixture::SECOND])
        .leaving([Fixture::READ, Fixture::OTHER], [Fixture::NEW])
        .leaving([Fixture::READ, Fixture::LAST], [Fixture::SECOND]);
        assert_eq!(
            trials.advice(),
            Fixture::helps([
                (Fixture::FIRST, Fixture::READ),
                (Fixture::SECOND, Fixture::OWN),
                (Fixture::THIRD, Fixture::LAST)
            ])
        );
    }

    #[test]
    fn a_further_edit_that_brings_back_a_fixed_error_is_not_given() {
        let trials =
            Fixture::of_two_parameters().leaving([Fixture::READ, Fixture::OTHER], [Fixture::FIRST]);
        assert_eq!(
            trials.advice(),
            Fixture::helps([
                (Fixture::FIRST, Fixture::READ),
                (Fixture::SECOND, Fixture::OWN)
            ])
        );
    }

    #[test]
    fn a_further_edit_that_leaves_its_own_error_beside_the_given_one_is_not_given() {
        let trials = Fixture::of_two_parameters()
            .leaving([Fixture::READ, Fixture::OTHER], [Fixture::SECOND]);
        assert_eq!(
            trials.advice(),
            Fixture::helps([
                (Fixture::FIRST, Fixture::READ),
                (Fixture::SECOND, Fixture::OWN)
            ])
        );
    }

    #[test]
    fn a_further_edit_that_brings_back_an_error_not_yet_tried_is_not_given() {
        let read = [(Fixture::READ, Fixture::ONCE)];
        let trials = Fixture::of([
            Fixture::at_the_parameter(Fixture::FIRST, read),
            Fixture::at_the_parameter(Fixture::SECOND, [(Fixture::OTHER, Fixture::TWICE)]),
            Fixture::elsewhere(Fixture::THIRD, read),
        ])
        .leaving([Fixture::READ], [Fixture::SECOND])
        .leaving([Fixture::OTHER], [Fixture::FIRST, Fixture::THIRD])
        .leaving([Fixture::READ, Fixture::OTHER], [Fixture::THIRD]);
        assert_eq!(
            trials.advice(),
            Fixture::helps([
                (Fixture::FIRST, Fixture::READ),
                (Fixture::SECOND, Fixture::OWN)
            ])
        );
    }

    #[test]
    fn an_edit_that_fixes_its_error_only_beside_a_given_one_is_not_given() {
        let trials = Fixture::of([
            Fixture::at_the_parameter(Fixture::FIRST, [(Fixture::READ, Fixture::ONCE)]),
            Fixture::at_the_parameter(Fixture::SECOND, [(Fixture::OTHER, Fixture::TWICE)]),
        ])
        .leaving([Fixture::READ], [Fixture::SECOND])
        .leaving([Fixture::OTHER], [Fixture::FIRST, Fixture::SECOND])
        .leaving([Fixture::READ, Fixture::OTHER], []);
        assert_eq!(
            trials.advice(),
            Fixture::helps([
                (Fixture::FIRST, Fixture::READ),
                (Fixture::SECOND, Fixture::OWN)
            ])
        );
    }

    #[test]
    fn an_error_that_only_two_given_edits_together_fix_is_left_out() {
        let read = [(Fixture::READ, Fixture::ONCE)];
        let trials = Fixture::of([
            Fixture::at_the_parameter(Fixture::FIRST, read),
            Fixture::at_the_parameter(Fixture::SECOND, [(Fixture::OTHER, Fixture::TWICE)]),
            Fixture::elsewhere(Fixture::THIRD, read),
        ])
        .leaving([Fixture::READ], [Fixture::SECOND, Fixture::THIRD])
        .leaving([Fixture::OTHER], [Fixture::FIRST, Fixture::THIRD])
        .leaving([Fixture::READ, Fixture::OTHER], []);
        assert_eq!(
            trials.advice(),
            Fixture::helps([
                (Fixture::FIRST, Fixture::READ),
                (Fixture::SECOND, Fixture::OTHER)
            ])
        );
    }

    #[test]
    fn another_edit_of_a_written_parameter_is_not_tried() {
        let trials = Fixture::of([
            Fixture::at_the_parameter(Fixture::FIRST, [(Fixture::READ, Fixture::ONCE)]),
            Fixture::at_the_parameter(Fixture::SECOND, [(Fixture::CHANGED, Fixture::ONCE)]),
        ])
        .leaving([Fixture::READ], [Fixture::SECOND]);
        assert_eq!(
            trials.advice(),
            Fixture::helps([
                (Fixture::FIRST, Fixture::READ),
                (Fixture::SECOND, Fixture::OWN)
            ])
        );
    }

    #[test]
    fn an_error_that_a_given_edit_fixes_is_left_out_whatever_it_proposed() {
        let trials = Fixture::of([
            Fixture::at_the_parameter(Fixture::FIRST, [(Fixture::READ, Fixture::ONCE)]),
            Fixture::at_the_parameter(Fixture::SECOND, [(Fixture::OTHER, Fixture::TWICE)]),
        ])
        .leaving([Fixture::READ], []);
        assert_eq!(
            trials.advice(),
            Fixture::helps([(Fixture::FIRST, Fixture::READ)])
        );
        assert_eq!(trials.checked.borrow().len(), 1);
    }

    #[test]
    fn an_error_tried_before_the_edit_that_fixes_it_is_left_out() {
        let trials = Fixture::of([
            Fixture::at_the_parameter(Fixture::FIRST, [(Fixture::READ, Fixture::ONCE)]),
            Fixture::at_the_parameter(Fixture::SECOND, [(Fixture::OTHER, Fixture::TWICE)]),
        ])
        .leaving([Fixture::READ], [Fixture::FIRST])
        .leaving([Fixture::OTHER], []);
        assert_eq!(
            trials.advice(),
            Fixture::helps([(Fixture::SECOND, Fixture::OTHER)])
        );
    }

    #[test]
    fn a_value_given_to_the_function_of_an_edit_that_fixes_it_is_left_out() {
        let trials = Fixture::of([
            Fixture::at_the_parameter(Fixture::FIRST, [(Fixture::READ, Fixture::ONCE)]),
            Fixture::given_to(Fixture::LENDER, Fixture::SECOND),
            Fixture::given_to(Fixture::OTHER_FUNCTION, Fixture::THIRD),
        ])
        .leaving([Fixture::READ], []);
        assert_eq!(
            trials.advice(),
            Fixture::helps([
                (Fixture::FIRST, Fixture::READ),
                (Fixture::THIRD, Fixture::OWN)
            ])
        );
    }

    #[test]
    fn a_value_given_to_a_function_whose_edit_leaves_its_error_stays_reported() {
        let trials = Fixture::of([
            Fixture::at_the_parameter(Fixture::FIRST, [(Fixture::READ, Fixture::ONCE)]),
            Fixture::given_to(Fixture::LENDER, Fixture::SECOND),
        ])
        .leaving([Fixture::READ], [Fixture::SECOND]);
        assert_eq!(
            trials.advice(),
            Fixture::helps([
                (Fixture::FIRST, Fixture::READ),
                (Fixture::SECOND, Fixture::OWN)
            ])
        );
    }

    #[test]
    fn an_error_of_another_cause_that_goes_with_an_edit_stays_reported() {
        let trials = Fixture::of([
            Fixture::at_the_parameter(Fixture::FIRST, [(Fixture::READ, Fixture::ONCE)]),
            Fixture::error(Fixture::SECOND),
        ])
        .leaving([Fixture::READ], []);
        assert_eq!(
            trials.advice(),
            Fixture::helps([
                (Fixture::FIRST, Fixture::READ),
                (Fixture::SECOND, Fixture::OWN)
            ])
        );
    }

    #[test]
    fn an_edit_that_the_text_does_not_take_is_not_tried() {
        let edits = [(Fixture::OF_A_MACRO, Fixture::ONCE)];
        let trials = Fixture::of([Fixture::at_the_parameter(Fixture::FIRST, edits)]);
        assert_eq!(
            trials.advice(),
            Fixture::helps([(Fixture::FIRST, Fixture::OWN)])
        );
        assert!(trials.checked.borrow().is_empty());
    }
}
