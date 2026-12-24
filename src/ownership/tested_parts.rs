use rustc_hash::FxHashSet;

use crate::core::{BindingId, Literal, PrimitiveType};
use crate::types::{
    Destructors, PatternPartTypes, Type, TypedMatch, TypedPattern, TypedPatternKind, TypedProgram,
};

pub(super) struct TestedParts<'a> {
    program: &'a TypedProgram,
    destroyed: FxHashSet<BindingId>,
}

impl<'a> TestedParts<'a> {
    pub(super) fn hold_the_whole_value(matched: &TypedMatch) -> bool {
        (matched.arms.iter()).any(|arm| matches!(arm.pattern.kind, TypedPatternKind::Bind(_)))
    }

    pub(super) fn move_in(matched: &TypedMatch, program: &'a TypedProgram) -> bool {
        (matched.arms.iter()).any(|arm| Self::opens_a_part(&arm.pattern))
            && Self::new(program).are_taken_by(matched)
    }

    fn opens_a_part(pattern: &TypedPattern) -> bool {
        match &pattern.kind {
            TypedPatternKind::Wildcard => false,
            _ if pattern.boxed => true,
            TypedPatternKind::Bind(_) => false,
            TypedPatternKind::Literal(literal, ty) => Self::is_owned_text(literal, ty),
            TypedPatternKind::Variant(_, parts) | TypedPatternKind::Struct(_, parts) => {
                parts.iter().any(Self::opens_a_part)
            }
        }
    }

    fn is_owned_text(literal: &Literal, ty: &Type) -> bool {
        matches!(literal, Literal::String(_))
            && matches!(ty, Type::Primitive(PrimitiveType::String))
    }

    fn new(program: &'a TypedProgram) -> Self {
        Self {
            program,
            destroyed: Destructors::new(program.declarations.traits()).types(),
        }
    }

    fn are_taken_by(&self, matched: &TypedMatch) -> bool {
        (matched.arms.iter()).any(|arm| self.takes(&arm.pattern, &matched.value.ty))
    }

    fn takes(&self, pattern: &TypedPattern, place: &Type) -> bool {
        if place.is_reference() || !Self::opens_a_part(pattern) {
            return false;
        }
        match (&pattern.kind, place) {
            (
                TypedPatternKind::Variant(_, parts) | TypedPatternKind::Struct(_, parts),
                Type::Named(owner, arguments),
            ) if !pattern.boxed => {
                let types = PatternPartTypes::new(self.program).of(pattern, arguments);
                !self.destroyed.contains(owner)
                    && (parts.iter().zip(&types)).any(|(part, ty)| self.takes(part, ty))
            }
            _ => true,
        }
    }
}
