mod trial_run;

use trial_run::TrialRun;

use crate::diagnostic::{Diagnostic, Diagnostics, EditProposal, HelpReplacement, ProposedEdit};

pub(super) struct EditTrials<'d, Check> {
    found: &'d Diagnostics,
    check: Check,
    alone: Vec<(&'d ProposedEdit, TrialRun)>,
    given: GivenEdits<'d>,
}

struct GivenEdits<'d> {
    edits: Vec<&'d ProposedEdit>,
    fixed: Vec<&'d Diagnostic>,
    run: TrialRun,
}

impl<'d, Check: Fn(&[&ProposedEdit]) -> Diagnostics> EditTrials<'d, Check> {
    pub(super) fn new(found: &'d Diagnostics, check: Check) -> Self {
        Self {
            found,
            check,
            alone: Vec::new(),
            given: GivenEdits {
                edits: Vec::new(),
                fixed: Vec::new(),
                run: TrialRun::of(Diagnostics::default(), found),
            },
        }
    }

    pub(super) fn advised(mut self) -> Diagnostics {
        let (at_their_parameter, elsewhere): (Vec<_>, Vec<_>) = (self.found.into_iter())
            .partition(|error| EditProposal::of(error).are_at_their_parameter());
        (at_their_parameter.into_iter().chain(elsewhere))
            .filter_map(|error| self.advised_error(error))
            .collect()
    }

    fn advised_error(&mut self, error: &'d Diagnostic) -> Option<Diagnostic> {
        if self.is_fixed_by_a_given_edit(error) {
            self.given.fixed.push(error);
            return None;
        }
        let fixing = (EditProposal::of(error).iter()).find(|edit| self.gives(edit, error));
        Some(match fixing {
            Some(edit) => HelpReplacement::of_each_different(std::iter::once(&edit.help))
                .applied_to(error.clone()),
            None => error.clone(),
        })
    }

    fn is_fixed_by_a_given_edit(&mut self, error: &'d Diagnostic) -> bool {
        (EditProposal::of(error).iter())
            .any(|edit| self.given.include(edit) && self.alone(edit).fixes(error))
            && self.given.run.fixes(error)
    }

    fn gives(&mut self, edit: &'d ProposedEdit, error: &'d Diagnostic) -> bool {
        if self.given.write_a_parameter_of(edit) || !self.alone(edit).fixes(error) {
            return false;
        }
        let edits: Vec<_> = (self.given.edits.iter().copied()).chain([edit]).collect();
        let fixed: Vec<_> = (self.given.fixed.iter().copied()).chain([error]).collect();
        let run = self.together(&edits);
        let is_given = fixed.iter().all(|error| run.fixes(error));
        if is_given {
            self.given = GivenEdits { edits, fixed, run };
        }
        is_given
    }

    fn together(&mut self, edits: &[&'d ProposedEdit]) -> TrialRun {
        match edits {
            [edit] => self.alone(edit).clone(),
            _ => TrialRun::of((self.check)(edits), self.found),
        }
    }

    fn alone(&mut self, edit: &'d ProposedEdit) -> &TrialRun {
        let known = (self.alone.iter()).position(|(tried, _)| tried.is_the_edit_of(edit));
        let position = known.unwrap_or_else(|| {
            let run = TrialRun::of((self.check)(&[edit]), self.found);
            self.alone.push((edit, run));
            self.alone.len() - 1
        });
        &self.alone[position].1
    }
}

impl GivenEdits<'_> {
    fn include(&self, edit: &ProposedEdit) -> bool {
        (self.edits.iter()).any(|given| given.is_the_edit_of(edit))
    }

    fn write_a_parameter_of(&self, edit: &ProposedEdit) -> bool {
        (self.edits.iter()).any(|given| given.shares_a_parameter_with(edit))
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::EditTrials;
    use crate::core::{BindingId, TypeExpr, TypeExprKind};
    use crate::diagnostic::{
        Diagnostic, DiagnosticCode, Diagnostics, EditProposal, Help, Label, ProposedEdit,
        ProposedEdits, Severity,
    };
    use crate::source::{SourceId, Span};

    struct TrialsFixture {
        found: Diagnostics,
        left_after: Vec<(Vec<&'static str>, Diagnostics)>,
        checked: RefCell<Vec<Vec<String>>>,
    }

    impl TrialsFixture {
        const READ: &str = "borrow what `once` reads";
        const CHANGED: &str = "borrow what `once` changes";
        const OTHER: &str = "borrow what `twice` reads";
        const LAST: &str = "borrow what `thrice` reads";
        const OWN: &str = "clone the value";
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
            EditProposal::added_to(Self::error(place), edits)
        }

        fn elsewhere<const EDITS: usize>(place: usize, edits: [(&str, u32); EDITS]) -> Diagnostic {
            let edits = ProposedEdits::elsewhere(Self::edits(edits));
            EditProposal::added_to(Self::error(place), edits)
        }

        fn edits<const EDITS: usize>(edits: [(&str, u32); EDITS]) -> Vec<ProposedEdit> {
            let span = Span::new(SourceId::new(0), 0..1);
            (edits.into_iter())
                .map(|(help, parameter)| ProposedEdit {
                    help: Help::new(help.to_owned()),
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
            let advised = EditTrials::new(&self.found, |edits| self.check(edits)).advised();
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
    fn an_error_that_two_given_edits_leave_together_stays_reported() {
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
                (Fixture::SECOND, Fixture::OTHER),
                (Fixture::THIRD, Fixture::OWN)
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
    fn an_error_that_its_given_edit_fixes_only_beside_another_stays_reported() {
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
                (Fixture::SECOND, Fixture::OTHER),
                (Fixture::THIRD, Fixture::OWN)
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
}
