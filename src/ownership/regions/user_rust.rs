use crate::core::BindingId;
use crate::modules::ModuleSources;
use crate::types::{TypedDefinition, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};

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
                self.program.template_borrows.is_template(function)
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
            && (self.program.forms.macros).is_template_of_the_program(function.span)
    }

    fn writes(&self, binding: BindingId) -> bool {
        let defining = self.program.bindings.get(binding).kind().defining_module();
        (self.program.modules.iter())
            .find(|module| Some(module.id) == defining)
            .is_none_or(|module| !ModuleSources::is_prelude(&module.path))
    }
}
