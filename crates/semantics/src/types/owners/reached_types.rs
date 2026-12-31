use rustc_hash::FxHashSet;

use super::known_parts::KnownParts;
use crate::types::{Declarations, Type};

pub struct ReachedTypes<'p> {
    parts: KnownParts<'p>,
}

impl<'p> ReachedTypes<'p> {
    pub fn new(declarations: &'p Declarations) -> Self {
        Self {
            parts: KnownParts::new(declarations),
        }
    }

    pub fn of(&self, ty: &Type) -> Option<FxHashSet<Type>> {
        let mut reached = FxHashSet::default();
        (self.reaches_only_known(ty, &mut reached)).then_some(reached)
    }

    fn reaches_only_known(&self, ty: &Type, reached: &mut FxHashSet<Type>) -> bool {
        let already_reached = !reached.insert(ty.clone());
        already_reached
            || (self.parts.of(ty)).is_some_and(|parts| {
                (parts.iter()).all(|part| self.reaches_only_known(part, reached))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::ReachedTypes;
    use crate::typed_fixtures::TypedProgramFixture;
    use crate::types::TypeDisplay;

    struct ReachedFixture;

    impl ReachedFixture {
        fn reached(value_type: &str) -> Option<Vec<String>> {
            let typed = TypedProgramFixture::new(&format!(
                r#"(deftrait drawn (draw (fn ((ref self)) int)))
                   (deftype file (rust "std::fs::File"))
                   (defstruct point :x int :label string)
                   (defstruct archive :name string :source file)
                   (defenum shape (circle float) (named :title string) empty)
                   (defenum numbers (cons int (box numbers)) done)
                   (defenum (nested item) (deeper (box (nested (vec item)))) (innermost item))
                   (type hold (where (item) (fn ({value_type} (ref item)) unit)))
                   (defn hold (value other) (do))
                   (defn main ())"#
            ));
            let program = typed.program();
            let hold = &typed.definition_value("hold").ty;
            let held = &hold.parameters().expect("the definition is a function")[0];
            let display = TypeDisplay::new(&program.bindings, &program.generics).outside_messages();
            let reached = ReachedTypes::new(&program.declarations).of(held)?;
            let mut shown: Vec<_> = reached.iter().map(|ty| display.show(ty)).collect();
            shown.sort();
            Some(shown)
        }

        fn assert_reached(value_type: &str, expected: &[&str]) {
            let reached = Self::reached(value_type).expect("each type is known");
            assert_eq!(reached, expected, "{value_type}");
        }
    }

    #[test]
    fn a_type_without_parts_reaches_itself() {
        ReachedFixture::assert_reached("int", &["int"]);
        ReachedFixture::assert_reached("item", &["item"]);
    }

    #[test]
    fn a_borrow_reaches_its_value() {
        ReachedFixture::assert_reached("(ref int)", &["(ref int)", "int"]);
        ReachedFixture::assert_reached("(mut int)", &["(mut int)", "int"]);
    }

    #[test]
    fn a_struct_reaches_its_fields() {
        ReachedFixture::assert_reached("point", &["int", "point", "str"]);
    }

    #[test]
    fn an_enum_reaches_its_payloads() {
        ReachedFixture::assert_reached("shape", &["float", "shape", "str"]);
    }

    #[test]
    fn a_collection_reaches_its_items() {
        ReachedFixture::assert_reached("(vec point)", &["(vec point)", "int", "point", "str"]);
    }

    #[test]
    fn a_recursive_type_reaches_itself_once() {
        ReachedFixture::assert_reached("numbers", &["(box numbers)", "int", "numbers"]);
    }

    #[test]
    fn a_type_that_can_hold_an_unseen_value_has_no_known_set() {
        for value_type in [
            "file",
            "archive",
            "(ref file)",
            "(fn () int)",
            "(box drawn)",
        ] {
            assert_eq!(ReachedFixture::reached(value_type), None, "{value_type}");
        }
    }

    #[test]
    fn a_type_that_nests_in_itself_without_end_has_no_known_set() {
        assert_eq!(ReachedFixture::reached("(nested int)"), None);
    }
}
