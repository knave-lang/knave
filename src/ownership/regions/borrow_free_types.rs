use rustc_hash::FxHashSet;

use super::user_bindings::UserBindings;
use crate::core::{BindingId, PrimitiveType};
use crate::types::{Type, TypedProgram};

pub struct BorrowFreeTypes<'p> {
    program: &'p TypedProgram,
}

impl<'p> BorrowFreeTypes<'p> {
    pub fn of(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub fn admit(&self, ty: &Type) -> bool {
        self.admit_within(ty, &mut FxHashSet::default())
    }

    fn admit_within(&self, ty: &Type, visiting: &mut FxHashSet<BindingId>) -> bool {
        match ty {
            Type::Primitive(primitive) => *primitive != PrimitiveType::Str,
            Type::Generic(_) => true,
            Type::Named(owner, arguments) => {
                (arguments.iter()).all(|argument| self.admit_within(argument, visiting))
                    && self.admit_definition(*owner, visiting)
            }
            _ => false,
        }
    }

    fn admit_definition(&self, owner: BindingId, visiting: &mut FxHashSet<BindingId>) -> bool {
        if !visiting.insert(owner) {
            return true;
        }
        let admitted = self.owns_its_items(owner)
            || (self.declared_parts(owner))
                .is_some_and(|parts| parts.iter().all(|part| self.admit_within(part, visiting)));
        visiting.remove(&owner);
        admitted
    }

    fn owns_its_items(&self, owner: BindingId) -> bool {
        let rust_types = self.program.declarations.types().rust_types();
        rust_types.is_vector(owner)
            || rust_types.is_box(owner)
            || rust_types.maps().kind(owner).is_some()
    }

    fn declared_parts(&self, owner: BindingId) -> Option<Vec<&'p Type>> {
        let types = self.program.declarations.types();
        if let Some(definition) = types.structs().get(owner) {
            return Some(definition.fields.iter().map(|(_, field)| field).collect());
        }
        let definition = types.enums().get(owner)?;
        let is_rust_of_the_user =
            definition.rust.is_some() && UserBindings::of(self.program).contain(owner);
        (!is_rust_of_the_user).then(|| definition.payload_types().collect())
    }
}

#[cfg(test)]
mod tests {
    use super::BorrowFreeTypes;
    use crate::ownership::lambda_source::LambdaSource;

    struct TypeFixture;

    impl TypeFixture {
        const DECLARATIONS: &'static str = r#"
(deftype pairs (rust "std::slice::Iter<'_, i64>"))
(defenum order (rust "std::cmp::Ordering") less equal greater)
(deftrait shape (area (fn ((ref self)) int)))
(defstruct bag :items (vec int) :name string)
(defstruct view :items (ref (vec int)))
(defstruct holder :act (fn (int) int))
(defstruct (cell a) :item a)
(defstruct tree :label int :children (vec tree))
(defenum answer (yes int) no)
(defenum borrowed (kept (ref (vec int))) gone)"#;

        fn admits(ty: &str) -> bool {
            let source = LambdaSource::new(&format!(
                "{}\n(def made (rust \"unused\" (fn () {ty})))\n(defn main ()\n  (local found (made)))",
                Self::DECLARATIONS
            ));
            BorrowFreeTypes::of(source.program()).admit(&source.bound("found").ty)
        }

        fn admits_the_parameter_of_a_function() -> bool {
            let source = LambdaSource::new(
                "(type kept (where (a) (fn (a) a)))\n(defn kept (x) (local found x) found)\n(defn main () (println (kept 1)))",
            );
            BorrowFreeTypes::of(source.program()).admit(&source.bound("found").ty)
        }
    }

    #[test]
    fn a_type_that_owns_all_it_holds_is_borrow_free() {
        for ty in [
            "int",
            "f64",
            "bool",
            "char",
            "unit",
            "string",
            "(option int)",
            "(result int string)",
            "(pair int string)",
            "(vec (vec int))",
            "(box int)",
            "(hash-map int string)",
            "(sorted-map int string)",
            "bag",
            "(cell int)",
            "tree",
            "answer",
        ] {
            assert!(TypeFixture::admits(ty), "{ty}");
        }
    }

    #[test]
    fn a_type_that_can_hold_a_borrow_is_not_borrow_free() {
        for ty in [
            "(ref (vec int))",
            "(mut (vec int))",
            "str",
            "(option str)",
            "(iterator int)",
            "(fn (int) int)",
            "(box shape)",
            "(box (slice int))",
            "pairs",
            "order",
            "view",
            "holder",
            "(cell (box shape))",
            "borrowed",
            "(result int view)",
            "(pair int (box shape))",
            "(vec (iterator int))",
            "(hash-map int (box shape))",
        ] {
            assert!(!TypeFixture::admits(ty), "{ty}");
        }
    }

    #[test]
    fn a_type_parameter_is_borrow_free() {
        assert!(TypeFixture::admits_the_parameter_of_a_function());
    }
}
