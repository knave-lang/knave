use super::called_templates::CalledTemplates;
use super::generic_callees::GenericCallees;
use super::generic_positions::GenericPositions;
use super::template_links::TemplateLinks;
use super::whole_generics::WholeGenerics;
use crate::types::{TypedDefinition, TypedExpr, TypedExprKind, TypedLeaf};

pub(super) struct CalleeSignature<'c> {
    callees: &'c GenericCallees<'c>,
    callee: &'c TypedExpr,
}

impl<'c> CalleeSignature<'c> {
    pub(super) fn new(callees: &'c GenericCallees<'c>, callee: &'c TypedExpr) -> Self {
        Self { callees, callee }
    }

    pub(super) fn with_positions<T>(&self, read: impl FnOnce(Option<&GenericPositions>) -> T) -> T {
        if let Some(links) = self.links() {
            return read(Some(&links.positions()));
        }
        match &self.callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(binding)) => {
                read(self.callees.positions_of(*binding).as_deref())
            }
            TypedExprKind::Leaf(TypedLeaf::Rust(template)) => {
                read(GenericPositions::of_written_type(&template.type_expr).as_ref())
            }
            _ => read(None),
        }
    }

    pub(super) fn whole_generics(&self) -> WholeGenerics {
        (self.links().map(|links| links.whole_generics()))
            .or_else(|| {
                let scheme = &self.definition()?.scheme;
                WholeGenerics::of_function(&scheme.params, &scheme.body)
            })
            .unwrap_or_default()
    }

    fn links(&self) -> Option<TemplateLinks> {
        let templates = CalledTemplates::new(self.callees.program(), self.callees.plan());
        let template = templates.of(self.callee)?;
        TemplateLinks::of(&template.template, self.callee.ty.parameters()?.len())
    }

    pub(super) fn is_stated(&self) -> bool {
        self.definition().is_some()
    }

    fn definition(&self) -> Option<&TypedDefinition> {
        match self.callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(binding)) => {
                self.callees.plan().definition(binding)
            }
            _ => None,
        }
    }

    pub(super) fn has_a_receiver(&self) -> bool {
        let methods = self.callees.program().declarations.traits().methods();
        matches!(&self.callee.kind, TypedExprKind::Leaf(TypedLeaf::Global(binding))
            if methods.get(binding).is_some_and(|method| method.receiver.is_some()))
    }
}
