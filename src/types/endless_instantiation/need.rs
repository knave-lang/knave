use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::NeedTarget;
use crate::source::Span;
use crate::types::ty::{GenericId, Type};
use crate::types::typed::TypedExpr;

#[derive(Clone)]
pub(super) struct Need {
    target: NeedTarget,
    ty: Type,
    site: NeedSite,
    argument_sites: Rc<[Span]>,
}

#[derive(Clone, Copy)]
pub(super) struct NeedSite {
    pub(super) call: Span,
    pub(super) named_at: Span,
}

impl Need {
    pub(super) fn of(used: &TypedExpr, site: Span, argument_sites: Rc<[Span]>) -> Option<Self> {
        Some(Self {
            target: NeedTarget::named_by(used)?,
            ty: used.ty.clone(),
            site: NeedSite {
                call: site,
                named_at: used.span,
            },
            argument_sites,
        })
    }

    pub(super) fn give_type(&mut self, ty: Type) {
        self.ty = ty;
    }

    pub(super) fn substituted(&self, replacements: &FxHashMap<GenericId, Type>) -> Self {
        Self {
            target: self.target.clone(),
            ty: self.ty.substitute(replacements),
            site: self.site,
            argument_sites: Rc::clone(&self.argument_sites),
        }
    }

    pub(super) fn target(&self) -> &NeedTarget {
        &self.target
    }

    pub(super) fn ty(&self) -> &Type {
        &self.ty
    }

    pub(super) fn site(&self) -> NeedSite {
        self.site
    }

    pub(super) fn site_of_argument(&self, position: usize) -> Span {
        self.argument_sites
            .get(position)
            .copied()
            .unwrap_or(self.site.call)
    }
}
