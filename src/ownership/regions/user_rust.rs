use crate::core::BindingId;
use crate::modules::ModuleSources;
use crate::source::Span;
use crate::types::{TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};

#[derive(Clone, Copy)]
pub(super) struct UserRust<'p> {
    program: &'p TypedProgram,
}

impl<'p> UserRust<'p> {
    pub(super) fn of(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub(super) fn names_type(&self, binding: BindingId) -> bool {
        let rust_types = self.program.declarations.types().rust_types();
        rust_types.get(binding).is_some() && self.is_written_by_the_user(binding)
    }

    pub(super) fn defines_template(&self, function: &TypedExpr) -> bool {
        match function.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(binding)) => {
                self.program.template_borrows.is_template(function)
                    && self.is_written_by_the_user(binding)
                    && !self.declares_method(binding)
            }
            _ => false,
        }
    }

    fn declares_method(&self, binding: BindingId) -> bool {
        let methods = self.program.declarations.traits().methods();
        methods.trait_defining(binding).is_some()
    }

    pub(super) fn writes_called_template(&self, callee: &TypedExpr, call: Span) -> bool {
        let is_built_by_a_macro = callee.span == call;
        !is_built_by_a_macro && self.writes_template(callee)
    }

    pub(super) fn writes_template(&self, function: &TypedExpr) -> bool {
        matches!(&function.kind, TypedExprKind::Leaf(TypedLeaf::Rust(template))
            if template.has_written_type())
    }

    fn is_written_by_the_user(&self, binding: BindingId) -> bool {
        let defining = self.program.bindings.get(binding).kind().defining_module();
        (self.program.modules.iter())
            .find(|module| Some(module.id) == defining)
            .is_some_and(|module| !ModuleSources::is_prelude(&module.path))
    }
}
