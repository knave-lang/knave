use super::generic_results::LendingTypes;
use super::type_memo::TypeMemo;
use crate::types::{BorrowingTypes, DeclaredTypes, Pipelines, Type, TypedProgram};

pub struct BorrowHoldingTypes<'p> {
    program: &'p TypedProgram,
    pipelines: Pipelines<'p>,
    declared: DeclaredTypes<'p>,
    keeping_a_borrow: TypeMemo,
}

impl<'p> BorrowHoldingTypes<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            pipelines: Pipelines::new(program.declarations.types().rust_types()),
            declared: DeclaredTypes::new(program.declarations.types()),
            keeping_a_borrow: TypeMemo::default(),
        }
    }

    pub fn include(&self, ty: &Type) -> bool {
        self.can_keep_a_closure(ty)
            || self
                .keeping_a_borrow
                .answer(ty, |ty| self.keeps_a_borrow(ty))
    }

    pub fn can_keep_a_closure(&self, ty: &Type) -> bool {
        self.pipelines.may_hold_a_closure(ty)
    }

    pub fn is_a_view(&self, ty: &Type) -> bool {
        self.declared.is_held_as_view(ty)
    }

    fn keeps_a_borrow(&self, ty: &Type) -> bool {
        BorrowingTypes::of(self.program).keeps_borrow(ty) || self.nests_a_view(ty)
    }

    fn nests_a_view(&self, ty: &Type) -> bool {
        self.is_a_view(ty)
            || matches!(ty, Type::Named(_, arguments)
                if arguments.iter().any(|argument| self.nests_a_view(argument)))
    }
}

impl LendingTypes for BorrowHoldingTypes<'_> {
    fn include(&self, ty: &Type) -> bool {
        Self::include(self, ty)
    }

    fn include_behind(&self, referent: &Type) -> bool {
        match referent {
            Type::Ref(..) | Type::Mut(..) => true,
            Type::Named(name, arguments) => {
                self.can_keep_a_closure(referent)
                    || self.program.has_lifetime_parameter(*name)
                    || arguments.iter().any(|argument| self.include(argument))
            }
            _ => self.can_keep_a_closure(referent),
        }
    }

    fn include_apart_from_variables(&self, parameter: &Type) -> bool {
        self.pipelines.is_pipeline(parameter)
            || matches!(parameter, Type::Named(name, _) if self.program.definition_holds_borrow(*name))
    }
}

#[cfg(test)]
mod tests {
    use super::{BorrowHoldingTypes, LendingTypes};
    use crate::typed_fixtures::TypedProgramFixture;
    use crate::types::Type;

    struct WrittenType {
        fixture: TypedProgramFixture,
    }

    impl WrittenType {
        const DECLARATIONS: &str = "
            (defstruct (title 'a) :text (ref 'a str))
            (defstruct number :id int)";

        fn new(ty: &str) -> Self {
            let source = format!("{} (defn probe ((value {ty})) 1)", Self::DECLARATIONS);
            Self {
                fixture: TypedProgramFixture::new(&source),
            }
        }

        fn holding(&self) -> BorrowHoldingTypes<'_> {
            BorrowHoldingTypes::new(self.fixture.program())
        }

        fn ty(&self) -> &Type {
            &self.fixture.lambda("probe").params[0].ty
        }

        fn lends_behind_a_reference(&self) -> bool {
            self.holding().include_behind(self.ty())
        }

        fn lends_apart_from_its_variables(&self) -> bool {
            self.holding().include_apart_from_variables(self.ty())
        }
    }

    #[test]
    fn a_referent_lends_when_a_borrow_or_a_closure_is_in_it() {
        for ty in [
            "(ref string)",
            "(vec (ref string))",
            "(vec (fn (int) int))",
            "(fn (int) int)",
            "(iterator int)",
            "title",
        ] {
            assert!(WrittenType::new(ty).lends_behind_a_reference(), "{ty}");
        }
        for ty in ["string", "(vec int)"] {
            assert!(!WrittenType::new(ty).lends_behind_a_reference(), "{ty}");
        }
    }

    #[test]
    fn an_iterator_and_a_struct_of_a_borrow_lend_apart_from_their_variables() {
        for ty in ["(iterator int)", "title"] {
            assert!(
                WrittenType::new(ty).lends_apart_from_its_variables(),
                "{ty}"
            );
        }
        for ty in ["(vec (ref string))", "number"] {
            assert!(
                !WrittenType::new(ty).lends_apart_from_its_variables(),
                "{ty}"
            );
        }
    }
}
