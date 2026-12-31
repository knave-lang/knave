use crate::core::{BindingId, ItemKind};
use crate::expand::Program;
use crate::source::Span;

#[derive(Default)]
pub(in crate::types) struct ErrorSites {
    definitions: Vec<(BindingId, Span)>,
    declarations: Vec<Span>,
}

impl ErrorSites {
    pub(in crate::types) fn of(program: &Program) -> Self {
        let mut sites = Self::default();
        for item in program.modules.iter().flat_map(|module| &module.items) {
            match &item.kind {
                ItemKind::Def(binding, _) | ItemKind::Signature(binding, _) => {
                    sites.definitions.push((*binding, item.span));
                }
                ItemKind::Impl(_, implementor, associated, _) => {
                    let associated = associated.iter().map(|assigned| assigned.value.span());
                    sites.declarations.push(implementor.span());
                    sites.declarations.extend(associated);
                }
                _ => sites.declarations.push(item.span),
            }
        }
        sites
    }

    pub(in crate::types) fn definitions_holding(&self, error: Span) -> Option<Vec<BindingId>> {
        if self.declarations.iter().any(|site| site.contains(error)) {
            return None;
        }
        let holding = (self.definitions.iter()).filter(|(_, site)| site.contains(error));
        let bindings: Vec<BindingId> = holding.map(|(binding, _)| *binding).collect();
        (!bindings.is_empty()).then_some(bindings)
    }
}
