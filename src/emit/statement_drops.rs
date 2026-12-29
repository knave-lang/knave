use crate::ownership::regions::UserRust;
use crate::types::owners::PlainDrop;
use crate::types::{TypedExpr, TypedExprKind, TypedProgram};

pub struct StatementDrops<'p> {
    plain_drop: PlainDrop<'p>,
    user_rust: UserRust<'p>,
}

impl<'p> StatementDrops<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            plain_drop: PlainDrop::new(program),
            user_rust: UserRust::of(program),
        }
    }

    pub fn have_no_effect_after(&self, value: &TypedExpr) -> bool {
        self.plain_drop.is_plain(&value.ty)
    }

    pub fn may_have_an_effect_within(&self, value: &TypedExpr) -> bool {
        if matches!(value.kind, TypedExprKind::Leaf(_)) {
            return self.user_rust.implements(value);
        }
        !self.plain_drop.is_plain(&value.ty)
            || (value.children().into_iter()).any(|part| self.may_have_an_effect_within(part))
    }
}

#[cfg(test)]
mod tests {
    use super::StatementDrops;
    use crate::emit::test_program::TestProgram;

    struct DropFixture;

    impl DropFixture {
        const DEFINITIONS: &str = "
            (defstruct noisy :name string)
            (impl destructor noisy (drop (self) (println (:name self))))
            (type named (fn (int) noisy))
            (defn named (n) (->noisy :name (str n)))
            (type size-of (fn ((ref noisy)) int))
            (defn size-of (held) (len (:name held)))
            (def shown (rust \"{0}.to_string()\" (fn (int) string)))";

        fn answer(value: &str, question: impl Fn(&StatementDrops, &TestProgram) -> bool) -> bool {
            let source = format!(
                "{}\n(defn main ()\n (local n 1)\n (local kept (named n))\n (local held {value}))",
                Self::DEFINITIONS
            );
            let program = TestProgram::new(source.leak());
            question(&StatementDrops::new(program.program()), &program)
        }

        fn may_have_an_effect_within(value: &str) -> bool {
            Self::answer(value, |drops, program| {
                drops.may_have_an_effect_within(program.last_let_value("main"))
            })
        }

        fn has_no_effect_after(value: &str) -> bool {
            Self::answer(value, |drops, program| {
                drops.have_no_effect_after(program.last_let_value("main"))
            })
        }
    }

    #[test]
    fn a_text_drops_with_no_effect() {
        assert!(DropFixture::has_no_effect_after("(str n)"));
    }

    #[test]
    fn a_struct_with_a_destructor_drops_with_an_effect() {
        assert!(!DropFixture::has_no_effect_after("(named n)"));
    }

    #[test]
    fn a_plain_value_of_plain_parts_has_no_effect_within() {
        assert!(!DropFixture::may_have_an_effect_within("(str (+ n 1))"));
        assert!(!DropFixture::may_have_an_effect_within(
            "(str (size-of kept))"
        ));
    }

    #[test]
    fn a_part_with_a_destructor_may_have_an_effect_within() {
        assert!(DropFixture::may_have_an_effect_within(
            "(str (size-of (named n)))"
        ));
    }

    #[test]
    fn a_template_of_the_program_may_have_an_effect_within() {
        assert!(DropFixture::may_have_an_effect_within("(shown n)"));
    }
}
