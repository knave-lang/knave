use crate::core::{ClosureKind, PrimitiveType};
use crate::types::{Bound, GenericAnswer, GenericId, Implementor, TraitTable, Type};

#[derive(Clone, Copy)]
pub struct TextTraits<'p> {
    table: &'p TraitTable,
}

impl<'p> TextTraits<'p> {
    pub fn new(table: &'p TraitTable) -> Self {
        Self { table }
    }

    pub fn owns_text_for(&self, bound: &Bound) -> bool {
        let anything = GenericAnswer::new(|_: GenericId, _: &Bound| true);
        let holds = |ty: Type| self.table.satisfies(bound, &ty, &anything);
        let holds_for_every_reference = holds(Type::shared(Self::function_type()));
        let views_hold = holds(Type::Primitive(PrimitiveType::Str))
            || holds(Type::str_ref()) && !holds_for_every_reference;
        holds(Type::Primitive(PrimitiveType::String)) && !views_hold
    }

    pub fn hold_for_every(&self, bound: &Bound, implementor: &Type) -> bool {
        (self.table).satisfies(bound, implementor, &GenericAnswer::never())
    }

    pub fn rows_for(
        &self,
        bound: &Bound,
        implementor: &Type,
    ) -> impl Iterator<Item = &'p Implementor> {
        let rows = self.table.rows(bound.binding);
        (rows.candidate_rows(implementor).collect::<Vec<_>>()).into_iter()
    }

    fn function_type() -> Type {
        Type::Function(ClosureKind::Fn, Vec::new(), Box::new(Type::unit()))
    }
}
