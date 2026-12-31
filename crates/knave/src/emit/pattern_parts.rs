use super::pattern_place::PatternPlace;
use crate::core::Literal;
use crate::types::{PatternPartTypes, Type, TypedPattern, TypedPatternKind, TypedProgram};

pub struct PatternParts<'t> {
    patterns: &'t [TypedPattern],
    types: Vec<Type>,
    whole: PatternPlace<'t>,
}

impl<'t> PatternParts<'t> {
    pub fn new(program: &TypedProgram, pattern: &'t TypedPattern, whole: PatternPlace<'t>) -> Self {
        let patterns: &[TypedPattern] = match &pattern.kind {
            TypedPatternKind::Variant(_, parts) | TypedPatternKind::Struct(_, parts) => parts,
            _ => &[],
        };
        let types = (whole.named_type())
            .filter(|_| patterns.iter().any(Self::depends_on_place))
            .map_or_else(Vec::new, |(_, arguments)| {
                PatternPartTypes::new(program).of(pattern, arguments)
            });
        Self {
            patterns,
            types,
            whole,
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = (&TypedPattern, PatternPlace<'_>)> {
        (self.patterns.iter().enumerate()).map(|(index, pattern)| {
            let place = (self.types.get(index)).map_or(self.whole, |ty| self.whole.part(ty));
            (pattern, place)
        })
    }

    fn depends_on_place(part: &TypedPattern) -> bool {
        matches!(
            part.kind,
            TypedPatternKind::Variant(..)
                | TypedPatternKind::Struct(..)
                | TypedPatternKind::Literal(Literal::String(_), _)
                | TypedPatternKind::Literal(Literal::Number(_), Type::Generic(_))
        )
    }
}
