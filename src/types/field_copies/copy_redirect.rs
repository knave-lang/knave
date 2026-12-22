use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::copy_fit::CopyFit;
use super::copy_sites::CopySites;
use crate::core::BindingId;
use crate::types::program_definitions::ProgramDefinitions;
use crate::types::ty::Type;
use crate::types::typed::{TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};

type Site = (BindingId, Type);

pub(super) struct CopyRedirect {
    copies: FxHashMap<Site, BindingId>,
}

impl CopyRedirect {
    pub(super) fn of(program: &TypedProgram) -> Self {
        let fit = CopyFit::new(program);
        let sites = ProgramDefinitions::new(program)
            .iter()
            .flat_map(|caller| CopySites::of(&caller.value));
        let copies = sites.filter_map(|(callee, site)| {
            Some(((callee, site.clone()), fit.copy_at(callee, site)?))
        });
        Self {
            copies: copies.collect(),
        }
    }

    pub(super) fn apply(&self, expr: &mut TypedExpr) {
        match &mut expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(binding)) => {
                self.redirect(binding, &expr.ty);
            }
            TypedExprKind::Fn(lambda) => {
                if let Some(wrapped) = &mut Rc::make_mut(lambda).wraps {
                    self.redirect(&mut wrapped.binding, &wrapped.ty);
                }
            }
            _ => {}
        }
        for child in expr.children_mut() {
            self.apply(child);
        }
    }

    fn redirect(&self, binding: &mut BindingId, site: &Type) {
        if let Some(copy) = self.copies.get(&(*binding, site.clone())) {
            *binding = *copy;
        }
    }
}
