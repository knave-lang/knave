use crate::ownership::promoted_constants::PromotedConstants;
use crate::types::{
    DefinitionTable, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram, TypedStructExpr,
};

pub struct ComputedValues<'p> {
    definitions: DefinitionTable<'p>,
    constants: PromotedConstants<'p>,
}

impl<'p> ComputedValues<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            definitions: DefinitionTable::of(program),
            constants: PromotedConstants::new(program),
        }
    }

    pub fn include(&self, value: &TypedExpr) -> bool {
        match &value.kind {
            TypedExprKind::Call(callee, _) if self.runs_a_function(callee) => true,
            TypedExprKind::Call(callee, arguments)
                if matches!(callee.kind, TypedExprKind::Leaf(_)) =>
            {
                self.constants.never_promote_a_call_of(callee)
                    || (arguments.iter()).any(|argument| self.is_part_computed(&argument.value))
            }
            TypedExprKind::Struct(TypedStructExpr::New(_, fields)) => {
                fields.iter().any(|(_, field)| self.is_part_computed(field))
            }
            TypedExprKind::Variant(_, payloads, _) => payloads
                .iter()
                .any(|payload| self.is_part_computed(payload)),
            _ => false,
        }
    }

    fn is_part_computed(&self, part: &TypedExpr) -> bool {
        matches!(part.kind, TypedExprKind::Leaf(TypedLeaf::Local(_))) || self.include(part)
    }

    fn runs_a_function(&self, callee: &TypedExpr) -> bool {
        (self.definitions.called_definition(callee))
            .is_some_and(|definition| definition.with_lambda().is_some())
    }
}
