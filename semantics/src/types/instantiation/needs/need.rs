use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::{NeedSite, NeedTarget};
use crate::source::Span;
use crate::types::ty::{GenericId, Type};
use crate::types::typed::TypedExpr;

#[derive(Clone)]
pub(in crate::types::instantiation) struct Need {
    target: NeedTarget,
    ty: Type,
    site: NeedSite,
    argument_sites: Rc<[Span]>,
}

impl Need {
    pub(in crate::types::instantiation) fn of(
        used: &TypedExpr,
        site: NeedSite,
        argument_sites: Rc<[Span]>,
    ) -> Option<Self> {
        Some(Self {
            target: NeedTarget::named_by(used)?,
            ty: used.ty.clone(),
            site,
            argument_sites,
        })
    }

    pub(in crate::types::instantiation) fn give_type(&mut self, ty: Type) {
        self.ty = ty;
    }

    pub(in crate::types::instantiation) fn substituted(
        &self,
        replacements: &FxHashMap<GenericId, Type>,
    ) -> Self {
        Self {
            target: self.target.clone(),
            ty: self.ty.substitute(replacements),
            site: self.site,
            argument_sites: Rc::clone(&self.argument_sites),
        }
    }

    pub(in crate::types::instantiation) fn target(&self) -> &NeedTarget {
        &self.target
    }

    pub(in crate::types::instantiation) fn ty(&self) -> &Type {
        &self.ty
    }

    pub(in crate::types::instantiation) fn site(&self) -> NeedSite {
        self.site
    }

    pub(in crate::types::instantiation) fn site_of_argument(&self, position: usize) -> Span {
        self.argument_sites
            .get(position)
            .copied()
            .unwrap_or(self.site.call)
    }
}
