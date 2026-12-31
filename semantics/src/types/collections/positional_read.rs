use std::rc::Rc;

use super::collection_assumption::CollectionAssumption;
use crate::core::{Expr, FieldLabel, FieldSpelling, PairPosition, WritingModule};
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::problems::TypeProblems;
use crate::types::rust_types::RustTypeTable;
use crate::types::ty::Type;
use crate::types::typed::{TypedExpr, TypedExprKind, TypedStructExpr};

pub struct PositionalRead {
    position: PairPosition,
    span: Span,
}

pub struct PairPart {
    part: Type,
    label: FieldLabel,
    owned: bool,
}

impl PairPart {
    pub fn read(self, pair: TypedExpr, holds_copy: impl Fn(&Type) -> bool) -> TypedExpr {
        let span = self.label.span;
        let ty = if self.owned || holds_copy(&self.part) {
            self.part
        } else {
            Type::shared(self.part)
        };
        let kind = TypedExprKind::Struct(TypedStructExpr::Field(Box::new(pair), self.label));
        TypedExpr { kind, ty, span }
    }
}

impl PositionalRead {
    pub fn first(span: Span) -> Self {
        let position = PairPosition::First;
        Self { position, span }
    }

    pub fn second(span: Span) -> Self {
        let position = PairPosition::Second;
        Self { position, span }
    }

    pub fn span(&self) -> Span {
        self.span
    }

    pub fn slice_assumption(&self) -> CollectionAssumption {
        CollectionAssumption::PairPartCollection(self.position)
    }

    pub fn reader<'e>(&self, arguments: &'e [Expr]) -> Result<&'e Expr, Diagnostic> {
        match arguments {
            [reader] => Ok(reader),
            _ => Err(TypeProblems::wrong_argument_count(
                1,
                arguments.len(),
                self.span,
            )),
        }
    }

    pub fn pair_part(&self, value: &Type, types: &RustTypeTable) -> Option<PairPart> {
        let mut referent = value;
        while let Type::Ref(_, inner) | Type::Mut(_, inner) = referent {
            referent = inner;
        }
        match referent {
            Type::Named(pair, parts) if Some(*pair) == types.pair_binding() => Some(PairPart {
                part: self.position.part_of(parts)?.clone(),
                label: self.label(),
                owned: !matches!(value, Type::Ref(..) | Type::Mut(..)),
            }),
            _ => None,
        }
    }

    fn label(&self) -> FieldLabel {
        FieldLabel {
            name: Rc::from(self.position.index().to_string()),
            span: self.span,
            spelling: FieldSpelling::Pair(self.position),
            written_in: WritingModule::default(),
        }
    }
}
