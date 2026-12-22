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

    pub(super) fn names_a_function(expr: &TypedExpr) -> bool {
        expr.function_value().is_some() && Self::named_by(expr).is_some()
    }
}

#[derive(Clone)]
pub(super) struct Need {
    pub(super) target: NeedTarget,
    pub(super) ty: Type,
    pub(super) site: Span,
    pub(super) argument_sites: Rc<[Span]>,
}

impl Need {
    pub(super) fn substituted(&self, replacements: &FxHashMap<GenericId, Type>) -> Self {
        Self {
            target: self.target.clone(),
            ty: self.ty.substitute(replacements),
            site: self.site,
            argument_sites: Rc::clone(&self.argument_sites),
        }
    }

    pub(super) fn site_of_argument(&self, position: usize) -> Span {
        self.argument_sites
            .get(position)
            .copied()
            .unwrap_or(self.site)
    }
}
