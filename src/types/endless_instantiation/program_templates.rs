use super::Implementations;
use crate::core::{BindingId, ModuleId, RustTemplate};
use crate::modules::ModuleSources;
use crate::types::ty::Type;
use crate::types::typed::{TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};

#[derive(Clone, Copy)]
pub(super) struct ProgramTemplates<'p> {
    program: &'p TypedProgram,
    implementations: &'p Implementations<'p>,
}

impl<'p> ProgramTemplates<'p> {
    const MEMBER_OF_A_PLACEHOLDER: &'static str = "}.";

    pub(super) fn new(program: &'p TypedProgram, implementations: &'p Implementations<'p>) -> Self {
        Self {
            program,
            implementations,
        }
    }

    pub(super) fn include(&self, function: &TypedExpr) -> bool {
        match &function.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(binding)) => self.define(*binding),
            TypedExprKind::Leaf(TypedLeaf::Rust(template)) => {
                template.has_written_type() && Self::may_drop_a_borrow(function, template)
            }
            _ => false,
        }
    }

    fn define(&self, binding: BindingId) -> bool {
        let entry = self.implementations.entry(binding);
        entry.is_some_and(|entry| {
            let value = &entry.definition.value.kind;
            matches!(value, TypedExprKind::Leaf(TypedLeaf::Rust(_)))
                && !self.is_in_the_prelude(entry.module)
        })
    }

    fn is_in_the_prelude(&self, module: ModuleId) -> bool {
        let mut modules = self.program.modules.iter();
        let declaring = modules.find(|declaring| declaring.id == module);
        declaring.is_some_and(|declaring| ModuleSources::is_prelude(&declaring.path))
    }

    fn may_drop_a_borrow(written: &TypedExpr, template: &RustTemplate) -> bool {
        !Self::is_written_by_a_macro(written, template)
            || Self::reads_a_member(template)
            || Self::returns_a_borrow(written)
    }

    fn is_written_by_a_macro(written: &TypedExpr, template: &RustTemplate) -> bool {
        template.type_expr.span() == written.span
    }

    fn reads_a_member(template: &RustTemplate) -> bool {
        template.template.contains(Self::MEMBER_OF_A_PLACEHOLDER)
    }

    fn returns_a_borrow(written: &TypedExpr) -> bool {
        matches!(&written.ty, Type::Function(_, _, result) if result.is_reference())
    }
}

#[cfg(test)]
mod tests {
    use super::ProgramTemplates;
    use crate::types::endless_instantiation::Implementations;
    use crate::types::typed_program_fixture::TypedProgramFixture;

    struct TemplateFixture;

    impl TemplateFixture {
        const RECEIVING: &str = r#"(rust "{0}.clone()" (where ((a clone)) (fn (a) a)))"#;
        const MOVING: &str = r#"(rust "Some({0})" (where (a) (fn (a) (option a))))"#;

        fn includes_a_written(template: &str) -> bool {
            Self::includes_kept(&format!("(def kept {template})"))
        }

        fn includes_an_expanded(template: &str) -> bool {
            Self::includes_kept(&format!(
                "(defrule expanded (() {template})) (def kept (expanded))"
            ))
        }

        fn includes_kept(source: &str) -> bool {
            let typed = TypedProgramFixture::new(source);
            let implementations = Implementations::new(typed.program());
            ProgramTemplates::new(typed.program(), &implementations)
                .include(typed.definition_value("kept"))
        }
    }

    #[test]
    fn a_template_that_the_program_writes_is_its_own() {
        assert!(TemplateFixture::includes_a_written(
            TemplateFixture::RECEIVING
        ));
        assert!(TemplateFixture::includes_a_written(TemplateFixture::MOVING));
    }

    #[test]
    fn a_template_from_a_macro_is_the_programs_if_it_reads_a_member_of_an_argument() {
        assert!(TemplateFixture::includes_an_expanded(
            TemplateFixture::RECEIVING
        ));
        assert!(!TemplateFixture::includes_an_expanded(
            TemplateFixture::MOVING
        ));
    }

    #[test]
    fn a_function_is_no_template() {
        assert!(!TemplateFixture::includes_kept("(defn kept (x) x)"));
    }
}
