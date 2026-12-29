mod held_refusal;
mod later_run;
mod left_scopes;
mod lent_value;
mod refutation;
mod value_types;

use held_refusal::HeldRefusal;
use later_run::LaterRun;

use crate::diagnostic::{Diagnostic, Diagnostics};
use crate::types::TypedProgram;

#[derive(Default)]
pub(super) struct HeldRefusals {
    refusals: Vec<HeldRefusal>,
}

impl HeldRefusals {
    pub(super) fn is_empty(&self) -> bool {
        self.refusals.is_empty()
    }

    pub(super) fn judged_again(self, found: Diagnostics, program: &TypedProgram) -> Self {
        let mut later = LaterRun::new(&found, self.new_errors_among(&found), program);
        let standing = Self {
            refusals: (self.refusals.into_iter())
                .filter_map(|refusal| refusal.judged_again(&mut later))
                .collect(),
        };
        standing.joined_by_new_errors_of(&found, program)
    }

    fn joined_by_new_errors_of(mut self, found: &Diagnostics, program: &TypedProgram) -> Self {
        let new_errors = self.new_errors_among(found).into_iter();
        (self.refusals).extend(new_errors.map(|error| HeldRefusal::new(error.clone(), program)));
        self
    }

    fn new_errors_among<'f>(&self, found: &'f Diagnostics) -> Vec<&'f Diagnostic> {
        (found.in_source_order().into_iter())
            .filter(|error| !(self.refusals.iter()).any(|refusal| refusal.is_repeated_by(error)))
            .collect()
    }

    pub(super) fn include(&self, error: &Diagnostic) -> bool {
        (self.refusals.iter()).any(|refusal| refusal.reports(error))
    }

    pub(super) fn into_certain_errors(self) -> Diagnostics {
        (self.refusals.into_iter())
            .filter(HeldRefusal::is_certain)
            .map(HeldRefusal::into_error)
            .collect()
    }

    pub(super) fn into_errors(self) -> Diagnostics {
        (self.refusals.into_iter())
            .map(HeldRefusal::into_error)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use rustc_hash::FxHashSet;

    use super::HeldRefusals;
    use crate::diagnostic::{Diagnostic, DiagnosticCode, Diagnostics, Label};
    use crate::source::Span;
    use crate::types::{SingleInstantiations, Type, TypedExprKind, TypedProgram, TypedSource};

    struct HeldFixture {
        program: TypedProgram,
        value: Span,
    }

    impl HeldFixture {
        const OPEN: &str = "(defn keep (x)       x)";
        const OPEN_PART: &str = "(defn keep (x) (some x))";
        const FUNCTION_PART: &str = "(defn keep (x) (some (fn () x)))";
        const KNOWN: &str = "(defn keep ((x int)) x)";
        const TEXT: &str = "(defn keep ((x str)) x)";
        const OPEN_OWNED_TEXT: &str = "(defn keep (x)          x)";
        const OWNED_TEXT: &str = "(defn keep ((x string)) x)";
        const OPEN_BESIDE_OPEN: &str = "(defn keep (x       y) x y)";
        const KNOWN_BESIDE_OPEN: &str = "(defn keep ((x int) y) x y)";
        const OPEN_BEFORE_BOOL: &str = "(defn keep (x      ) x true)";
        const TEXT_BEFORE_BOOL: &str = "(defn keep ((x str)) x true)";
        const OPEN_BEFORE_BLOCK: &str = "(defn keep (x      ) x (let (y x) y) true)";
        const TEXT_BEFORE_BLOCK: &str = "(defn keep ((x str)) x (let (y x) y) true)";
        const OPEN_CLOSURE_CALL: &str = "(defn keep (x      ) ((fn () x)) true)";
        const TEXT_CLOSURE_CALL: &str = "(defn keep ((x str)) ((fn () x)) true)";
        const OPEN_WRITTEN_BORROW: &str = "(defn keep (x) (ref x) true)";
        const KNOWN_WRITTEN_BORROW: &str = "(defn keep ((x int)) (ref x) true)";
        const OPEN_PASSED: &str = "
            (type look (where (a) (fn ((ref a) (option a)) bool)))
            (defn look (value kept) (match kept ((some _) true) (none false)))
            (defn keep (x            ) (look x none) true)";
        const TEXT_PASSED: &str = "
            (type look (where (a) (fn ((ref a) (option a)) bool)))
            (defn look (value kept) (match kept ((some _) true) (none false)))
            (defn keep ((x (ref str))) (look x none) true)";
        const LITERAL: &str = "(defn keep () 1)";
        const OPEN_FUNCTIONS: &str = "(defn keep (x)       (fn () (fn () x)))";
        const KNOWN_FUNCTIONS: &str = "(defn keep ((x int)) (fn () (fn () x)))";
        const INNER_FUNCTION: usize = "(fn () ".len();

        fn of(source: &str) -> Self {
            let source = TypedSource::expand(source);
            let keep = source.binding_named("keep");
            let program = source.typed();
            let mut definitions = (program.modules.iter()).flat_map(|module| &module.definitions);
            let definition = (definitions.find(|definition| definition.binding == keep))
                .expect("the program defines keep");
            let TypedExprKind::Fn(lambda) = &definition.value.kind else {
                unreachable!("keep is a function")
            };
            let value = lambda.body.items[0].expr().span;
            Self { program, value }
        }

        fn pinned(mut self) -> Self {
            let generics = self.program.generics.keys();
            let types = generics.map(|generic| (*generic, Type::unit())).collect();
            self.program.ownership.single_instantiations =
                SingleInstantiations::new(types, FxHashSet::default());
            self
        }

        fn error(&self, code: DiagnosticCode) -> Diagnostics {
            Diagnostic::error(code, "refused", Label::new(self.value, "here")).into()
        }

        fn moved(&self) -> Diagnostics {
            self.error(DiagnosticCode::USE_AFTER_MOVE)
        }

        fn place(&self, length: usize) -> Span {
            Span::new(self.value.source(), 0..length)
        }

        fn written_borrow(&self) -> Span {
            self.value_after("(ref ")
        }

        fn passed_value(&self) -> Span {
            self.value_after("(look ")
        }

        fn value_after(&self, form: &str) -> Span {
            let start = self.value.range().start + form.len();
            Span::new(self.value.source(), start..start + "x".len())
        }

        fn conflicts(&self, lent: Span) -> [Diagnostics; 2] {
            [
                DiagnosticCode::CONFLICTS_WITH_LOAN,
                DiagnosticCode::MOVED_WHILE_LENT,
            ]
            .map(|code| self.caused(code, self.outside_the_definition(), lent))
        }

        fn certain_conflicts(&self, lent: Span) -> [usize; 2] {
            self.conflicts(lent).map(|conflict| {
                let held = HeldRefusals::default().judged_again(conflict, &self.program);
                held.into_certain_errors().len()
            })
        }

        fn conflicts_left_after(&self, lent: Span, later: &Self) -> [usize; 2] {
            self.conflicts(lent).map(|conflict| {
                let held = HeldRefusals::default().judged_again(conflict, &self.program);
                (held.judged_again(Diagnostics::default(), &later.program))
                    .into_errors()
                    .len()
            })
        }

        fn outside_the_definition(&self) -> Span {
            let end = self.value.range().end;
            Span::new(self.value.source(), end + 5..end + 6)
        }

        fn closure_result(&self) -> Span {
            let start = self.value.range().start + "((fn () ".len();
            Span::new(self.value.source(), start..start + "x".len())
        }

        fn caused(&self, code: DiagnosticCode, place: Span, cause: Span) -> Diagnostics {
            Diagnostic::error(code, "refused", Label::new(place, "here"))
                .with_label(Label::new(cause, "this local"))
                .into()
        }

        fn borrowed(&self, place: Span, cause: Span) -> Diagnostics {
            self.caused(DiagnosticCode::LOCAL_BORROW, place, cause)
        }

        fn mismatched(&self, place: Span) -> Diagnostics {
            let label = Label::new(place, "here");
            Diagnostic::error(DiagnosticCode::FUNCTION_VALUE_MISMATCH, "refused", label).into()
        }

        fn mismatched_functions(&self) -> Diagnostics {
            let mut errors = self.mismatched(self.value);
            errors.extend(self.mismatched(self.inner_function()));
            errors
        }

        fn inner_function(&self) -> Span {
            let outer = self.value.range();
            let inner = outer.start + Self::INNER_FUNCTION..outer.end - 1;
            Span::new(self.value.source(), inner)
        }

        fn places_left(first: Diagnostics, later: Diagnostics) -> Vec<Span> {
            let open = Self::of(Self::OPEN_FUNCTIONS);
            let known = Self::of(Self::KNOWN_FUNCTIONS);
            let left = (HeldRefusals::default().judged_again(first, &open.program))
                .judged_again(later, &known.program)
                .into_errors();
            (left.into_iter())
                .map(|error| error.primary().span())
                .collect()
        }

        fn left_of_both(&self, earlier: Diagnostics, later: Diagnostics) -> usize {
            (HeldRefusals::default().judged_again(earlier, &self.program))
                .judged_again(later, &self.program)
                .into_errors()
                .len()
        }

        fn held(&self) -> HeldRefusals {
            HeldRefusals::default().judged_again(self.moved(), &self.program)
        }

        fn left_after(&self, later: &Self, found: Diagnostics) -> usize {
            (self.held().judged_again(found, &later.program))
                .into_errors()
                .len()
        }

        fn stands_after(open: &str, error: impl Fn(&Self) -> Diagnostics, later: &str) -> bool {
            let open = Self::of(open);
            let later = Self::of(later);
            let held = HeldRefusals::default().judged_again(error(&open), &open.program);
            !(held.judged_again(Diagnostics::default(), &later.program)).is_empty()
        }
    }

    #[test]
    fn a_later_run_that_learns_the_type_refutes_an_error() {
        let (open, known) = (
            HeldFixture::of(HeldFixture::OPEN),
            HeldFixture::of(HeldFixture::KNOWN),
        );
        assert_eq!(open.left_after(&known, Diagnostics::default()), 0);
    }

    #[test]
    fn a_returned_borrow_stands_while_the_result_may_hold_a_borrow() {
        let returned = |open: &HeldFixture| open.error(DiagnosticCode::LOCAL_BORROW);
        let stands = [
            (HeldFixture::OPEN, HeldFixture::KNOWN),
            (HeldFixture::OPEN, HeldFixture::TEXT),
            (
                HeldFixture::OPEN_BESIDE_OPEN,
                HeldFixture::KNOWN_BESIDE_OPEN,
            ),
            (HeldFixture::OPEN_BEFORE_BOOL, HeldFixture::TEXT_BEFORE_BOOL),
        ]
        .map(|(open, later)| HeldFixture::stands_after(open, returned, later));
        assert_eq!(stands, [false, true, true, false]);
    }

    #[test]
    fn a_borrow_from_outside_every_function_stands() {
        let borrowed = |open: &HeldFixture| open.borrowed(open.value, open.place(0));
        let elsewhere =
            |open: &HeldFixture| open.borrowed(open.value, open.outside_the_definition());
        let stands =
            |error| HeldFixture::stands_after(HeldFixture::OPEN, error, HeldFixture::KNOWN);
        assert!(!stands(borrowed as fn(&HeldFixture) -> Diagnostics));
        assert!(stands(elsewhere));
    }

    #[test]
    fn a_moved_value_stands_unless_the_learned_type_is_copied() {
        let stands = [
            (HeldFixture::OPEN, HeldFixture::KNOWN),
            (HeldFixture::OPEN_OWNED_TEXT, HeldFixture::OWNED_TEXT),
        ]
        .map(|(open, later)| HeldFixture::stands_after(open, HeldFixture::moved, later));
        assert_eq!(stands, [false, true]);
    }

    #[test]
    fn no_learned_type_refutes_an_error_outside_the_list() {
        for code in [
            DiagnosticCode::LENT_LOCAL_BORROW,
            DiagnosticCode::ALIASED_CHANGE,
            DiagnosticCode::KEPT_TEMPORARY_ARGUMENT,
        ] {
            let refused = |open: &HeldFixture| open.error(code.clone());
            assert!(HeldFixture::stands_after(
                HeldFixture::OPEN,
                refused,
                HeldFixture::KNOWN
            ));
        }
    }

    #[test]
    fn a_loan_conflict_goes_away_once_the_lent_value_is_copied() {
        let open = HeldFixture::of(HeldFixture::OPEN);
        let known = HeldFixture::of(HeldFixture::KNOWN);
        assert_eq!(open.conflicts_left_after(open.value, &known), [0, 0]);
    }

    #[test]
    fn a_loan_conflict_stands_while_the_lent_value_is_open_or_moves() {
        let open = HeldFixture::of(HeldFixture::OPEN_OWNED_TEXT);
        let owned = HeldFixture::of(HeldFixture::OWNED_TEXT);
        for later in [&open, &owned] {
            assert_eq!(open.conflicts_left_after(open.value, later), [1, 1]);
        }
    }

    #[test]
    fn a_conflict_with_a_written_borrow_stands() {
        let open = HeldFixture::of(HeldFixture::OPEN_WRITTEN_BORROW).pinned();
        let known = HeldFixture::of(HeldFixture::KNOWN_WRITTEN_BORROW);
        let lent = open.written_borrow();
        assert_eq!(open.certain_conflicts(lent), [1, 1]);
        assert_eq!(open.conflicts_left_after(lent, &known), [1, 1]);
    }

    #[test]
    fn a_conflict_with_an_inferred_borrow_goes_away_once_the_value_is_copied() {
        let open = HeldFixture::of(HeldFixture::OPEN_PASSED);
        let text = HeldFixture::of(HeldFixture::TEXT_PASSED);
        assert_eq!(
            open.conflicts_left_after(open.passed_value(), &text),
            [0, 0]
        );
    }

    #[test]
    fn only_a_loan_conflict_whose_lent_value_may_be_copied_later_is_uncertain() {
        let certain = [
            HeldFixture::of(HeldFixture::OPEN).pinned(),
            HeldFixture::of(HeldFixture::KNOWN),
            HeldFixture::of(HeldFixture::OPEN),
            HeldFixture::of(HeldFixture::OWNED_TEXT),
        ]
        .map(|first| first.certain_conflicts(first.value));
        assert_eq!(certain, [[0, 0], [0, 0], [1, 1], [1, 1]]);
    }

    #[test]
    fn a_new_returned_borrow_replaces_only_one_inside_it() {
        let known = HeldFixture::of(HeldFixture::KNOWN);
        let [inner, outer] = [1, 3].map(|length| known.place(length));
        let left = |first, later| {
            known.left_of_both(known.borrowed(first, first), known.borrowed(later, later))
        };
        assert_eq!([left(inner, outer), left(outer, inner)], [1, 2]);
    }

    #[test]
    fn only_a_returned_borrow_is_replaced_by_one_around_it() {
        let known = HeldFixture::of(HeldFixture::KNOWN);
        let [inner, outer] = [1, 3].map(|length| known.place(length));
        let moved = |place| known.caused(DiagnosticCode::USE_AFTER_MOVE, place, place);
        let left = [
            known.left_of_both(moved(inner), known.borrowed(outer, outer)),
            known.left_of_both(known.borrowed(inner, inner), moved(outer)),
        ];
        assert_eq!(left, [2, 2]);
    }

    #[test]
    fn a_returned_borrow_found_before_stands_beside_one_inside_it() {
        let known = HeldFixture::of(HeldFixture::KNOWN);
        let [inner, outer] = [1, 3].map(|length| known.place(length));
        let outer_borrow = known.borrowed(outer, outer);
        let mut both = known.borrowed(inner, inner);
        both.extend(outer_borrow.clone());
        assert_eq!(known.left_of_both(both, outer_borrow), 2);
    }

    #[test]
    fn a_block_that_the_borrow_does_not_leave_keeps_no_error() {
        let returned = |open: &HeldFixture| open.error(DiagnosticCode::LOCAL_BORROW);
        let (open, text) = (
            HeldFixture::OPEN_BEFORE_BLOCK,
            HeldFixture::TEXT_BEFORE_BLOCK,
        );
        assert!(!HeldFixture::stands_after(open, returned, text));
    }

    #[test]
    fn only_the_innermost_function_around_the_whole_borrow_keeps_its_error() {
        let inside = |open: &HeldFixture| {
            let place = open.closure_result();
            open.borrowed(place, place)
        };
        let around = |open: &HeldFixture| open.borrowed(open.value, open.closure_result());
        let stands = |error| {
            let (open, text) = (
                HeldFixture::OPEN_CLOSURE_CALL,
                HeldFixture::TEXT_CLOSURE_CALL,
            );
            HeldFixture::stands_after(open, error, text)
        };
        assert!(stands(inside as fn(&HeldFixture) -> Diagnostics));
        assert!(!stands(around));
    }

    #[test]
    fn a_later_run_that_finds_an_error_again_reports_it_once() {
        let (open, known) = (
            HeldFixture::of(HeldFixture::OPEN),
            HeldFixture::of(HeldFixture::KNOWN),
        );
        assert_eq!(open.left_after(&known, known.moved()), 1);
    }

    #[test]
    fn a_later_run_that_learns_nothing_about_the_value_refutes_nothing() {
        let open = HeldFixture::of(HeldFixture::OPEN);
        let known = HeldFixture::of(HeldFixture::KNOWN);
        let gone = HeldFixture::of(HeldFixture::LITERAL);
        for (first, later) in [
            (&open, &open),
            (&known, &known),
            (&known, &open),
            (&open, &gone),
        ] {
            assert_eq!(first.left_after(later, Diagnostics::default()), 1);
        }
    }

    #[test]
    fn an_error_of_another_code_joins_the_held_error() {
        let known = HeldFixture::of(HeldFixture::KNOWN);
        let other = known.error(DiagnosticCode::LOCAL_BORROW);
        assert_eq!(known.left_after(&known, other), 2);
    }

    #[test]
    fn a_later_error_with_the_same_cause_is_the_same_mistake() {
        let known = HeldFixture::of(HeldFixture::KNOWN);
        let [earlier, later, cause] = [1, 2, 3].map(|length| known.place(length));
        let left = known.left_of_both(known.borrowed(earlier, cause), known.borrowed(later, cause));
        assert_eq!(left, 1);
    }

    #[test]
    fn a_later_error_with_another_code_or_cause_is_another_mistake() {
        let known = HeldFixture::of(HeldFixture::KNOWN);
        let [later, earlier, cause, other_cause] = [1, 2, 3, 4].map(|length| known.place(length));
        let later_errors = [
            known.caused(DiagnosticCode::USE_AFTER_MOVE, later, cause),
            known.borrowed(later, other_cause),
        ];
        let left =
            later_errors.map(|error| known.left_of_both(known.borrowed(earlier, cause), error));
        assert_eq!(left, [2, 2]);
    }

    #[test]
    fn two_errors_without_a_cause_are_two_mistakes() {
        let known = HeldFixture::of(HeldFixture::KNOWN);
        let [later, earlier] = [1, 2].map(|length| {
            let place = known.place(length);
            known.borrowed(place, place)
        });
        assert_eq!(known.left_of_both(earlier, later), 2);
    }

    #[test]
    fn a_new_error_nearby_refutes_the_error_of_a_function_value() {
        let open = HeldFixture::of(HeldFixture::OPEN_FUNCTIONS);
        let new = open.place(1);
        let left = HeldFixture::places_left(open.mismatched(open.value), open.mismatched(new));
        assert_eq!(left, [new]);
    }

    #[test]
    fn an_error_that_is_already_held_refutes_no_error_of_a_function_value() {
        let open = HeldFixture::of(HeldFixture::OPEN_FUNCTIONS);
        let known = open.place(1);
        let mut first = open.mismatched(open.value);
        first.extend(open.mismatched(known));
        let left = HeldFixture::places_left(first, open.mismatched(known));
        assert_eq!(left, [known, open.value]);
    }

    #[test]
    fn a_new_error_refutes_only_one_error_of_a_function_value() {
        let open = HeldFixture::of(HeldFixture::OPEN_FUNCTIONS);
        let new = open.place(1);
        let left = HeldFixture::places_left(open.mismatched_functions(), open.mismatched(new));
        assert_eq!(left.len(), 2);
        assert!(left.contains(&new));
    }

    #[test]
    fn a_new_error_of_another_code_or_definition_refutes_no_error_of_a_function_value() {
        let open = HeldFixture::of(HeldFixture::OPEN_FUNCTIONS);
        let new = open.place(1);
        let left = [
            open.caused(DiagnosticCode::USE_AFTER_MOVE, new, new),
            open.mismatched(open.outside_the_definition()),
        ]
        .map(|later| HeldFixture::places_left(open.mismatched(open.value), later).len());
        assert_eq!(left, [2, 2]);
    }

    #[test]
    fn a_new_error_refutes_no_error_of_a_function_value_that_learns_nothing() {
        let open = HeldFixture::of(HeldFixture::OPEN_FUNCTIONS);
        let new = open.mismatched(open.place(1));
        assert_eq!(open.left_of_both(open.mismatched(open.value), new), 2);
    }

    #[test]
    fn a_new_error_refutes_no_error_of_another_value() {
        let open = HeldFixture::of(HeldFixture::OPEN_OWNED_TEXT);
        let known = HeldFixture::of(HeldFixture::OWNED_TEXT);
        let new = known.place(1);
        let found = known.caused(DiagnosticCode::USE_AFTER_MOVE, new, new);
        assert_eq!(open.left_after(&known, found), 2);
    }

    #[test]
    fn no_learned_type_refutes_the_error_of_a_function_value() {
        let returned = |open: &HeldFixture| {
            let function = open.inner_function();
            open.borrowed(function, function)
        };
        assert!(HeldFixture::stands_after(
            HeldFixture::OPEN_FUNCTIONS,
            returned,
            HeldFixture::KNOWN_FUNCTIONS
        ));
    }

    #[test]
    fn an_error_found_again_at_a_known_type_becomes_certain() {
        let open = HeldFixture::of(HeldFixture::OPEN).pinned();
        let known = HeldFixture::of(HeldFixture::KNOWN);
        let held = open.held().judged_again(known.moved(), &known.program);
        assert_eq!(held.into_certain_errors().len(), 1);
    }

    #[test]
    fn only_an_error_whose_type_no_later_run_learns_is_certain() {
        let certain_errors = [
            HeldFixture::of(HeldFixture::OPEN).pinned(),
            HeldFixture::of(HeldFixture::OPEN_PART).pinned(),
            HeldFixture::of(HeldFixture::OPEN),
            HeldFixture::of(HeldFixture::KNOWN).pinned(),
            HeldFixture::of(HeldFixture::LITERAL),
            HeldFixture::of(HeldFixture::FUNCTION_PART).pinned(),
        ]
        .map(|first| first.held().into_certain_errors().len());
        assert_eq!(certain_errors, [0, 0, 1, 1, 0, 1]);
    }

    #[test]
    fn an_error_outside_the_list_is_certain_before_its_type_is_learned() {
        let open = HeldFixture::of(HeldFixture::OPEN).pinned();
        let certain_errors = [
            DiagnosticCode::ALIASED_CHANGE,
            DiagnosticCode::USE_AFTER_MOVE,
            DiagnosticCode::LOCAL_BORROW,
        ]
        .map(|code| {
            let held = HeldRefusals::default().judged_again(open.error(code), &open.program);
            held.into_certain_errors().len()
        });
        assert_eq!(certain_errors, [1, 0, 0]);
    }
}
