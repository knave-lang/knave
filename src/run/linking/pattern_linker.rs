use super::linked_literal::LinkedLiteral;
use super::scopes::Scopes;
use crate::core::{BindingArena, BindingKind};
use crate::run::pattern::{Pattern, RecordPattern};
use crate::run::problems::UninterpretedForm;
use crate::run::value::Value;
use crate::types::{Type, TypedBinder, TypedPattern, TypedPatternKind};

pub struct PatternLinker<'l> {
    bindings: &'l BindingArena,
    scopes: &'l mut Scopes,
}

impl<'l> PatternLinker<'l> {
    pub fn new(bindings: &'l BindingArena, scopes: &'l mut Scopes) -> Self {
        Self { bindings, scopes }
    }

    pub fn link(&mut self, pattern: &TypedPattern) -> Result<Pattern, UninterpretedForm> {
        match &pattern.kind {
            TypedPatternKind::Wildcard => Ok(Pattern::Wildcard),
            TypedPatternKind::Bind(binder) => Ok(self.bound(binder)),
            TypedPatternKind::Variant(binding, parts) => {
                let BindingKind::Variant(_, info) = self.bindings.get(*binding).kind() else {
                    unreachable!("a variant pattern names a variant")
                };
                self.record(info.index, parts)
            }
            TypedPatternKind::Struct(_, parts) => self.record(Value::FIRST_VARIANT, parts),
            TypedPatternKind::Literal(literal, ty) => LinkedLiteral::value(literal, ty)
                .map(Pattern::Literal)
                .ok_or(UninterpretedForm::NUMBER_OF_OPEN_TYPE),
        }
    }

    fn bound(&mut self, binder: &TypedBinder) -> Pattern {
        let slot = self.scopes.bind(binder.binding);
        match binder.ty {
            Type::Mut(..) => Pattern::Referred(slot),
            _ => Pattern::Copied(slot),
        }
    }

    fn record(
        &mut self,
        variant: usize,
        parts: &[TypedPattern],
    ) -> Result<Pattern, UninterpretedForm> {
        let parts = (parts.iter())
            .map(|part| self.link(part))
            .collect::<Result<_, _>>()?;
        Ok(Pattern::Record(RecordPattern { variant, parts }))
    }
}
