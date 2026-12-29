use rustc_hash::FxHashSet;

use crate::core::{BindingId, RustDrop};
use crate::types::declarations::TypeDeclarations;
use crate::types::{RustType, Type, TypedProgram};

pub struct PossibleBorrows<'p> {
    types: &'p TypeDeclarations,
    may_hide_in: fn(&RustType) -> bool,
}

impl<'p> PossibleBorrows<'p> {
    pub fn beside_a_temporary(program: &'p TypedProgram) -> Self {
        Self {
            types: program.declarations.types(),
            may_hide_in: |rust_type| rust_type.drop == RustDrop::Unstated,
        }
    }

    pub fn in_a_temporary(program: &'p TypedProgram) -> Self {
        Self {
            types: program.declarations.types(),
            may_hide_in: RustType::names_a_borrow,
        }
    }

    pub fn occur_in(&self, ty: &Type) -> bool {
        self.occur_beyond(ty, &mut FxHashSet::default())
    }

    fn occur_beyond(&self, ty: &Type, visited: &mut FxHashSet<BindingId>) -> bool {
        match ty {
            Type::Primitive(_) | Type::Generic(_) => false,
            Type::Named(binding, arguments) => {
                (arguments.iter()).any(|argument| self.occur_beyond(argument, visited))
                    || visited.insert(*binding) && self.occur_in_definition(*binding, visited)
            }
            Type::Ref(..)
            | Type::Mut(..)
            | Type::Function(..)
            | Type::TraitObject(_)
            | Type::Var(_) => true,
        }
    }

    fn occur_in_definition(&self, binding: BindingId, visited: &mut FxHashSet<BindingId>) -> bool {
        (self.types.rust_types().get(binding)).is_some_and(self.may_hide_in)
            || (self.types.structs().get(binding)).is_some_and(|definition| {
                (definition.fields.iter()).any(|(_, field)| self.occur_beyond(field, visited))
            })
            || (self.types.enums().get(binding)).is_some_and(|definition| {
                (definition.payload_types()).any(|payload| self.occur_beyond(payload, visited))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::PossibleBorrows;
    use crate::typed_fixtures::TypedProgramFixture;

    #[derive(Default)]
    struct BorrowFixture<'t> {
        beside_a_temporary: Vec<&'t str>,
        in_a_temporary: Vec<&'t str>,
    }

    impl<'t> BorrowFixture<'t> {
        fn found_in(value_types: &[&'t str]) -> Self {
            let mut found = Self::default();
            for value_type in value_types {
                found.judge(value_type);
            }
            found
        }

        fn judge(&mut self, value_type: &'t str) {
            let fixture = TypedProgramFixture::new(&format!(
                "(use kernel rust-trait)
                 (deftrait drawn (draw (fn ((ref self)) int)))
                 (deftype ticket (rust \"std::thread::ThreadId\"))
                 (deftype guard (rust \"std::sync::MutexGuard<'static, i64>\"))
                 (deftype seat (rust \"(&std::cell::RefCell<i64>, i64)\"))
                 (deftype (cache item) (rust \"Vec<{{0}}>\") (str \"Vec<&'a str>\"))
                 (rust-trait duplicate \"Copy\" (requires clone) ticket)
                 (defstruct point :x int :label string)
                 (defstruct (labeled item) :label string :item item)
                 (defstruct view :shown (ref str))
                 (defstruct admission :ticket ticket)
                 (defenum shape (circle float) empty)
                 (defenum seen (shown (ref str)) nothing)
                 (defenum chain (link (box chain)) done)
                 (type hold (where (item) (fn ({value_type} (ref item)) unit)))
                 (defn hold (value item) (do))
                 (defn main ())"
            ));
            let hold = &fixture.definition_value("hold").ty;
            let ty = &hold.parameters().expect("the definition is a function")[0];
            if PossibleBorrows::beside_a_temporary(fixture.program()).occur_in(ty) {
                self.beside_a_temporary.push(value_type);
            }
            if PossibleBorrows::in_a_temporary(fixture.program()).occur_in(ty) {
                self.in_a_temporary.push(value_type);
            }
        }
    }

    #[test]
    fn a_value_of_known_parts_holds_no_borrow() {
        let found = BorrowFixture::found_in(&[
            "int",
            "string",
            "item",
            "point",
            "(labeled int)",
            "shape",
            "chain",
            "(vec string)",
            "(option (pair int string))",
        ]);
        assert_eq!(found.beside_a_temporary, Vec::<&str>::new());
        assert_eq!(found.in_a_temporary, Vec::<&str>::new());
    }

    #[test]
    fn a_reference_a_function_and_a_trait_object_may_hold_a_borrow() {
        let borrowing = [
            "(ref int)",
            "(mut int)",
            "(fn () int)",
            "(box drawn)",
            "view",
            "seen",
            "(labeled (ref int))",
            "(vec (ref str))",
        ];
        let found = BorrowFixture::found_in(&borrowing);
        assert_eq!(found.beside_a_temporary, borrowing);
        assert_eq!(found.in_a_temporary, borrowing);
    }

    #[test]
    fn a_rust_type_of_the_program_may_hide_a_borrow_beside_a_temporary() {
        let rust_types = ["ticket", "guard", "seat", "admission", "(vec ticket)"];
        let found = BorrowFixture::found_in(&rust_types);
        assert_eq!(found.beside_a_temporary, rust_types);
    }

    #[test]
    fn a_rust_type_in_a_temporary_holds_a_borrow_when_its_text_names_one() {
        let found = BorrowFixture::found_in(&[
            "ticket",
            "guard",
            "seat",
            "admission",
            "(vec seat)",
            "(cache int)",
            "(iterator int)",
        ]);
        let named = ["seat", "(vec seat)", "(cache int)", "(iterator int)"];
        assert_eq!(found.in_a_temporary, named);
    }
}
