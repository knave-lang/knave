use super::held_borrows::HeldBorrows;
use super::linked_literal::LinkedLiteral;
use super::scopes::Scopes;
use crate::core::BindingKind;
use crate::run::pattern::{Pattern, RecordPattern};
use crate::run::problems::UninterpretedForm;
use crate::run::value::Value;
use crate::types::{
    PatternPartTypes, Type, TypedBinder, TypedPattern, TypedPatternKind, TypedProgram, Unborrowed,
};

pub struct PatternLinker<'l> {
    program: &'l TypedProgram,
    scopes: &'l mut Scopes,
}

impl<'l> PatternLinker<'l> {
    pub fn new(program: &'l TypedProgram, scopes: &'l mut Scopes) -> Self {
        Self { program, scopes }
    }

    pub fn link(
        &mut self,
        pattern: &TypedPattern,
        matched: &Type,
    ) -> Result<Pattern, UninterpretedForm> {
        match &pattern.kind {
            TypedPatternKind::Wildcard => Ok(Pattern::Wildcard),
            TypedPatternKind::Bind(binder) => Ok(self.bound(binder, matched)),
            _ => (self.referent(pattern, Unborrowed::of(matched)))
                .map(|referent| Self::followed(matched, referent)),
        }
    }

    fn followed(matched: &Type, referent: Pattern) -> Pattern {
        (0..HeldBorrows::count(matched))
            .fold(referent, |pattern, _| Pattern::Followed(Box::new(pattern)))
    }

    fn referent(
        &mut self,
        pattern: &TypedPattern,
        matched: &Type,
    ) -> Result<Pattern, UninterpretedForm> {
        match &pattern.kind {
            TypedPatternKind::Variant(binding, parts) => {
                let BindingKind::Variant(_, info) = self.program.bindings.get(*binding).kind()
                else {
                    unreachable!("a variant pattern names a variant")
                };
                self.record((info.index, parts), &self.part_types(pattern, matched))
            }
            TypedPatternKind::Struct(_, parts) => self.record(
                (Value::STRUCT_VARIANT, parts),
                &self.part_types(pattern, matched),
            ),
            TypedPatternKind::Literal(literal, ty) => LinkedLiteral::value(literal, ty)
                .map(Pattern::Literal)
                .ok_or(UninterpretedForm::NUMBER_OF_OPEN_TYPE),
            TypedPatternKind::Wildcard | TypedPatternKind::Bind(_) => {
                unreachable!("a pattern without parts takes the matched value as it is")
            }
        }
    }

    fn part_types(&self, pattern: &TypedPattern, matched: &Type) -> Vec<Type> {
        let Type::Named(_, arguments) = matched else {
            unreachable!("a record pattern matches a value of a named type")
        };
        PatternPartTypes::new(self.program).of(pattern, arguments)
    }

    fn bound(&mut self, binder: &TypedBinder, matched: &Type) -> Pattern {
        let slot = self.scopes.bind(binder.binding);
        if HeldBorrows::count(&binder.ty) > HeldBorrows::count(matched) {
            Pattern::Referred(slot)
        } else {
            Pattern::Kept(slot)
        }
    }

    fn record(
        &mut self,
        (variant, parts): (usize, &[TypedPattern]),
        types: &[Type],
    ) -> Result<Pattern, UninterpretedForm> {
        let parts = (parts.iter().zip(types))
            .map(|(part, ty)| self.link(part, ty))
            .collect::<Result<_, _>>()?;
        Ok(Pattern::Record(RecordPattern { variant, parts }))
    }
}
