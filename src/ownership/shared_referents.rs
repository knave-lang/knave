use rustc_hash::FxHashSet;

use crate::core::PrimitiveType;
use crate::types::{Type, TypedProgram};

pub struct SharedReferents<'p> {
    program: &'p TypedProgram,
}

impl<'p> SharedReferents<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub fn may_pass(&self, source: &Type, target: &Type) -> bool {
        if !self.program.type_holds_borrow(target) {
            return false;
        }
        let (from, into) = (Self::referents(source), Self::referents(target));
        from.iter().any(|referent| into.contains(referent))
            || self.hides_a_borrow(source)
            || (!from.is_empty() && self.hides_a_borrow(target))
    }

    pub fn may_borrow_from(&self, borrower: &Type, owner: &Type) -> bool {
        let referents = Self::referents(borrower);
        let lent = self.lendable_parts(owner, &mut FxHashSet::default());
        self.hides_a_borrow(borrower)
            || borrower.holds_function()
            || referents.iter().any(|referent| lent.contains(referent))
    }

    fn lendable_parts(&self, owner: &Type, visited: &mut FxHashSet<Type>) -> FxHashSet<Type> {
        if !visited.insert(owner.clone()) {
            return FxHashSet::default();
        }
        let mut lendable = FxHashSet::from_iter([owner.without_written_lifetimes()]);
        if *owner == Type::Primitive(PrimitiveType::String) {
            lendable.insert(Type::Primitive(PrimitiveType::Str));
        }
        if !owner.is_reference() {
            for part in self.owned_parts(owner) {
                lendable.extend(self.lendable_parts(&part, visited));
            }
        }
        lendable
    }

    fn owned_parts(&self, owner: &Type) -> Vec<Type> {
        let types = self.program.declarations.types();
        match owner {
            Type::Named(binding, arguments) => match types.structs().get(*binding) {
                Some(definition) => (definition.instantiated_fields(arguments).into_iter())
                    .map(|(_, field)| field)
                    .collect(),
                None => arguments.clone(),
            },
            _ => Vec::new(),
        }
    }

    fn hides_a_borrow(&self, ty: &Type) -> bool {
        self.program.type_holds_borrow(ty) && Self::referents(ty).is_empty()
    }

    fn referents(ty: &Type) -> FxHashSet<Type> {
        let mut referents = FxHashSet::default();
        Self::collect(ty, &mut referents);
        referents
    }

    fn collect(ty: &Type, referents: &mut FxHashSet<Type>) {
        if ty.is_reference() {
            referents.insert(ty.referent().without_written_lifetimes());
        }
        ty.parts()
            .into_iter()
            .for_each(|part| Self::collect(part, referents));
    }
}
