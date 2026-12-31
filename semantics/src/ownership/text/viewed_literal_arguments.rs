use std::rc::Rc;

use rustc_hash::FxHashMap;

use crate::core::{BindingId, OwnedTextLiteral, ParsedTemplate, RustTemplate};
use crate::types::{Borrow, Type, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf};

pub struct ViewedLiteralArguments<'v> {
    positions: &'v FxHashMap<BindingId, Vec<usize>>,
}

impl<'v> ViewedLiteralArguments<'v> {
    pub fn new(positions: &'v FxHashMap<BindingId, Vec<usize>>) -> Self {
        Self { positions }
    }

    pub fn rewrite(&self, expr: &mut TypedExpr) {
        if let TypedExprKind::Call(callee, arguments) = &mut expr.kind
            && let Some(positions) = self.positions_of(callee)
        {
            (arguments.iter_mut().enumerate())
                .filter(|(position, _)| positions.contains(position))
                .for_each(|(_, argument)| Self::pass_literal(argument));
        }
        for child in expr.children_mut() {
            self.rewrite(child);
        }
    }

    fn positions_of(&self, callee: &TypedExpr) -> Option<&Vec<usize>> {
        let TypedExprKind::Leaf(TypedLeaf::Global(binding, _)) = &callee.kind else {
            return None;
        };
        self.positions.get(binding)
    }

    fn pass_literal(argument: &mut TypedArgument) {
        let TypedExprKind::Call(callee, arguments) = &mut argument.value.kind else {
            return;
        };
        let TypedExprKind::Leaf(TypedLeaf::Rust(template)) = &mut callee.kind else {
            return;
        };
        let Some(literal) = Self::literal_template(template).filter(|_| arguments.is_empty())
        else {
            return;
        };
        *template = Rc::new(literal).into();
        argument.value.ty = Type::str_ref();
        argument.borrow = Borrow::None;
    }

    fn literal_template(template: &RustTemplate) -> Option<RustTemplate> {
        let parsed = ParsedTemplate::parse(&template.template).ok()?;
        let literal = OwnedTextLiteral::of(&parsed)?;
        template.clauses.is_empty().then(|| RustTemplate {
            template: literal.literal().into(),
            ..template.clone()
        })
    }
}
