use crate::core::BindingId;
use crate::ownership::kept_borrows::KeptBorrows;
use crate::types::{DeclaredTypes, Type, TypedExpr, TypedProgram};

pub struct SideBySideBorrows<'p> {
    program: &'p TypedProgram,
    declared: DeclaredTypes<'p>,
}

impl KeptBorrows for SideBySideBorrows<'_> {
    fn part_keeps_every_borrow(&self, part: &Type, whole: &Type) -> bool {
        let held = self.count(whole);
        held <= Self::ALONE || self.count(part) >= held
    }

    fn result_before_coercion<'e>(&self, callee: &'e TypedExpr) -> Option<&'e Type> {
        callee.ty.function_result()
    }
}

impl<'p> SideBySideBorrows<'p> {
    const ALONE: usize = 1;

    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            declared: DeclaredTypes::new(program.declarations.types()),
        }
    }

    fn count(&self, ty: &Type) -> usize {
        match ty {
            Type::Ref(_, inner) | Type::Mut(_, inner) => self.count(inner).max(1),
            Type::Named(binding, arguments) => {
                let in_arguments: usize =
                    arguments.iter().map(|argument| self.count(argument)).sum();
                self.lifetime_parameters(*binding) + in_arguments
            }
            Type::Function(..) => 1,
            _ => usize::from(self.declared.is_held_as_view(ty)),
        }
    }

    fn lifetime_parameters(&self, binding: BindingId) -> usize {
        let types = self.program.declarations.types();
        let written = (types.structs().get(binding).map(|found| &found.lifetimes))
            .or_else(|| types.enums().get(binding).map(|found| &found.lifetimes))
            .map_or(0, Vec::len);
        written.max(usize::from(self.program.has_lifetime_parameter(binding)))
    }
}

#[cfg(test)]
mod tests {
    use super::{KeptBorrows, SideBySideBorrows};
    use crate::ownership::lambda_source::LambdaSource;

    struct BorrowsFixture {
        source: LambdaSource,
    }

    impl BorrowsFixture {
        fn new() -> Self {
            Self {
                source: LambdaSource::new(
                    "(defstruct car :make str)\n\n(defn main ()\n  (local text \"Leaf\")\n  (local texts (vec text))\n  (local lent (ref texts))\n  (local both (pair text \"Golf\"))\n  (local dated (pair text 2019))\n  (local year 2019)\n  (local car (->car \"Leaf\"))\n  (local shown (fn () (println text)))\n  (local kept (pair shown text))\n  (println (len lent) (second both) (second dated) (:make car))\n  (shown))",
                ),
            }
        }

        fn keeps(&self, part: &str, whole: &str) -> bool {
            SideBySideBorrows::new(self.source.program()).part_keeps_every_borrow(
                &self.source.binder(part).ty,
                &self.source.binder(whole).ty,
            )
        }
    }

    #[test]
    fn a_part_keeps_every_borrow_of_a_value_that_holds_one() {
        let fixture = BorrowsFixture::new();
        assert!(fixture.keeps("text", "texts"));
        assert!(fixture.keeps("text", "lent"));
        assert!(fixture.keeps("text", "dated"));
        assert!(fixture.keeps("text", "car"));
        assert!(fixture.keeps("year", "dated"));
    }

    #[test]
    fn a_part_loses_a_borrow_that_is_held_beside_it() {
        let fixture = BorrowsFixture::new();
        assert!(!fixture.keeps("text", "both"));
        assert!(!fixture.keeps("text", "kept"));
        assert!(!fixture.keeps("shown", "kept"));
    }
}
