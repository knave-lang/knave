use rustc_hash::FxHashMap;

use super::opaque_closures::{OpaqueClosure, OpaqueClosures};
use super::sole_captures::SoleCaptures;
use super::written_body::WrittenBody;
use crate::core::{BindingId, TakenArgument};
use crate::ownership::lambda_address::LambdaAddress;
use crate::ownership::loans::BorrowHoldingTypes;
use crate::ownership::returned_closures::ReturnedClosures;
use crate::ownership::returning::Returning;
use crate::types::owners::PlainDrop;
use crate::types::{CaptureMode, ClosureFacts, TypedLambda, TypedProgram};

#[derive(Default)]
pub struct TakingClosures {
    captures: FxHashMap<LambdaAddress, Vec<BindingId>>,
}

impl TakingClosures {
    pub fn of(returned: &ReturnedClosures<'_>, program: &TypedProgram) -> Self {
        let opaque = OpaqueClosures::new(program);
        let search = TakingSearch::new(program);
        let captures = (returned.nesting().lambdas())
            .filter_map(|returning| match returning {
                Returning::Function(function) => Some(function),
                Returning::Closure(_) => None,
            })
            .flat_map(|function| search.among(&opaque.returned_by(function), function))
            .collect();
        Self { captures }
    }

    pub fn marked(&self) -> impl Iterator<Item = LambdaAddress> + '_ {
        self.captures.keys().copied()
    }

    pub fn write(&self, lambda: LambdaAddress, facts: &mut ClosureFacts) {
        if let Some(captures) = self.captures.get(&lambda) {
            facts.capture_mode = CaptureMode::ByMove;
            facts.captures_mut().copied.clone_from(captures);
        }
    }
}

struct TakingSearch<'p> {
    program: &'p TypedProgram,
    plain: PlainDrop<'p>,
    borrowing: BorrowHoldingTypes<'p>,
}

impl<'p> TakingSearch<'p> {
    fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            plain: PlainDrop::new(program),
            borrowing: BorrowHoldingTypes::new(program),
        }
    }

    fn among(
        &self,
        opaque: &[OpaqueClosure<'_>],
        function: &TypedLambda,
    ) -> Vec<(LambdaAddress, Vec<BindingId>)> {
        if opaque.is_empty() {
            return Vec::new();
        }
        let body = WrittenBody::of(function);
        (opaque.iter())
            .filter_map(|held| {
                let captures = SoleCaptures::of(held.closure, &body)?;
                self.may_take(&captures, held.taken)
                    .then(|| (LambdaAddress::of(held.closure), captures.locals()))
            })
            .collect()
    }

    fn may_take(&self, captures: &SoleCaptures<'_>, taken: TakenArgument) -> bool {
        match taken {
            TakenArgument::Kept => self.cannot_run_by_borrowing(captures),
            TakenArgument::Passed => self.may_end_with_the_call(captures),
        }
    }

    fn cannot_run_by_borrowing(&self, captures: &SoleCaptures<'_>) -> bool {
        captures.include_an_owned_place(self.program)
            || !captures.include_a_mut_borrow(self.program)
    }

    fn may_end_with_the_call(&self, captures: &SoleCaptures<'_>) -> bool {
        captures.end_as_plain_values(&self.plain)
            && !captures.include_a_mut_borrow(self.program)
            && (!captures.include_an_owned_place(self.program)
                || self.may_own_in_the_call(captures))
    }

    fn may_own_in_the_call(&self, captures: &SoleCaptures<'_>) -> bool {
        let met = captures.met_types();
        captures.are_clone_where_owned(self.program)
            && met.are_known(&self.plain)
            && !met.may_lend_a_capture_out(&self.borrowing)
    }
}

#[cfg(test)]
mod tests {
    use crate::ownership::OwnershipChecker;
    use crate::ownership::lambda_source::LambdaSource;
    use crate::types::{InstantiationReport, TypedExpr, TypedExprKind};

    struct TakingFixture;

    impl TakingFixture {
        const DECLARATIONS: &str = r#"
            (deftype (thunk result) (rust "impl Fn() -> {0}"))
            (deftype (stored result) (rust "std::rc::Rc<{0}>"))
            (deftype (marked (result yielded)) (rust "impl Fn() -> {0}"))
            (deftype (lines item) (rust "impl IntoIterator<Item = {0}>"))
            (def keep (rust "{0}" (where (a) (fn ((fn () a)) (thunk a)))))
            (def keep-marked (rust "{0}" (where (a) (fn ((fn () a)) (marked a)))))
            (def keep-lent (rust "{0}" (where (a) (fn ((ref (fn () a))) (thunk a)))))
            (def run-once (rust "{{ let value = {0}(); move || value }}" (where (a) (fn ((fn () a)) (thunk a)))))
            (def store (rust "std::rc::Rc::new({0}())" (where (a) (fn ((fn () a)) (stored a)))))
            (def pass (rust "Some(1).map({0})" (fn ((fn (int) int)) (lines int))))
            (def largest-by (rust "[1, 5].into_iter().max_by_key({0})" (fn ((fn ((ref int)) (ref string))) (lines int))))
            (def seen-by (rust "Some(1).inspect({0})" (fn ((fn-mut ((ref int)) unit)) (lines int))))
            (def filled-by (rust "Some(&mut Vec::new()).map({0})" (fn ((fn ((mut (vec (ref str)))) int)) (lines int))))
            (deftype key (rust "impl Ord"))
            (deftype scope (rust "std::thread::Scope<'_, '_>"))
            (deftype cell (rust "std::cell::RefCell<Vec<&'static str>>"))
            (def key-of (rust "{0}" (fn ((ref string)) key)))
            (def biggest (rust "[1, 5].into_iter().max_by_key({0})" (where (a) (fn ((fn ((ref int)) a)) (lines int)))))
            (def scoped (rust "std::thread::scope({0})" (fn ((fn ((ref scope)) unit)) (lines int))))
            (def spawn (rust "{{ {0}.spawn({1}); }}" (fn ((ref scope) (fn () unit)) unit)))
            (def put (rust "{0}.borrow_mut().push({1})" (fn ((ref cell) (ref str)) unit)))
            (defstruct car :make string :year int)
            (defstruct badge :number int)
            (derive badge debug)
            (defn number-of ((b (ref badge))) (:number b))
            (defn year-of ((c (ref car))) (:year c))
            (defstruct garage :held (mut car) :size int)
            (defstruct noisy :name string :year int)
            (impl destructor noisy (drop (self) (println "drop")))"#;

        fn moves(parameters: &str, body: &str) -> Vec<bool> {
            let declarations = Self::DECLARATIONS;
            let mut source = LambdaSource::new(&format!(
                "{declarations}\n(defn make ({parameters}) {body})\n(defn main () (println 1))"
            ));
            OwnershipChecker::waived(source.program_mut(), &InstantiationReport::default());
            let mut moves = Vec::new();
            for definition in &source.program().entry_module().definitions {
                if source.program().bindings.get(definition.binding).name() == "make" {
                    Self::collect(&definition.value, &mut moves);
                }
            }
            moves.split_off(1)
        }

        fn collect(expr: &TypedExpr, moves: &mut Vec<bool>) {
            if let TypedExprKind::Fn(closure) = &expr.kind {
                moves.push(closure.facts.is_move());
            }
            for child in expr.children() {
                Self::collect(child, moves);
            }
        }

        fn assert_each(expected: &[bool], programs: &[(&str, &str)]) {
            for (parameters, body) in programs {
                assert_eq!(Self::moves(parameters, body), expected, "{body}");
            }
        }
    }

    #[test]
    fn a_closure_over_an_unlent_local_moves_it() {
        TakingFixture::assert_each(
            &[true],
            &[
                (
                    "(word str)",
                    "(let (name (str word)) (keep (fn () (len name))))",
                ),
                (
                    "(word str)",
                    "(let (name (str word) size (keep (fn () (len name)))) size)",
                ),
                (
                    "(word str)",
                    "(let (name (str word)) (pass (fn (n) (+ n (len name)))))",
                ),
                (
                    "(base int) (on bool)",
                    "(if on (some (keep (fn () (+ base 1)))) none)",
                ),
                ("(name (ref string))", "(keep (fn () (len name)))"),
                ("(name (ref string))", "(largest-by (fn (_) name))"),
                (
                    "(c (mut car)) (extra int)",
                    "(keep (fn () (+ extra (:year c))))",
                ),
                ("(base int)", "(seen-by (fn (_) (set! base (+ base 1))))"),
            ],
        );
    }

    #[test]
    fn a_closure_that_a_marked_type_holds_still_moves() {
        TakingFixture::assert_each(
            &[true],
            &[("(name string)", "(keep-marked (fn () (len name)))")],
        );
    }

    #[test]
    fn a_closure_whose_capture_another_form_names_borrows_it() {
        TakingFixture::assert_each(
            &[false],
            &[
                (
                    "(name string)",
                    "(let (size (keep (fn () (len name)))) (println name) size)",
                ),
                (
                    "(name string)",
                    "(do (println name) (keep (fn () (len name))))",
                ),
            ],
        );
    }

    #[test]
    fn a_closure_borrows_a_capture_from_outside_its_loop() {
        TakingFixture::assert_each(
            &[false, false],
            &[(
                "(name string)",
                "(loop (i 1) (if (> i 0) (recur (- i 1)) (keep (fn () (len name)))))",
            )],
        );
    }

    #[test]
    fn a_closure_that_no_opaque_value_can_keep_borrows() {
        TakingFixture::assert_each(
            &[false],
            &[
                ("(name string)", "(run-once (fn () (len name)))"),
                ("(name string)", "(store (fn () (len name)))"),
                ("(name string)", "(keep-lent (fn () (len name)))"),
                ("(name string)", "(do (keep (fn () (len name))) 1)"),
                ("(name string)", "(pair (keep (fn () (len name))) 1)"),
                ("", "(keep (fn () 1))"),
            ],
        );
    }

    #[test]
    fn a_closure_that_reaches_its_captures_through_a_mut_borrow_keeps_borrowing() {
        TakingFixture::assert_each(
            &[false],
            &[
                ("(c (mut car))", "(keep (fn () (:year c)))"),
                (
                    "(c (mut car))",
                    "(let (held (->garage :held c :size 1)) (keep (fn () (:year (:held held)))))",
                ),
            ],
        );
    }

    #[test]
    fn a_passed_closure_over_a_value_with_a_destructor_borrows_it() {
        TakingFixture::assert_each(
            &[false],
            &[("(value noisy)", "(pass (fn (n) (+ n (:year value))))")],
        );
        TakingFixture::assert_each(
            &[true],
            &[("(value noisy)", "(keep (fn () (:year value)))")],
        );
    }

    #[test]
    fn a_passed_closure_over_a_mut_borrow_beside_an_owned_value_borrows_both() {
        TakingFixture::assert_each(
            &[false],
            &[(
                "(c (mut car)) (extra int)",
                "(pass (fn (n) (+ n extra (:year c))))",
            )],
        );
    }

    #[test]
    fn a_passed_closure_takes_only_a_value_that_is_clone() {
        TakingFixture::assert_each(
            &[false],
            &[("(b badge)", "(pass (fn (n) (+ n (number-of (ref b)))))")],
        );
        TakingFixture::assert_each(
            &[true],
            &[("(c car)", "(pass (fn (n) (+ n (year-of (ref c)))))")],
        );
    }

    #[test]
    fn a_passed_closure_that_meets_a_type_of_unknown_parts_borrows() {
        TakingFixture::assert_each(
            &[false],
            &[
                ("(name string)", "(biggest (fn (_) (key-of (ref name))))"),
                (
                    "(name string) (view (ref cell))",
                    "(seen-by (fn (_) (put view (as-str name))))",
                ),
            ],
        );
        TakingFixture::assert_each(
            &[false, false],
            &[("(n int)", "(scoped (fn (s) (spawn s (fn () (println n)))))")],
        );
    }

    #[test]
    fn a_passed_closure_that_lends_its_capture_out_borrows_it() {
        TakingFixture::assert_each(
            &[false],
            &[
                ("(name string)", "(largest-by (fn (_) (ref name)))"),
                (
                    "(name string)",
                    "(let (held (vec \"z\")) (seen-by (fn (_) (push! held (as-str name)))))",
                ),
                (
                    "(name string)",
                    "(filled-by (fn (held) (push! held (as-str name)) (len held)))",
                ),
            ],
        );
    }
}
