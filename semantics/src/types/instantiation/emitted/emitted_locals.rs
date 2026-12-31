use rustc_hash::FxHashMap;

use crate::core::BindingId;
use crate::types::instantiation::{AggregateTypes, TypeShape};
use crate::types::ty::{Type, Unborrowed};
use crate::types::typed::{TypedPattern, TypedPatternKind};

pub(in crate::types::instantiation) struct EmittedLocals<'p> {
    types: AggregateTypes<'p>,
    bound: FxHashMap<BindingId, Type>,
}

impl<'p> EmittedLocals<'p> {
    pub(in crate::types::instantiation) fn new(types: AggregateTypes<'p>) -> Self {
        Self {
            types,
            bound: FxHashMap::default(),
        }
    }

    pub(in crate::types::instantiation) fn read(&self, local: BindingId, checked: &Type) -> Type {
        let bound = self.bound.get(&local).cloned();
        bound.unwrap_or_else(|| TypeShape::of(checked).without_references())
    }

    pub(in crate::types::instantiation) fn bind(&mut self, local: BindingId, ty: Type) {
        self.bound.insert(local, ty);
    }

    pub(in crate::types::instantiation) fn bind_pattern(
        &mut self,
        pattern: &TypedPattern,
        matched: &Type,
    ) {
        let matched = Self::unboxed(pattern, matched);
        match &pattern.kind {
            TypedPatternKind::Bind(binder) => self.bind(binder.binding, matched),
            TypedPatternKind::Variant(variant, parts) => {
                let held = self.types.payload_of(*variant, &matched);
                self.bind_parts(parts, held, &matched);
            }
            TypedPatternKind::Struct(structure, parts) => {
                let held = self.types.fields_of(*structure, &matched);
                self.bind_parts(parts, held, &matched);
            }
            TypedPatternKind::Wildcard | TypedPatternKind::Literal(..) => {}
        }
    }

    fn unboxed(pattern: &TypedPattern, matched: &Type) -> Type {
        match Unborrowed::of(matched) {
            Type::Named(_, arguments) if pattern.boxed => {
                Self::reached_through(matched, arguments[0].clone())
            }
            _ => matched.clone(),
        }
    }

    fn bind_parts(&mut self, parts: &[TypedPattern], held: Vec<Type>, matched: &Type) {
        for (part, held) in parts.iter().zip(held) {
            self.bind_pattern(part, &Self::reached_through(matched, held));
        }
    }

    fn reached_through(matched: &Type, held: Type) -> Type {
        match matched {
            Type::Mut(_, inner) if !matches!(**inner, Type::Ref(..)) => Type::mutable(held),
            Type::Ref(..) | Type::Mut(..) => Type::shared(held),
            _ => held,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{AggregateTypes, EmittedLocals};
    use crate::core::BindingId;
    use crate::typed_fixtures::TypedProgramFixture;
    use crate::types::ty::Type;

    #[test]
    fn a_local_keeps_its_references_only_if_the_walk_bound_it() {
        let typed = TypedProgramFixture::new("(defn main () (println 1))");
        let mut locals = EmittedLocals::new(AggregateTypes::new(typed.program()));
        let (bound, unbound) = (BindingId::from_index(0), BindingId::from_index(1));
        let lent = Type::shared(Type::unit());
        locals.bind(bound, lent.clone());
        assert_eq!(locals.read(bound, &Type::unit()), lent);
        assert_eq!(locals.read(unbound, &lent), Type::unit());
    }

    #[test]
    fn a_part_is_reached_through_the_borrow_of_the_whole() {
        let unit = Type::unit;
        let reached = |matched| EmittedLocals::reached_through(&matched, unit());
        assert_eq!(reached(unit()), unit());
        assert_eq!(reached(Type::shared(unit())), Type::shared(unit()));
        assert_eq!(reached(Type::mutable(unit())), Type::mutable(unit()));
        let through_both = Type::mutable(Type::shared(unit()));
        assert_eq!(reached(through_both), Type::shared(unit()));
    }
}
