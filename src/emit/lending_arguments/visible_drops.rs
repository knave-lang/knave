use super::plain_values::PlainValues;
use super::taken_arguments::TakenArguments;
use crate::types::{
    Borrow, PassedCall, TypedControl, TypedExpr, TypedExprKind, TypedProgram, TypedStructExpr,
};

pub(super) struct VisibleDrops<'p> {
    program: &'p TypedProgram,
    plain: PlainValues<'p>,
    taken: TakenArguments<'p>,
    counted: Box<dyn Fn(&TypedExpr) -> bool + 'p>,
}

impl<'p> VisibleDrops<'p> {
    pub(super) fn new(program: &'p TypedProgram) -> Self {
        Self::among(program, |_| true)
    }

    pub(super) fn among(
        program: &'p TypedProgram,
        counted: impl Fn(&TypedExpr) -> bool + 'p,
    ) -> Self {
        Self {
            program,
            plain: PlainValues::new(program),
            taken: TakenArguments::new(program),
            counted: Box::new(counted),
        }
    }

    pub(super) fn follow_argument(&self, call: PassedCall, position: usize) -> bool {
        let value = &call.arguments[position].value;
        self.follow(value) || self.is_visible_temporary(value) && self.lends(call, position)
    }

    fn follow(&self, value: &TypedExpr) -> bool {
        if let Some(call) = PassedCall::of(value) {
            return self.follow_read(call.callee)
                || (0..call.arguments.len()).any(|position| self.follow_argument(call, position));
        }
        match &value.kind {
            TypedExprKind::Fn(_)
            | TypedExprKind::Control(TypedControl::Block(_) | TypedControl::If(..)) => false,
            TypedExprKind::Control(TypedControl::Match(matched)) => {
                matched.sole_sure_arm(self.program).is_none() && self.follow_read(&matched.value)
            }
            TypedExprKind::Borrow(..)
            | TypedExprKind::Struct(TypedStructExpr::Field(..) | TypedStructExpr::Update(..)) => {
                (value.children().into_iter()).any(|part| self.follow_read(part))
            }
            _ => (value.children().into_iter()).any(|part| self.follow(part)),
        }
    }

    fn follow_read(&self, value: &TypedExpr) -> bool {
        self.is_visible_temporary(value) || self.follow(value)
    }

    fn is_visible_temporary(&self, value: &TypedExpr) -> bool {
        !value.is_place() && !self.plain.include(value) && (self.counted)(value)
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
            let fixture = TypedProgramFixture::new(&format!(
                "{} (type probe (fn ((ref guard) (vec int)) (option int)))
                 (defn probe (lent xs) (local lent-guard (made)) (local add-one (adder 1)) (local n ({callee} {argument} 1)) (some n))
                 (defn main ())",
                Self::DECLARATIONS
            ));
            let call = PassedCall::of(fixture.last_let_value("probe")).expect("a call");
            VisibleDrops::new(fixture.program()).follow_argument(call, 0)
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
}
