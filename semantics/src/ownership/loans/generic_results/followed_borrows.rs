use super::items_of_call_results::ItemsOfCallResults;
use crate::ownership::every_borrow_kept::EveryBorrowKept;
use crate::ownership::instantiated_copies::InstantiatedCopies;
use crate::ownership::kept_borrows::KeptBorrows;
use crate::types::{DeclaredTypes, Type, TypedArgument, TypedBinder, TypedExpr, TypedProgram};

pub struct FollowedBorrows<'p> {
    program: &'p TypedProgram,
    declared: DeclaredTypes<'p>,
    items: ItemsOfCallResults<'p>,
    copy: InstantiatedCopies<'p>,
}

impl<'p> FollowedBorrows<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            declared: DeclaredTypes::new(program.declarations.types()),
            items: ItemsOfCallResults::new(program),
            copy: InstantiatedCopies::new(program),
        }
    }

    fn holds_a_shared_borrow(&self, ty: &Type) -> bool {
        match ty {
            Type::Ref(..) => true,
            Type::Mut(_, inner) => self.holds_a_shared_borrow(inner),
            Type::Named(name, arguments) => {
                self.declared.is_held_as_view(ty)
                    || self.program.definition_holds_borrow(*name)
                    || (arguments.iter()).any(|argument| self.holds_a_shared_borrow(argument))
            }
            _ => self.declared.is_held_as_view(ty),
        }
    }
}

impl KeptBorrows for FollowedBorrows<'_> {
    fn part_keeps_every_borrow(&self, part: &Type, whole: &Type) -> bool {
        EveryBorrowKept.part_keeps_every_borrow(part, whole)
    }

    fn result_before_coercion<'e>(&self, callee: &'e TypedExpr) -> Option<&'e Type> {
        EveryBorrowKept.result_before_coercion(callee)
    }

    fn capture_keeps_a_borrow_of(&self, local: &Type) -> bool {
        !self.holds_a_shared_borrow(local)
    }

    fn copied_capture_keeps_a_borrow_of(&self, local: &Type) -> bool {
        !self.copy.is_copy(local)
    }

    fn written_borrow_keeps_the_loans_of(&self, lent: &TypedExpr) -> bool {
        !self.items.include(lent)
    }

    fn recur_reads(&self, argument: &TypedArgument, name: &TypedBinder) -> bool {
        !argument.passes_local(name.binding)
    }
}

#[cfg(test)]
mod tests {
    use super::{FollowedBorrows, KeptBorrows};
    use crate::typed_fixtures::TypedProgramFixture;
    use crate::types::Type;

    struct CapturedLocal;

    impl CapturedLocal {
        const DECLARATIONS: &str = "
            (defstruct (title 'a) :text (ref 'a str))
            (defstruct number :id int)
            (defstruct note :body string)";

        fn is_lent(ty: &str) -> bool {
            Self::answer(ty, |borrows, local| {
                borrows.capture_keeps_a_borrow_of(local)
            })
        }

        fn is_lent_when_copied(ty: &str) -> bool {
            Self::answer(ty, |borrows, local| {
                borrows.copied_capture_keeps_a_borrow_of(local)
            })
        }

        fn answer(ty: &str, ask: impl Fn(&FollowedBorrows<'_>, &Type) -> bool) -> bool {
            let source = format!("{} (defn probe ((value {ty})) 1)", Self::DECLARATIONS);
            let fixture = TypedProgramFixture::new(&source);
            let borrows = FollowedBorrows::new(fixture.program());
            ask(&borrows, &fixture.lambda("probe").params[0].ty)
        }
    }

    #[test]
    fn a_local_that_owns_its_value_is_lent() {
        for ty in ["int", "string", "(vec int)", "number", "(mut string)"] {
            assert!(CapturedLocal::is_lent(ty), "{ty}");
        }
    }

    #[test]
    fn a_local_that_holds_a_shared_borrow_is_not_lent() {
        for ty in [
            "(ref string)",
            "(option (ref string))",
            "(vec (ref string))",
            "(mut (ref string))",
            "title",
        ] {
            assert!(!CapturedLocal::is_lent(ty), "{ty}");
        }
    }

    #[test]
    fn a_copied_capture_keeps_a_loan_only_of_a_local_that_moves() {
        for ty in ["int", "bool", "(option int)", "number"] {
            assert!(!CapturedLocal::is_lent_when_copied(ty), "{ty}");
        }
        for ty in ["string", "(vec int)", "note", "(mut int)"] {
            assert!(CapturedLocal::is_lent_when_copied(ty), "{ty}");
        }
    }
}
