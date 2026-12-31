use rustc_hash::{FxHashMap, FxHashSet};

use super::local_uses::LocalUses;
use super::opaque_closures::{OpaqueClosure, OpaqueClosures};
use super::owned_copies::OwnedCopies;
use super::sole_captures::SoleCaptures;
use crate::core::{BindingId, TakenArgument};
use crate::ownership::lambda_address::LambdaAddress;
use crate::ownership::lambda_nesting::LambdaNesting;
use crate::ownership::loans::BorrowHoldingTypes;
use crate::ownership::marked_lambda_walk::MarkedLambdaWalk;
use crate::types::owners::ReachedTypes;
use crate::types::{CaptureMode, ClosureFacts, TypedExprKind, TypedLambda, TypedProgram};

pub struct TakingClosures {
    captures: FxHashMap<LambdaAddress, Vec<BindingId>>,
}

impl TakingClosures {
    pub fn of(program: &TypedProgram, destroyed: &FxHashSet<BindingId>) -> Self {
        let opaque = OpaqueClosures::new(program);
        let search = TakingSearch::new(program, destroyed);
        let captures = (program.modules.iter())
            .flat_map(|module| &module.definitions)
            .filter_map(|definition| match &definition.value.kind {
                TypedExprKind::Fn(function) => Some(function),
                _ => None,
            })
            .flat_map(|function| search.among(&opaque.returned_by(function), function))
            .collect();
        Self { captures }
    }

    pub fn write(&self, program: &mut TypedProgram) {
        if self.captures.is_empty() {
            return;
        }
        let marked = self.captures.keys().copied().collect();
        let walk = MarkedLambdaWalk::new(marked, &LambdaNesting::of(program));
        walk.write(program, |lambda, facts| self.write_facts(lambda, facts));
    }

    fn write_facts(&self, lambda: LambdaAddress, facts: &mut ClosureFacts) {
        if let Some(captures) = self.captures.get(&lambda) {
            facts.capture_mode = CaptureMode::ByMove;
            facts.captures_mut().lent.clone_from(captures);
        }
    }
}

struct TakingSearch<'p> {
    program: &'p TypedProgram,
    destroyed: &'p FxHashSet<BindingId>,
    copies: OwnedCopies<'p>,
    reached: ReachedTypes<'p>,
    borrowing: BorrowHoldingTypes<'p>,
}

impl<'p> TakingSearch<'p> {
    fn new(program: &'p TypedProgram, destroyed: &'p FxHashSet<BindingId>) -> Self {
        Self {
            program,
            destroyed,
            copies: OwnedCopies::new(program),
            reached: ReachedTypes::new(&program.declarations),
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
        let uses = LocalUses::of(function);
        let types = self.program.declarations.types();
        (opaque.iter())
            .filter_map(|held| {
                let captures = SoleCaptures::of(held.closure, &uses, types)?;
                self.may_take(&captures, held.taken)
                    .then(|| (LambdaAddress::of(held.closure), captures.locals()))
            })
            .collect()
    }

    fn may_take(&self, captures: &SoleCaptures<'_>, taken: TakenArgument) -> bool {
        match taken {
            TakenArgument::Kept => captures.move_as_they_are_borrowed(),
            TakenArgument::Passed => self.may_end_with_the_call(captures),
        }
    }

    fn may_end_with_the_call(&self, captures: &SoleCaptures<'_>) -> bool {
        let met = captures.met_types();
        captures.move_as_copies(&self.copies)
            && !captures.reach_a_destructor(self.destroyed)
            && met.are_known(&self.reached)
            && !met.may_lend_a_capture_out(&self.reached, &self.borrowing)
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
            (def largest-by (rust "[1, 5].into_iter().max_by_key({0})" (where (a) (fn ((fn ((ref int)) (ref a))) (lines int)))))
            (def seen-by (rust "Some(1).inspect({0})" (fn ((fn-mut ((ref int)) unit)) (lines int))))
            (def filled-by (rust "Some(&mut Vec::new()).map({0})" (fn ((fn ((mut (vec (ref int)))) int)) (lines int))))
            (def push-into (rust "{0}.unwrap().push({1})" (fn ((option (mut (vec (ref int)))) (ref int)) unit)))
            (deftype key (rust "impl Ord"))
            (deftype scope (rust "std::thread::Scope<'_, '_>"))
            (deftype cell (rust "std::cell::RefCell<Vec<&'static i64>>"))
            (def key-of (rust "{0}" (fn ((ref int)) key)))
            (def biggest (rust "[1, 5].into_iter().max_by_key({0})" (where (a) (fn ((fn ((ref int)) a)) (lines int)))))
            (def scoped (rust "std::thread::scope({0})" (fn ((fn ((ref scope)) unit)) (lines int))))
            (def spawn (rust "{{ {0}.spawn({1}); }}" (fn ((ref scope) (fn () unit)) unit)))
            (def put (rust "{0}.borrow_mut().push({1})" (fn ((ref cell) (ref int)) unit)))
            (defstruct car :make string :year int)
            (deftype once (rust "impl FnOnce() -> i64"))
            (def keep-once (rust "{0}" (fn ((fn-once () int)) once)))
            (def zero (rust "0" (fn ((ref string)) int)))
            (def eat (rust "{0}.into_bytes().len() as i64" (fn (string) int)))
            (defstruct label :text (ref str) :size int)
            (defstruct (held-item item) :item item :n int)
            (defstruct lot :parked (ref car) :year int)
            (defstruct garage :held (mut car) :size int)
            (defstruct noisy :name string :year int)
            (impl destructor noisy (drop (self) (println "drop")))
            (defstruct burrow :held noisy :size int)
            (deftype view (rust "&'static str"))
            (deftype file (rust "std::rc::Rc<i64>"))
            (deftype boxed-view (rust "std::boxed::Box<&'static str>"))
            (defstruct shelf :shown view :size int)
            (def view-size (rust "{0}.len() as i64" (fn ((ref view)) int)))
            (def boxed-size (rust "{0}.len() as i64" (fn ((ref boxed-view)) int)))
            (def file-size (rust "**{0}" (fn ((ref file)) int)))
            (def give (rust "Vec::new().into_iter().map({0})" (where (a) (fn ((fn (a) int)) (lines int)))))
            (def push-in-option (rust "{0}.unwrap().push({1})" (where (a) (fn ((option (mut (vec a))) a) unit))))
            (def push-in-pair (rust "{0}.0.push({1})" (fn ((pair (mut (vec (ref int))) int) (ref int)) unit)))
            (def push-in-enum (rust "todo!({0}, {1})" (fn (slot (ref int)) unit)))
            (def push-in-struct (rust "{0}.held.push({1})" (fn (holder (ref int)) unit)))
            (def push-in-borrow (rust "{0}.push({1})" (fn ((mut (mut (vec (ref int)))) (ref int)) unit)))
            (defstruct holder :held (mut (vec (ref int))))
            (defenum slot (filled (mut (vec (ref int)))) empty)"#;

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
                    "(let (size (len word)) (pass (fn (n) (+ n size))))",
                ),
                (
                    "(base int) (on bool)",
                    "(if on (some (keep (fn () (+ base 1)))) none)",
                ),
                ("(name (ref string))", "(keep (fn () (len name)))"),
                (
                    "(name (ref string)) (base int)",
                    "(pass (fn (n) (+ n base (len name))))",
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
    fn a_closure_that_a_text_gives_back_takes_a_value_with_a_destructor() {
        TakingFixture::assert_each(
            &[true],
            &[("(value noisy)", "(keep (fn () (:year value)))")],
        );
    }

    #[test]
    fn an_owned_value_is_no_reason_to_take_a_capture_beside_it() {
        TakingFixture::assert_each(
            &[false],
            &[
                (
                    "(c (mut car)) (extra int)",
                    "(keep (fn () (+ extra (:year c))))",
                ),
                (
                    "(c (mut car)) (name string)",
                    "(keep-once (fn () (+ (eat name) (:year c))))",
                ),
                (
                    "(l (ref lot)) (extra int)",
                    "(keep (fn () (+ extra (:year (:parked l)))))",
                ),
                (
                    "(shown view) (name string)",
                    "(keep (fn () (+ (view-size (ref shown)) (len name))))",
                ),
                (
                    "(c (mut car)) (extra int)",
                    "(keep (fn () (let (_ extra) (:year c))))",
                ),
                (
                    "(c (mut car)) (extra int)",
                    "(keep (fn () (match extra (_ (:year c)))))",
                ),
                (
                    "(c (mut car)) (name string)",
                    "(keep (fn () (+ (zero (ref name)) (:year c))))",
                ),
            ],
        );
    }

    #[test]
    fn a_closure_that_consumes_its_only_capture_takes_it() {
        TakingFixture::assert_each(
            &[true],
            &[("(name string)", "(keep-once (fn () (eat name)))")],
        );
    }

    #[test]
    fn a_closure_that_reads_a_borrow_in_a_borrow_keeps_borrowing() {
        TakingFixture::assert_each(
            &[false],
            &[
                ("(l (ref lot))", "(keep (fn () (:year (:parked l))))"),
                ("(l (ref lot))", "(pass (fn (n) (+ n (:year (:parked l)))))"),
            ],
        );
        TakingFixture::assert_each(
            &[true],
            &[
                ("(l (ref lot))", "(keep (fn () (:year l)))"),
                ("(l lot)", "(pass (fn (n) (+ n (:year (:parked l)))))"),
            ],
        );
    }

    #[test]
    fn a_closure_takes_a_borrow_only_from_a_parameter() {
        TakingFixture::assert_each(
            &[true],
            &[
                ("(name (ref string))", "(keep (fn () (len name)))"),
                ("(name (ref string))", "(pass (fn (n) (+ n (len name))))"),
                ("(l lot)", "(keep (fn () (:year (:parked l))))"),
            ],
        );
        TakingFixture::assert_each(
            &[false],
            &[
                (
                    "(name string)",
                    "(let (r (ref name)) (keep (fn () (len r))))",
                ),
                (
                    "(name string)",
                    "(let (r (ref name)) (pass (fn (n) (+ n (len r)))))",
                ),
                (
                    "(both (ref (pair string int)))",
                    "(match both ((pair name _) (keep (fn () (len name)))))",
                ),
                (
                    "(name (ref string)) (base int)",
                    "(let (r name) (keep (fn () (+ base (len r)))))",
                ),
            ],
        );
    }

    #[test]
    fn a_closure_over_a_borrow_of_a_borrow_keeps_borrowing() {
        TakingFixture::assert_each(
            &[false],
            &[
                ("(name (ref (ref string)))", "(keep (fn () (len name)))"),
                (
                    "(name (ref (ref string)))",
                    "(pass (fn (n) (+ n (len name))))",
                ),
                ("(l (ref label))", "(keep (fn () (len (:text l))))"),
                (
                    "(word str)",
                    "(let (h (->held-item :item word :n 1) r (ref h)) (keep (fn () (len (:item r)))))",
                ),
                ("(l (ref label))", "(pass (fn (n) (+ n (len (:text l)))))"),
            ],
        );
        TakingFixture::assert_each(
            &[true],
            &[
                ("(l label)", "(keep (fn () (len (:text l))))"),
                ("(name (ref str))", "(keep (fn () (len name)))"),
                ("(word str)", "(let (name word) (keep (fn () (len name))))"),
            ],
        );
    }

    #[test]
    fn a_closure_that_reads_a_field_of_a_type_parameter_keeps_borrowing() {
        TakingFixture::assert_each(&[false], &[("x", "(keep (fn () (:year x)))")]);
    }

    #[test]
    fn a_passed_closure_takes_only_copies_from_values_without_a_destructor() {
        TakingFixture::assert_each(
            &[false],
            &[
                ("(name string)", "(pass (fn (n) (+ n (len name))))"),
                ("(c car)", "(pass (fn (n) (+ n (len (:make c)))))"),
                ("(value noisy)", "(pass (fn (n) (+ n (:year value))))"),
                ("(b burrow)", "(pass (fn (n) (+ n (:year (:held b)))))"),
                ("(value (ref noisy))", "(pass (fn (n) (+ n (:year value))))"),
                (
                    "(value noisy) (base int)",
                    "(pass (fn (n) (+ n base (:year value))))",
                ),
                (
                    "(name string) (base int)",
                    "(pass (fn (n) (+ n base (len name))))",
                ),
            ],
        );
        TakingFixture::assert_each(
            &[true],
            &[
                ("(c (ref car))", "(pass (fn (n) (+ n (len (:make c)))))"),
                ("(b burrow)", "(pass (fn (n) (+ n (:size b))))"),
            ],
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
    fn a_passed_closure_that_meets_a_type_of_unknown_parts_borrows() {
        TakingFixture::assert_each(
            &[false],
            &[
                ("(size int)", "(biggest (fn (_) (key-of (ref size))))"),
                (
                    "(size int) (view (ref cell))",
                    "(seen-by (fn (_) (put view (ref size))))",
                ),
                (
                    "(work (ref (option (fn (int) int))))",
                    "(pass (fn (n) (if (some? work) n 1)))",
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
                ("(size int)", "(largest-by (fn (_) (ref size)))"),
                ("(name (ref string))", "(largest-by (fn (_) (ref name)))"),
                (
                    "(size int) (held (option (ref int)))",
                    "(seen-by (fn (_) (set! held (some (ref size)))))",
                ),
                (
                    "(size int)",
                    "(filled-by (fn (held) (push! held (ref size)) (len held)))",
                ),
                (
                    "(size int)",
                    "(filled-by (fn (held) (push-into (some held) (ref size)) 1))",
                ),
            ],
        );
    }

    #[test]
    fn a_value_of_a_deftype_is_no_reason_to_take() {
        TakingFixture::assert_each(
            &[false],
            &[
                ("(shown view)", "(keep (fn () (view-size (ref shown))))"),
                ("(source file)", "(keep (fn () (file-size (ref source))))"),
                (
                    "(shown boxed-view)",
                    "(keep (fn () (boxed-size (ref shown))))",
                ),
                ("(items (vec int))", "(keep (fn () (len items)))"),
                ("(shown (ref view))", "(keep (fn () (view-size shown)))"),
                ("(s shelf)", "(keep (fn () (view-size (ref (:shown s)))))"),
                (
                    "(shown view) (c (mut car))",
                    "(keep (fn () (+ (view-size (ref shown)) (:year c))))",
                ),
            ],
        );
        TakingFixture::assert_each(
            &[true],
            &[
                ("(s shelf)", "(keep (fn () (:size s)))"),
                (
                    "(both (pair string int))",
                    "(keep (fn () (len (first both))))",
                ),
            ],
        );
    }

    #[test]
    fn a_passed_closure_lends_its_capture_to_a_mut_borrow_inside_a_parameter() {
        TakingFixture::assert_each(
            &[false],
            &[
                (
                    "(size int)",
                    "(give (fn (held) (push-in-option held (ref size)) 1))",
                ),
                (
                    "(size int)",
                    "(give (fn (held) (push-in-pair held (ref size)) 1))",
                ),
                (
                    "(size int)",
                    "(give (fn (held) (push-in-enum held (ref size)) 1))",
                ),
                (
                    "(size int)",
                    "(give (fn (held) (push-in-borrow held (ref size)) 1))",
                ),
                (
                    "(size int)",
                    "(give (fn (held) (push-in-struct held (ref size)) 1))",
                ),
            ],
        );
        TakingFixture::assert_each(
            &[true],
            &[(
                "(size int)",
                "(give (fn (held) (push-in-option held size) 1))",
            )],
        );
    }
}
