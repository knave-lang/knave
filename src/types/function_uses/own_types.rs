use crate::core::{Literal, TypeExprKind};
use crate::types::definition_table::DefinitionTable;
use crate::types::ty::{Scheme, Type};
use crate::types::typed::{
    TypedArgument, TypedControl, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram,
};

pub(in crate::types) struct OwnTypes<'t> {
    definitions: DefinitionTable<'t>,
}

impl<'t> OwnTypes<'t> {
    pub(in crate::types) fn new(typed: &'t TypedProgram) -> Self {
        Self {
            definitions: DefinitionTable::of(typed),
        }
    }

    pub(super) fn include(&self, value: &TypedExpr) -> bool {
        match &value.kind {
            TypedExprKind::Leaf(TypedLeaf::Literal(Literal::Number(_))) => false,
            TypedExprKind::Leaf(_) => !self.is_generic(value),
            TypedExprKind::Call(callee, arguments) if self.is_generic(callee) => {
                self.include_one_of(arguments)
            }
            TypedExprKind::Variant(_, payloads, _) => {
                (payloads.iter()).any(|payload| self.include(payload))
            }
            TypedExprKind::Control(control) => self.include_result_of(control),
            _ => true,
        }
    }

    fn include_one_of(&self, arguments: &[TypedArgument]) -> bool {
        (arguments.iter()).any(|argument| self.include(&argument.value))
    }

    fn include_result_of(&self, control: &TypedControl) -> bool {
        match control {
            TypedControl::Block(block) => self.include_tail(block.tail()),
            TypedControl::If(_, then, otherwise) => self.include(then) || self.include(otherwise),
            TypedControl::Match(matched) => {
                (matched.arms.iter()).any(|arm| self.include_tail(arm.body.tail()))
            }
        }
    }

    fn include_tail(&self, tail: Option<&TypedExpr>) -> bool {
        tail.is_none_or(|tail| self.include(tail))
    }

    fn is_generic(&self, leaf: &TypedExpr) -> bool {
        if let TypedExprKind::Leaf(TypedLeaf::Rust(template)) = &leaf.kind {
            return matches!(template.type_expr.kind(), TypeExprKind::Where(..));
        }
        (self.definitions.called_definition(leaf))
            .is_some_and(|definition| Self::has_generic_result(&definition.scheme))
    }

    fn has_generic_result(scheme: &Scheme) -> bool {
        let given = match &scheme.body {
            Type::Function(_, _, result) => result,
            value => value,
        };
        (scheme.params.iter()).any(|param| given.mentions(param.id))
    }
}
