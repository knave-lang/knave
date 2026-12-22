use std::rc::Rc;

use rustc_hash::FxHashMap;

use crate::core::{BindingId, RustTemplate};
use crate::source::Span;
use crate::types::ty::{GenericId, Type};
use crate::types::typed::{TypedExpr, TypedExprKind, TypedLeaf};

#[derive(Clone)]
pub(super) enum NeedTarget {
    Definition(BindingId),
    Template(Rc<RustTemplate>),
    Trait(BindingId),
}

impl NeedTarget {
    pub(super) fn named_by(expr: &TypedExpr) -> Option<Self> {
        match &expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(binding)) => Some(Self::Definition(*binding)),
            TypedExprKind::Leaf(TypedLeaf::Rust(template)) => {
                Some(Self::Template(Rc::clone(template)))
            }
            TypedExprKind::TraitObject(_, trait_binding) => Some(Self::Trait(*trait_binding)),
            _ => None,
        }
    }
}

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
