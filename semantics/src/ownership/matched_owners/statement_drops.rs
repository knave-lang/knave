use crate::ownership::UserRust;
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
    use crate::ownership::OwnershipChecker;
    use crate::typed_fixtures::TypedProgramFixture;

    struct DropFixture;

    impl DropFixture {
        const DEFINITIONS: &str = "
            (defstruct noisy :name string)
            (impl destructor noisy (drop (self) (println (:name self))))
            (type named (fn (int) noisy))
            (defn named (n) (->noisy :name (str n)))
            (type size-of (fn ((ref noisy)) int))
            (defn size-of (held) (len (:name held)))
            (defstruct visit :number int :held noisy)
            (type visited (fn (int) visit))
            (defn visited (n) (->visit :number n :held (named n)))
            (def shown (rust \"{0}.to_string()\" (fn (int) string)))";

        fn may_have_an_effect_within(value: &str) -> bool {
            let source = format!(
                "{}\n(defn main ()\n (local n 1)\n (local kept (named n))\n (local held {value}))",
                Self::DEFINITIONS
            );
            let mut fixture = TypedProgramFixture::new(&source);
            OwnershipChecker::record_regions(fixture.program_mut());
            StatementDrops::new(fixture.program())
                .may_have_an_effect_within(fixture.last_let_value("main"))
        }
    }

    #[test]
    fn a_text_of_a_number_has_no_effect_within() {
        assert!(!DropFixture::may_have_an_effect_within("(str n)"));
    }

    #[test]
    fn a_struct_with_a_destructor_has_an_effect_within() {
        assert!(DropFixture::may_have_an_effect_within("(named n)"));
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
        for value in [
            "(str (size-of (named n)))",
            "(+ 1 (size-of (named n)))",
            "(:number (visited n))",
            "(len (:name (:held (visited n))))",
            "(first (pair n (named n)))",
            "(:number (->visit :number n :held (named n)))",
            "(:number (do (println n) (visited n)))",
            "(:number (if (> n 1) (visited n) (visited 2)))",
            "(:number (match n (1 (visited n)) (_ (visited 2))))",
            "(do (println n) (:number (visited n)))",
            "(if (> n 1) (:number (visited n)) 2)",
            "(do (local held (visited n)) (:number held))",
        ] {
            assert!(DropFixture::may_have_an_effect_within(value), "{value}");
        }
    }

    #[test]
    fn a_template_of_the_program_may_have_an_effect_within() {
        assert!(DropFixture::may_have_an_effect_within("(shown n)"));
    }
}
