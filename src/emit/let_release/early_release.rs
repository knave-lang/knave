use crate::emit::plan::EmitPlan;
use crate::emit::temporary_search::TemporarySearch;
use crate::types::owners::{PlainDrop, PossibleBorrows};
use crate::types::{
    Borrow, Type, TypedArgument, TypedControl, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram,
    TypedStructExpr,
};

pub struct EarlyRelease<'p> {
    program: &'p TypedProgram,
    plan: &'p EmitPlan<'p>,
}

impl<'p> EarlyRelease<'p> {
    pub fn new(program: &'p TypedProgram, plan: &'p EmitPlan<'p>) -> Self {
        Self { program, plan }
    }

    pub fn admits(&self, name_type: &Type, value: &TypedExpr) -> bool {
        let plain_drop = PlainDrop::new(self.program);
        if !plain_drop.is_plain(name_type) {
            return false;
        }
        let value = value.let_block_value().unwrap_or(value);
        let lifts = TemporarySearch::new(self.program, self.plan).bound_lifts(value);
        let paths = lifts.iter().map(|lift| lift.position().path(value));
        let lent: Vec<_> = (lifts.iter().zip(paths))
            .map(|(lift, path)| (lift.temporary(path[path.len() - 1]), path))
            .collect();
        (lent.iter()).any(|(temporary, _)| !plain_drop.is_plain(&temporary.ty))
            && (lent.iter()).all(|(temporary, path)| {
                self.reaches_no_collection(temporary) && self.lends_only_to_the_name(path)
            })
    }

    fn reaches_no_collection(&self, temporary: &TypedExpr) -> bool {
        !PossibleBorrows::in_a_temporary(self.program).occur_in(&temporary.ty)
    }

    fn lends_only_to_the_name(&self, path: &[&TypedExpr]) -> bool {
        let first_call = (path.iter())
            .position(|node| matches!(node.kind, TypedExprKind::Call(..)))
            .unwrap_or(path.len());
        path.windows(2).enumerate().all(|(depth, step)| {
            let is_below_a_call = depth > first_call;
            self.keeps_no_borrow(step[0], step[1])
                && (is_below_a_call || !Self::extends_a_temporary(step[0]))
        })
    }

    fn extends_a_temporary(expr: &TypedExpr) -> bool {
        matches!(
            expr.kind,
            TypedExprKind::Borrow(..) | TypedExprKind::Struct(TypedStructExpr::Field(..))
        )
    }

    fn keeps_no_borrow(&self, parent: &TypedExpr, lent: &TypedExpr) -> bool {
        match &parent.kind {
            TypedExprKind::Call(callee, arguments) => {
                Self::is_defined_outside_the_body(callee)
                    && (arguments.iter())
                        .filter(|argument| !std::ptr::eq(&argument.value, lent))
                        .all(|argument| self.stores_nothing(argument))
            }
            TypedExprKind::Variant(_, values, _) => self.hold_no_borrow(values.iter(), lent),
            TypedExprKind::Struct(TypedStructExpr::New(_, fields)) => {
                self.hold_no_borrow(fields.iter().map(|(_, value)| value), lent)
            }
            TypedExprKind::Borrow(..)
            | TypedExprKind::Struct(TypedStructExpr::Field(..))
            | TypedExprKind::Try { .. }
            | TypedExprKind::Control(TypedControl::If(..)) => true,
            _ => false,
        }
    }

    fn is_defined_outside_the_body(callee: &TypedExpr) -> bool {
        matches!(
            callee.kind,
            TypedExprKind::Leaf(TypedLeaf::Global(..) | TypedLeaf::Rust(_))
        )
    }

    fn stores_nothing(&self, argument: &TypedArgument) -> bool {
        argument.borrow != Borrow::Mutable
            && !PossibleBorrows::beside_a_temporary(self.program).occur_in(&argument.value.ty)
    }

    fn hold_no_borrow<'e>(
        &self,
        parts: impl IntoIterator<Item = &'e TypedExpr>,
        lent: &TypedExpr,
    ) -> bool {
        let borrows = PossibleBorrows::beside_a_temporary(self.program);
        (parts.into_iter())
            .filter(|part| !std::ptr::eq(*part, lent))
            .all(|part| !borrows.occur_in(&part.ty))
    }
}

#[cfg(test)]
mod tests {
    use super::EarlyRelease;
    use crate::emit::test_program::TestProgram;

    struct ReleaseFixture {
        program: TestProgram,
    }

    impl ReleaseFixture {
        const SOURCE: &str = "
            (deftype file (rust \"std::fs::File\"))
            (def open (rust \"std::fs::File::open(\\\"a\\\").unwrap()\" (fn () file)))
            (type same (fn ((ref file)) (ref file)))
            (defn same (f) f)
            (type beside (where (b) (fn ((ref file) b) (ref file))))
            (defn beside (f other) f)
            (type checked (fn ((ref file)) (result (ref file) int)))
            (defn checked (f) (ok f))
            (defstruct opened :file (ref file) :count int)
            (type opened-file (fn ((ref opened)) (ref file)))
            (defn opened-file (o) (:file o))
            (deftype (reader source) (rust \"std::io::BufReader<{0}>\"))
            (def reading (rust \"std::io::BufReader::new({0})\" (where (a) (fn (a) (reader a)))))
            (deftype heap (rust \"Vec<std::fs::File>\"))
            (def heaped! (rust \"{{ {0}.len(); {1} }}\" (where ('a) (fn ((mut heap) (ref 'a file)) (ref 'a file)))))
            (def new-heap (rust \"Vec::new()\" (fn () heap)))
            (deftrait passes (passed (fn ((ref self)) (ref self))))
            (impl passes file (passed (f) f))
            (defn passed-by-a-method () (local x (passed (open))) 1)
            (deftype hub (rust \"std::cell::RefCell<Vec<&std::fs::File>>\"))
            (deftype seat (rust \"(&std::cell::RefCell<Vec<&std::fs::File>>, std::fs::File)\"))
            (def sit (rust \"(&*{0}, open())\" (fn ((ref hub)) seat)))
            (def join (rust \"{{ {0}.0.borrow_mut().push(&{0}.1); {0} }}\" (fn ((ref seat)) (ref seat))))
            (defstruct holder :hub (ref hub) :file file)
            (def put (rust \"&{0}.file\" (where ('a) (fn ((ref 'a holder)) (ref 'a file)))))
            (defn hidden-in-the-temporary (h) (local x (join (sit h))) 1)
            (defn a-field-of-the-temporary (h) (local x (put (->holder :hub h :file (open)))) 1)
            (defn called () (local x (same (open))) 1)
            (defn nested () (local x (same (same (open)))) 1)
            (defn beside-a-number (n) (local x (beside (open) n)) 1)
            (defn built () (local x (->opened :file (same (open)) :count 1)) 1)
            (defn chosen (flag) (local x (if flag (same (open)) (same (open)))) 1)
            (defn wrapped () (local x (some (same (open)))) 1)
            (defn written-in-a-call () (local x (same (ref (open)))) 1)
            (defn written-in-a-branch (flag) (local x (if flag (same (ref (open))) (same (ref (open))))) 1)
            (defn field-in-a-call () (local x (same (:file (->owned :file (open))))) 1)
            (defstruct owned :file file)
            (defn attempted () (local x (try (checked (open)))) (ok 1))
            (defn without-an-effect () (local x (as-str (str \"a\"))) 1)
            (type text-of (fn ((ref string)) (ref str)))
            (defn text-of (t) (as-str t))
            (defn written-without-an-effect () (local x (text-of (ref (str \"a\")))) 1)
            (defn beside-a-text () (local x (pair (same (open)) (as-str (str \"a\")))) 1)
            (defn built-beside-a-borrow (f) (local x (->pairing :left (same (open)) :right (same f))) 1)
            (defstruct pairing :left (ref file) :right (ref file))
            (defn beside-a-borrow (name) (local x (beside (open) (as-str name))) 1)
            (defn beside-a-change () (local h (new-heap)) (local x (heaped! h (open))) 1)
            (def lengthened! (rust \"{{ {0}.push('a'); {1} }}\" (where ('a) (fn ((mut string) (ref 'a file)) (ref 'a file)))))
            (defn beside-a-changed-text () (local s (str \"a\")) (local x (lengthened! s (open))) 1)
            (defn called-local () (local f same) (local x (f (open))) 1)
            (defn written () (local x (ref (->opened :file (same (open)) :count 1))) 1)
            (defn read-field () (local x (:file (->opened :file (same (open)) :count 1))) 1)
            (defn matched (n) (local x (match n (1 (same (open))) (_ (same (open))))) 1)
            (defn name-with-an-effect () (local x (reading (same (open)))) 1)
            (defn main ())";

        fn new() -> Self {
            Self {
                program: TestProgram::new(Self::SOURCE),
            }
        }

        fn admitted_among<'f>(&self, functions: &[&'f str]) -> Vec<&'f str> {
            let plan = self.program.plan();
            let release = EarlyRelease::new(self.program.program(), &plan);
            (functions.iter().copied())
                .filter(|function| {
                    let value = self.program.last_let_value(function);
                    release.admits(&value.ty, value)
                })
                .collect()
        }

        fn assert_admitted(functions: &[&str]) {
            assert_eq!(Self::new().admitted_among(functions), functions);
        }

        fn assert_refused(functions: &[&str]) {
            assert_eq!(Self::new().admitted_among(functions), Vec::<&str>::new());
        }
    }

    #[test]
    fn admits_a_borrow_that_calls_pass_to_the_name() {
        ReleaseFixture::assert_admitted(&[
            "called",
            "nested",
            "beside-a-number",
            "passed-by-a-method",
        ]);
    }

    #[test]
    fn admits_a_borrow_that_a_built_value_or_a_branch_passes_to_the_name() {
        ReleaseFixture::assert_admitted(&["built", "wrapped", "chosen", "attempted"]);
    }

    #[test]
    fn admits_a_written_borrow_and_a_field_that_a_call_takes() {
        ReleaseFixture::assert_admitted(&[
            "written-in-a-call",
            "written-in-a-branch",
            "field-in-a-call",
        ]);
    }

    #[test]
    fn refuses_a_value_without_a_temporary_that_has_an_effect() {
        ReleaseFixture::assert_refused(&["without-an-effect", "written-without-an-effect"]);
    }

    #[test]
    fn refuses_a_name_whose_drop_may_have_an_effect() {
        ReleaseFixture::assert_refused(&["name-with-an-effect"]);
    }

    #[test]
    fn refuses_a_call_that_could_store_the_borrow() {
        ReleaseFixture::assert_refused(&[
            "beside-a-borrow",
            "beside-a-change",
            "beside-a-changed-text",
            "called-local",
        ]);
    }

    #[test]
    fn refuses_a_temporary_that_could_hold_a_place_for_its_own_borrow() {
        ReleaseFixture::assert_refused(&["hidden-in-the-temporary", "a-field-of-the-temporary"]);
    }

    #[test]
    fn refuses_a_borrow_built_beside_another_borrow() {
        ReleaseFixture::assert_refused(&["beside-a-text", "built-beside-a-borrow"]);
    }

    #[test]
    fn refuses_a_written_borrow_and_a_field_that_no_call_takes() {
        ReleaseFixture::assert_refused(&["written", "read-field"]);
    }

    #[test]
    fn refuses_a_value_that_a_match_gives() {
        ReleaseFixture::assert_refused(&["matched"]);
    }
}
