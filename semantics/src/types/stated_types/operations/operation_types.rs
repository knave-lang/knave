use rustc_hash::FxHashMap;

use super::signature_opening::SignatureOpening;
use super::template_instance::TemplateInstance;
use crate::core::{BindingId, RustTemplate, TypeExprKind};
use crate::types::stated_types::holes::{
    BoundLink, LinkedType, OpenTypes, ReceiverLink, TypeHoles, TypeLink,
};
use crate::types::stated_types::stating_rules::StatingRules;
use crate::types::ty::{GenericId, Scheme, Type};
use crate::types::{SchemeBindings, TypedExpr};

pub(in crate::types::stated_types) struct OperationTypes<'r, R> {
    rules: &'r R,
}

impl<'r, R: StatingRules> OperationTypes<'r, R> {
    pub(in crate::types::stated_types) fn new(rules: &'r R) -> Self {
        Self { rules }
    }

    pub(in crate::types::stated_types) fn of_definition(
        &self,
        binding: BindingId,
        named: &TypedExpr,
        open: &mut OpenTypes,
    ) -> Type {
        match self.rules.definition(binding) {
            Some(definition) if let Some(template) = definition.template_with_a_type_left_out() => {
                Self::of_template((template, &named.ty), open)
            }
            Some(definition) if !definition.scheme.params.is_empty() => {
                self.instance_of(&definition.scheme, named, open)
            }
            _ => named.ty.clone(),
        }
    }

    fn instance_of(&self, scheme: &Scheme, named: &TypedExpr, open: &mut OpenTypes) -> Type {
        let known = Self::known_variables(scheme, named, &mut open.holes);
        let opened: FxHashMap<GenericId, Type> = (known.iter())
            .map(|(variable, known)| {
                let written = self.rules.writes_type_argument(named, *variable);
                let opened = if written {
                    known.clone()
                } else {
                    open.holes.hole()
                };
                (*variable, opened)
            })
            .collect();
        open.type_arguments.add(named.span, &opened);
        Self::link_bounds(scheme, (&opened, &known), open);
        scheme.body.substitute(&opened)
    }

    fn link_bounds(
        scheme: &Scheme,
        (opened, known): (&FxHashMap<GenericId, Type>, &FxHashMap<GenericId, Type>),
        open: &mut OpenTypes,
    ) {
        for param in &scheme.params {
            for bound in &param.bounds {
                if let Some(argument) = &bound.argument {
                    open.links.add(TypeLink::Bound(BoundLink {
                        implementor: LinkedType {
                            opened: opened[&param.id].clone(),
                            known: known[&param.id].clone(),
                        },
                        rust_trait: bound.binding,
                        argument: LinkedType {
                            opened: argument.substitute(opened),
                            known: argument.substitute(known),
                        },
                    }));
                }
            }
        }
    }

    fn known_variables(
        scheme: &Scheme,
        named: &TypedExpr,
        holes: &mut TypeHoles,
    ) -> FxHashMap<GenericId, Type> {
        let mut known = SchemeBindings::new(scheme).by_generic(&named.ty);
        for param in &scheme.params {
            known.entry(param.id).or_insert_with(|| holes.hole());
        }
        known
    }

    pub(in crate::types::stated_types) fn of_template(
        (template, ty): (&RustTemplate, &Type),
        open: &mut OpenTypes,
    ) -> Type {
        match template.type_expr.kind() {
            TypeExprKind::Hole => Self::of_method(ty, open),
            TypeExprKind::Where(binders, body) => TemplateInstance::of((binders, body), ty, open),
            _ if RustTemplate::has_a_type_left_out_of(&template.type_expr) => {
                TemplateInstance::of((&[], &template.type_expr), ty, open)
            }
            _ => ty.clone(),
        }
    }

    fn of_method(ty: &Type, open: &mut OpenTypes) -> Type {
        let opened = SignatureOpening::default().open(ty, &mut open.holes);
        if let Some([receiver, ..]) = opened.parameters() {
            open.links.add(TypeLink::Receiver(ReceiverLink {
                receiver: receiver.clone(),
                signature: LinkedType {
                    opened: opened.clone(),
                    known: ty.clone(),
                },
            }));
        }
        opened
    }
}
