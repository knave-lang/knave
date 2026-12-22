use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::EmittedArguments;
use crate::core::{BindingId, RustTemplate};
use crate::source::Span;
use crate::types::passing::PassedCall;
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

pub(super) struct BodyNeeds<'p> {
    arguments: EmittedArguments<'p>,
    found: Vec<Need>,
}

impl<'p> BodyNeeds<'p> {
    pub(super) fn of(body: &TypedExpr, arguments: EmittedArguments<'p>) -> Vec<Need> {
        let mut needs = Self {
            arguments,
            found: Vec::new(),
        };
        needs.visit(body);
        needs.found
    }

    fn visit(&mut self, expr: &TypedExpr) {
        if let Some(call) = PassedCall::of(expr) {
            self.visit_call(&call, expr.span);
            return;
        }
        self.found.extend(Self::named_by(expr));
        self.visit_all(expr.children());
    }

    fn visit_call(&mut self, call: &PassedCall<'_>, site: Span) {
        match Self::named_by(call.callee) {
            Some(named) => self.found.push(Need {
                ty: self.called_type(call),
                site,
                argument_sites: call
                    .arguments
                    .iter()
                    .map(|argument| argument.value.span)
                    .collect(),
                ..named
            }),
            None => self.visit(call.callee),
        }
        self.visit_all(call.arguments.iter().map(|argument| &argument.value));
    }

    fn visit_all<'e>(&mut self, exprs: impl IntoIterator<Item = &'e TypedExpr>) {
        for expr in exprs {
            self.visit(expr);
        }
    }

    fn called_type(&self, call: &PassedCall<'_>) -> Type {
        let Type::Function(kind, _, result) = &call.callee.ty else {
            return call.callee.ty.clone();
        };
        let arguments = call.arguments.iter();
        let passed = arguments.map(|argument| self.arguments.type_of(argument));
        Type::Function(*kind, passed.collect(), result.clone())
    }

    fn named_by(expr: &TypedExpr) -> Option<Need> {
        let target = NeedTarget::named_by(expr)?;
        let ty = match &expr.kind {
            TypedExprKind::TraitObject(boxed, _) => &boxed.ty,
            _ => &expr.ty,
        };
        Some(Need {
            target,
            ty: ty.clone(),
            site: expr.span,
            argument_sites: Rc::default(),
        })
    }
}
