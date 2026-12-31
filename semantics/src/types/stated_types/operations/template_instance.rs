use rustc_hash::FxHashMap;

use crate::core::{BindingId, TypeBinder, TypeExpr, TypeExprKind};
use crate::types::stated_types::holes::{BoundLink, LinkedType, OpenTypes, TypeHoles, TypeLink};
use crate::types::ty::Type;

pub(super) struct TemplateInstance<'t> {
    binders: &'t [TypeBinder],
    holes: FxHashMap<BindingId, Type>,
}

impl<'t> TemplateInstance<'t> {
    pub(super) fn of(
        (binders, body): (&'t [TypeBinder], &TypeExpr),
        ty: &Type,
        open: &mut OpenTypes,
    ) -> Type {
        let mut instance = Self {
            binders,
            holes: FxHashMap::default(),
        };
        let mut known = FxHashMap::default();
        instance.bind(body, ty, &mut known);
        for binder in binders {
            instance.holes.insert(binder.variable, open.holes.hole());
        }
        instance.link(&known, open);
        instance.open((body, ty), &mut open.holes)
    }

    fn link(&self, known: &FxHashMap<BindingId, Type>, open: &mut OpenTypes) {
        for binder in self.binders {
            for bound in &binder.bounds {
                let (Some(implementor), Some(written)) =
                    (known.get(&binder.variable), &bound.argument)
                else {
                    continue;
                };
                let argument = match self.variable(written) {
                    Some(variable) => known.get(&variable).cloned(),
                    None => open
                        .links
                        .lone_argument(bound.binding, implementor, &mut open.holes),
                };
                if let Some(known) = argument {
                    let opened = self.open((written, &known), &mut open.holes);
                    open.links.add(TypeLink::Bound(BoundLink {
                        implementor: LinkedType {
                            opened: self.holes[&binder.variable].clone(),
                            known: implementor.clone(),
                        },
                        rust_trait: bound.binding,
                        argument: LinkedType { opened, known },
                    }));
                }
            }
        }
    }

    fn bind(&self, written: &TypeExpr, ty: &Type, bound: &mut FxHashMap<BindingId, Type>) {
        if let Some(variable) = self.variable(written) {
            bound.entry(variable).or_insert_with(|| ty.clone());
            return;
        }
        for (written, ty) in Self::shared_parts(written, ty).into_iter().zip(ty.parts()) {
            self.bind(written, ty, bound);
        }
    }

    fn open(&self, (written, ty): (&TypeExpr, &Type), holes: &mut TypeHoles) -> Type {
        if let Some(variable) = self.variable(written) {
            return self.holes[&variable].clone();
        }
        if matches!(written.kind(), TypeExprKind::Hole) {
            return holes.hole();
        }
        let mut parts = Self::shared_parts(written, ty).into_iter();
        ty.map_parts(|part| match parts.next() {
            Some(written) => self.open((written, part), holes),
            None => part.clone(),
        })
    }

    fn shared_parts<'w>(written: &'w TypeExpr, ty: &Type) -> Vec<&'w TypeExpr> {
        match (written.kind(), ty) {
            (TypeExprKind::Named(written, _), Type::Named(named, _)) if written != named => {
                Vec::new()
            }
            _ => written.parts(),
        }
    }

    fn variable(&self, written: &TypeExpr) -> Option<BindingId> {
        let TypeExprKind::Named(named, _) = written.kind() else {
            return None;
        };
        (self.binders.iter().map(|binder| binder.variable)).find(|variable| variable == named)
    }
}
