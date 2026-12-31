use crate::core::BindingId;
use crate::types::{
    PreludeBindings, TypedDefinition, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram,
};

#[derive(Clone, Copy)]
pub struct UserRust<'p> {
    program: &'p TypedProgram,
}

impl<'p> UserRust<'p> {
    pub fn of(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub fn implements(&self, function: &TypedExpr) -> bool {
        self.defines_template(function)
            || self.writes_template(function)
            || self.declares_the_trait_of(function)
    }

    fn declares_the_trait_of(&self, function: &TypedExpr) -> bool {
        let methods = self.program.declarations.traits().methods();
        match function.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(binding, _)) => {
                (methods.trait_defining(binding)).is_some_and(|declared| self.names_trait(declared))
            }
            _ => false,
        }
    }

    pub fn names_type(&self, binding: BindingId) -> bool {
        let rust_types = self.program.declarations.types().rust_types();
        rust_types.get(binding).is_some() && self.writes(binding)
    }

    pub fn writes_the_value_of(&self, definition: &TypedDefinition) -> bool {
        matches!(
            definition.value.kind,
            TypedExprKind::Leaf(TypedLeaf::Rust(_))
        ) && self.writes(definition.binding)
            && !self.declares_method(definition.binding)
    }

    pub(super) fn defines_template(&self, function: &TypedExpr) -> bool {
        match function.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(binding, _)) => {
                self.program.templates.borrows.is_template(function)
                    && self.writes(binding)
                    && !self.declares_method(binding)
            }
            _ => false,
        }
    }

    pub(super) fn names_trait(&self, binding: BindingId) -> bool {
        let written_in_knave = self.program.declarations.traits().definitions();
        !(written_in_knave.iter()).any(|definition| definition.binding == binding)
            && self.writes(binding)
    }

    fn declares_method(&self, binding: BindingId) -> bool {
        let methods = self.program.declarations.traits().methods();
        methods.trait_defining(binding).is_some()
    }

    pub(super) fn writes_template(&self, function: &TypedExpr) -> bool {
        matches!(function.kind, TypedExprKind::Leaf(TypedLeaf::Rust(_)))
            && (self.program.macros).is_template_of_the_program(function.span)
    }

    fn writes(&self, binding: BindingId) -> bool {
        !PreludeBindings::new(self.program).include(binding)
    }
}

#[cfg(test)]
mod tests {
    use super::UserRust;
    use crate::typed_fixtures::TypedProgramFixture;
    use crate::types::Type;

    struct RustTypeFixture;

    impl RustTypeFixture {
        fn is_named_by_the_program(value_type: &str) -> bool {
            let typed = TypedProgramFixture::new(&format!(
                r#"(deftype file (rust "std::fs::File"))
                   (type hold (fn ((ref {value_type})) unit))
                   (defn hold (value) (do))
                   (defn main ())"#
            ));
            let hold = &typed.definition_value("hold").ty;
            let held = &hold.parameters().expect("the definition is a function")[0];
            let Type::Named(binding, _) = held.referent() else {
                panic!("the parameter has a named type");
            };
            UserRust::of(typed.program()).names_type(*binding)
        }
    }

    #[test]
    fn a_rust_type_of_the_program_is_user_rust() {
        assert!(RustTypeFixture::is_named_by_the_program("file"));
    }

    #[test]
    fn a_rust_type_of_the_prelude_is_not_user_rust() {
        assert!(!RustTypeFixture::is_named_by_the_program("duration"));
    }
}
