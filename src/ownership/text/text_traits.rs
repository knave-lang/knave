use crate::core::{ClosureKind, PrimitiveType};
use crate::types::{Bound, GenericAnswer, GenericId, TraitTable, Type};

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

    pub fn meets_owned_with_view(&self, bound: &Bound) -> bool {
        let owned = Type::Primitive(PrimitiveType::String);
        let view = Type::Primitive(PrimitiveType::Str);
        self.holds_between(bound, &owned, &view) && self.holds_between(bound, &view, &owned)
    }

    fn holds_between(&self, bound: &Bound, implementor: &Type, other: &Type) -> bool {
        let paired = Bound {
            argument: Some(other.clone()),
            ..bound.clone()
        };
        let anything = GenericAnswer::new(|_: GenericId, _: &Bound| true);
        self.table.satisfies(&paired, implementor, &anything)
    }

    fn function_type() -> Type {
        Type::Function(ClosureKind::Fn, Vec::new(), Box::new(Type::unit()))
    }
}
