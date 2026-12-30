use std::iter;

use super::rust_expression::RustExpression;
use super::standard_rust::StandardRust;
use crate::core::{ParsedTemplate, Piece, RustTemplate};
use crate::modules::ModuleSources;
use crate::types::{
    RustDefinedTypes, RustType, TypedDefinition, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram,
};

pub(super) struct RustTexts<'p> {
    program: &'p TypedProgram,
}

impl<'p> RustTexts<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub fn may_name_a_crate(&self) -> bool {
        self.of_a_type_may_name_a_crate()
            || self.of_a_trait_may_name_a_crate()
            || self.of_a_text_view_may_name_a_crate()
            || self.of_an_expression_may_name_a_crate()
    }

    fn of_a_type_may_name_a_crate(&self) -> bool {
        let rust_types = self.program.declarations.types().rust_types();
        (RustDefinedTypes::new(rust_types).all()).any(Self::type_may_name_a_crate)
    }

    fn type_may_name_a_crate(rust_type: &RustType) -> bool {
        let clauses = rust_type.clauses.iter().map(|(_, template)| template);
        iter::once(&rust_type.template)
            .chain(clauses)
            .any(|template| !Self::is_surely_standard(template))
    }

    fn is_surely_standard(template: &ParsedTemplate) -> bool {
        (template.pieces().iter()).all(|piece| match piece {
            Piece::Literal(text) => StandardRust::surely_holds_all_of(text),
            _ => true,
        })
    }

    fn of_a_trait_may_name_a_crate(&self) -> bool {
        let rust_paths = self.program.declarations.traits().rust_paths();
        let mut written = rust_paths.all_written();
        written.any(|path| !StandardRust::surely_holds_all_of(path))
    }

    fn of_a_text_view_may_name_a_crate(&self) -> bool {
        let views = self.program.declarations.types().text_views();
        views.templates().any(Self::template_may_name_a_crate)
    }

    fn of_an_expression_may_name_a_crate(&self) -> bool {
        self.written_definitions()
            .any(|definition| Self::expression_may_name_a_crate(&definition.value))
    }

    fn written_definitions(&self) -> impl Iterator<Item = &'p TypedDefinition> {
        (self.program.modules.iter())
            .filter(|module| !ModuleSources::is_prelude(&module.path))
            .flat_map(|module| &module.definitions)
            .filter(|definition| !self.declares_a_trait_method(definition))
    }

    fn declares_a_trait_method(&self, definition: &TypedDefinition) -> bool {
        let methods = self.program.declarations.traits().methods();
        methods.get(&definition.binding).is_some()
    }

    fn expression_may_name_a_crate(expression: &TypedExpr) -> bool {
        match &expression.kind {
            TypedExprKind::Leaf(TypedLeaf::Rust(template)) => {
                Self::template_may_name_a_crate(template)
            }
            _ => (expression.children().into_iter()).any(Self::expression_may_name_a_crate),
        }
    }

    fn template_may_name_a_crate(template: &RustTemplate) -> bool {
        let clauses = template.stated_clauses().map(|clause| &clause.template);
        iter::once(&template.template)
            .chain(clauses)
            .any(|text| !RustExpression::of(text).is_surely_standard())
    }
}
