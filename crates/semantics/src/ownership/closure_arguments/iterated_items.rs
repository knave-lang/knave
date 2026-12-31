use crate::types::{Pipelines, Type};

#[derive(Clone, Copy)]
pub struct IteratedItems<'p> {
    pipelines: Pipelines<'p>,
}

impl<'p> IteratedItems<'p> {
    pub fn new(pipelines: Pipelines<'p>) -> Self {
        Self { pipelines }
    }

    pub fn exist_in(&self, ty: &Type) -> bool {
        self.pipelines.holds_an_iterator(ty)
    }

    pub fn borrow_from_the_source(&self, ty: &Type) -> bool {
        if let Some(item) = self.pipelines.yielded_item(ty) {
            return Self::is_a_lent_element(item);
        }
        match ty {
            Type::Named(_, arguments) => arguments
                .iter()
                .all(|argument| self.borrow_from_the_source(argument)),
            Type::Ref(_, inner) | Type::Mut(_, inner) => self.borrow_from_the_source(inner),
            _ => true,
        }
    }

    fn is_a_lent_element(item: &Type) -> bool {
        matches!(item, Type::Ref(_, element) if !element.is_held_as_view())
    }
}

#[cfg(test)]
mod tests {
    use super::IteratedItems;
    use crate::typed_fixtures::TypedProgramFixture;
    use crate::types::{Pipelines, Type};

    struct TaggedFixture {
        fixture: TypedProgramFixture,
    }

    impl TaggedFixture {
        fn new() -> Self {
            Self {
                fixture: TypedProgramFixture::new(
                    r#"(deftype (tagged tag (item yielded)) (rust "impl Tagged<{0}, Item = {1}>"))
                       (type lent (fn ((tagged bool (ref int))) int))
                       (defn lent (items) 1)
                       (type owned (fn ((tagged (ref int) int)) int))
                       (defn owned (items) 1)"#,
                ),
            }
        }

        fn parameter_borrows_from_the_source(&self, function: &str) -> bool {
            let Type::Function(_, parameters, _) = &self.fixture.definition_value(function).ty
            else {
                panic!("`{function}` is a function");
            };
            let types = self.fixture.program().declarations.types();
            IteratedItems::new(Pipelines::new(types.rust_types()))
                .borrow_from_the_source(&parameters[0])
        }
    }

    #[test]
    fn only_the_yielded_parameter_decides_whether_items_are_lent() {
        let fixture = TaggedFixture::new();
        assert!(fixture.parameter_borrows_from_the_source("lent"));
        assert!(!fixture.parameter_borrows_from_the_source("owned"));
    }
}
