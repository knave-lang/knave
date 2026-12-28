use super::plain_values::PlainValues;
use super::taken_arguments::TakenArguments;
use crate::types::{
    Borrow, PassedCall, TypedControl, TypedExpr, TypedExprKind, TypedProgram, TypedStructExpr,
};

pub(super) struct VisibleDrops<'p> {
    program: &'p TypedProgram,
    plain: PlainValues<'p>,
    taken: TakenArguments<'p>,
}

impl<'p> VisibleDrops<'p> {
    pub(super) fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            plain: PlainValues::new(program),
            taken: TakenArguments::new(program),
        }
    }

    pub(super) fn follow_argument(&self, call: PassedCall, position: usize) -> bool {
        self.start_at(call, position) || self.follow(&call.arguments[position].value)
    }

    pub(super) fn occur_in_argument(&self, call: PassedCall, position: usize) -> bool {
        self.start_at(call, position) || self.occur_in(&call.arguments[position].value)
    }

    fn follow(&self, value: &TypedExpr) -> bool {
        self.parts_lasting_with(value).is_some_and(|parts| {
            self.start_in(value) || (parts.into_iter()).any(|part| self.follow(part))
        })
    }

    fn occur_in(&self, value: &TypedExpr) -> bool {
        self.start_in(value)
            || self.plain.leave_out_a_local_of(value)
            || (value.children().into_iter()).any(|part| self.occur_in(part))
    }

    fn parts_lasting_with<'e>(&self, value: &'e TypedExpr) -> Option<Vec<&'e TypedExpr>> {
        match &value.kind {
            TypedExprKind::Fn(_)
            | TypedExprKind::Control(TypedControl::Block(_) | TypedControl::If(..)) => None,
            TypedExprKind::Control(TypedControl::Match(matched)) => {
                (matched.sole_sure_arm(self.program).is_none()).then(|| vec![&*matched.value])
            }
            _ => Some(value.children()),
        }
    }

    fn start_in(&self, value: &TypedExpr) -> bool {
        if let Some(call) = PassedCall::of(value) {
            return self.is_visible_temporary(call.callee)
                || (0..call.arguments.len()).any(|position| self.start_at(call, position));
        }
        match &value.kind {
            TypedExprKind::Control(TypedControl::Match(matched)) => {
                self.is_visible_temporary(&matched.value)
            }
            TypedExprKind::Borrow(..)
            | TypedExprKind::Struct(TypedStructExpr::Field(..) | TypedStructExpr::Update(..)) => {
                (value.children().into_iter()).any(|part| self.is_visible_temporary(part))
            }
            _ => false,
        }
    }

    fn start_at(&self, call: PassedCall, position: usize) -> bool {
        self.is_visible_temporary(&call.arguments[position].value) && self.lends(call, position)
    }

    fn is_visible_temporary(&self, value: &TypedExpr) -> bool {
        !value.is_place() && !self.plain.include(value)
    }

    fn lends(&self, call: PassedCall, position: usize) -> bool {
        let borrow = call.arguments[position].borrow;
        matches!(borrow, Borrow::Shared | Borrow::Mutable) || !self.taken.include(call, position)
    }
}

#[cfg(test)]
mod tests {
    use super::VisibleDrops;
    use crate::types::{PassedCall, TypedProgramFixture};

    struct DropFixture;

    impl DropFixture {
        const DECLARATIONS: &str = "
            (deftype file (rust \"std::fs::File\"))
            (defstruct guard :name string :id int)
            (impl destructor guard (drop (g) (println (:name g))))
            (defstruct holder :inner guard :id int)
            (type made (fn () guard))
            (defn made () (->guard :name (str \"a\") :id 1))
            (type held (fn () holder))
            (defn held () (->holder :inner (made) :id 1))
            (type opened (fn () file))
            (def opened (rust \"std::fs::File::open(\\\"a\\\").unwrap()\" (fn () file)))
            (type id-of (fn ((ref guard)) int))
            (defn id-of (g) (:id g))
            (type id-in (fn ((ref guard)) (ref int)))
            (defn id-in (g) (ref (:id g)))
            (type file-id (fn ((ref file)) int))
            (defn file-id (_f) 1)
            (type text-length (fn ((ref string)) int))
            (defn text-length (text) (len text))
            (type taken (fn (guard) int))
            (defn taken (g) (:id g))
            (type twice (fn (int) int))
            (defn twice (n) (* n 2))
            (type apply (fn ((ref (fn (int) int))) int))
            (defn apply (_f) 1)
            (type apply-held (fn ((ref (option (fn (int) int)))) int))
            (defn apply-held (_f) 1)
            (type adder (fn (int) (fn (int) int)))
            (defn adder (n) (fn (x) (+ x n)))
            (type adder-of (fn ((ref guard)) (fn (int) int)))
            (defn adder-of (g) (local n (:id g)) (fn (x) (+ x n)))
            (type label (fn () string))
            (defn label () (str \"a\"))
            (type held-id (fn (holder) int))
            (defn held-id (h) (:id h))
            (def taken-by-path (rust \"taken\" (fn (guard) int)))
            (type checked (fn (int) (option int)))
            (defn checked (n) (some n))
            (def read-id (rust \"{0}.id\" (fn (guard) int)))
            (def borrowed-id (rust \"id_of({&0})\" (fn (guard) int)))
            (type shown (fn ((ref guard) int) int))
            (defn shown (_g n) n)
            (type listed (fn ((vec guard) int) int))
            (defn listed (gs _n) (len gs))
            (type paired (fn ((pair guard int) int) int))
            (defn paired (_p n) n)
            (type stepped (fn (int int) int))
            (defn stepped (_a n) n)";

        fn follows(callee: &str, argument: &str) -> bool {
            Self::finds(callee, argument, |drops, call| {
                drops.follow_argument(call, 0)
            })
        }

        fn occurs(argument: &str) -> bool {
            Self::finds("stepped", argument, |drops, call| {
                drops.occur_in_argument(call, 0)
            })
        }

        fn finds(
            callee: &str,
            argument: &str,
            search: impl Fn(&VisibleDrops, PassedCall) -> bool,
        ) -> bool {
            let fixture = TypedProgramFixture::new(&format!(
                "{} (type probe (fn ((ref guard) (vec int)) (option int)))
                 (defn probe (lent xs) (local lent-guard (made)) (local add-one (adder 1)) (local n ({callee} {argument} 1)) (some n))
                 (defn main ())",
                Self::DECLARATIONS
            ));
            let call = PassedCall::of(fixture.last_let_value("probe")).expect("a call");
            search(&VisibleDrops::new(fixture.program()), call)
        }
    }

    #[test]
    fn a_lent_guard_drops_visibly() {
        for argument in [
            "(id-of (ref (made)))",
            "(id-of (made))",
            "(twice (id-of (ref (made))))",
            "(+ 1 (id-of (ref (made))))",
            "(:id (made))",
            "(:id (:inner (held)))",
            "(deref (id-in (ref (made))))",
            "(match (id-of (ref (made))) (1 2) (_ 3))",
            "(match (some (made)) ((some g) (:id g)) (none 0))",
            "(try (checked (id-of (ref (made)))))",
            "(read-id (made))",
            "(borrowed-id (made))",
            "(file-id (ref (opened)))",
            "(apply (ref (adder 1)))",
            "(apply-held (ref (some add-one)))",
            "((adder-of (ref (made))) 1)",
            "(held-id (assoc (held) :id 3))",
            "(apply (ref (fn (n) (+ n (:id lent-guard)))))",
        ] {
            assert!(DropFixture::follows("stepped", argument), "{argument}");
        }
        assert!(DropFixture::follows("shown", "(ref (made))"));
        assert!(DropFixture::follows("shown", "(made)"));
    }

    #[test]
    fn a_value_that_the_statement_does_not_drop_is_passed_over() {
        for argument in [
            "1",
            "(len xs)",
            "(id-of lent)",
            "(taken (made))",
            "(taken-by-path (made))",
            "(text-length (ref (str \"a\")))",
            "(text-length (ref (label)))",
            "(count (filter (iter xs) (fn (n) (> (deref n) 1))))",
            "(do (id-of (ref (made))))",
            "(if (> (id-of (ref (made))) 1) (id-of (ref (made))) 2)",
            "(match (id-of (ref (made))) (n (+ n 1)))",
            "((fn (n) n) 1)",
            "(apply (ref twice))",
            "(apply (ref (fn (n) (+ n (len xs)))))",
            "(apply-held (ref (some twice)))",
        ] {
            assert!(!DropFixture::follows("stepped", argument), "{argument}");
        }
        assert!(!DropFixture::follows("listed", "(vec (made))"));
        assert!(!DropFixture::follows("paired", "(pair (made) 1)"));
        assert!(!DropFixture::follows("shown", "lent"));
    }

    #[test]
    fn a_guard_occurs_inside_a_form_that_drops_it() {
        for argument in [
            "(id-of (ref (made)))",
            "(do (id-of (ref (made))))",
            "(do (println (id-of (ref (made)))) 1)",
            "(do (local n (id-of (ref (made)))) n)",
            "(if (> (id-of (ref (made))) 1) 1 2)",
            "(if (> (len xs) 1) (id-of (ref (made))) 2)",
            "(match (id-of (ref (made))) (n (+ n 1)))",
            "(match (pair 1 2) ((pair a b) (+ a (+ b (id-of (ref (made)))))))",
            "(match (len xs) (1 (id-of (ref (made)))) (_ 3))",
            "(twice (do (id-of (ref (made)))))",
            "((fn (n) (+ n (id-of (ref (made))))) 1)",
            "(do (local g (made)) (id-of (ref g)))",
            "(do (local g (made)) (id-of g))",
            "(if (> (len xs) 1) (do (local g lent-guard) (id-of g)) 2)",
            "(match lent-guard (g (id-of g)))",
            "(match (pair (made) 1) ((pair g n) (+ n (id-of g))))",
        ] {
            assert!(DropFixture::occurs(argument), "{argument}");
        }
        for argument in [
            "(do (println (len xs)) (taken (made)))",
            "(if (> (len xs) 1) (text-length (ref (str \"a\"))) 2)",
            "(match (id-of lent) (n (+ n 1)))",
            "(do (local g lent) (local t (str \"a\")) (+ (len t) (id-of g)))",
        ] {
            assert!(!DropFixture::occurs(argument), "{argument}");
        }
    }
}
