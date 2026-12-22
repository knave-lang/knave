use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::NeedTarget;
use crate::source::Span;
use crate::types::ty::{GenericId, Type};

#[derive(Clone)]
pub(super) struct Need {
    target: NeedTarget,
    ty: Type,
    site: Span,
    argument_sites: Rc<[Span]>,
}

impl Need {
    pub(super) fn at(site: Span, target: NeedTarget, ty: Type) -> Self {
        Self {
            target,
            ty,
            site,
            argument_sites: Rc::default(),
        }
    }

    pub(super) fn with_argument_sites(self, argument_sites: Rc<[Span]>) -> Self {
        Self {
            argument_sites,
            ..self
        }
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

    pub(super) fn site(&self) -> Span {
        self.site
    }

    pub(super) fn site_of_argument(&self, position: usize) -> Span {
        self.argument_sites
            .get(position)
            .copied()
            .unwrap_or(self.site)
    }
}
