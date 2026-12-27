use super::declarations::TypeDeclarations;
use super::fields::AccessStep;
use super::negative_index_literals::NegativeIndexLiterals;
use super::rust_types::RustTypeTable;
use super::synthetic_template::SyntheticTemplate;
use super::template_signature::TemplateSignature;
use super::templates::TemplateBorrows;
use super::typed::{TypedArgument, TypedExpr, TypedExprKind, TypedLeaf};
use crate::core::RustTemplate;
use crate::diagnostic::Diagnostics;

pub(super) struct IndexChecks<'t> {
    templates: &'t TemplateBorrows,
    rust_types: &'t RustTypeTable,
}

impl<'t> IndexChecks<'t> {
    pub(super) fn new(templates: &'t TemplateBorrows, types: &'t TypeDeclarations) -> Self {
        Self {
            templates,
            rust_types: &types.rust_types,
        }
    }

    pub(super) fn problems(&self, expr: &TypedExpr) -> Diagnostics {
        match &expr.kind {
            TypedExprKind::Call(callee, arguments) => self.negative_literals(callee, arguments),
            TypedExprKind::Assign(assignment) => {
                let path = assignment.keyed_path();
                NegativeIndexLiterals::in_values(
                    (path.steps().iter().filter_map(AccessStep::index)).map(|index| &index.value),
                )
            }
            TypedExprKind::Assoc(_, path, _) => {
                NegativeIndexLiterals::in_values(path.steps().iter().filter_map(AccessStep::index))
            }
            TypedExprKind::Leaf(TypedLeaf::Rust(template))
                if !SyntheticTemplate::builds(template) =>
            {
                self.signature_problems(expr, template)
            }
            _ => Diagnostics::default(),
        }
    }

    fn negative_literals(&self, callee: &TypedExpr, arguments: &[TypedArgument]) -> Diagnostics {
        self.templates
            .conversions(callee)
            .map_or_else(Diagnostics::default, |conversions| {
                NegativeIndexLiterals::new(&conversions).problems(arguments)
            })
    }

    fn signature_problems(&self, leaf: &TypedExpr, template: &RustTemplate) -> Diagnostics {
        self.templates
            .conversions(leaf)
            .map_or_else(Diagnostics::default, |conversions| {
                TemplateSignature::new(template, self.rust_types.option_binding(), leaf.span)
                    .index_problems(&conversions)
            })
    }
}
