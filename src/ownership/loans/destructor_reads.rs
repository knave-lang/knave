use rustc_hash::FxHashSet;

use super::borrow_holding_types::BorrowHoldingTypes;
use super::borrow_names::BorrowNames;
use super::type_memo::TypeMemo;
use crate::types::owners::{DroppedPart, DroppedParts, KeptLocals, PlainDrop};
use crate::types::{
    DefinitionTable, Lifetime, Type, TypedBinder, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram,
};

pub struct DestructorReads<'p> {
    program: &'p TypedProgram,
    definitions: DefinitionTable<'p>,
    borrow_holding: BorrowHoldingTypes<'p>,
    drops: PlainDrop<'p>,
    every_borrow: TypeMemo,
}

impl<'p> DestructorReads<'p> {
    const UNBOUND_NAME: &'static str = "_";

    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            definitions: DefinitionTable::of(program),
            borrow_holding: BorrowHoldingTypes::new(program),
            drops: PlainDrop::new(program),
            every_borrow: TypeMemo::default(),
        }
    }

    pub fn binds(&self, binder: &TypedBinder) -> bool {
        self.program.bindings.get(binder.binding).name() != Self::UNBOUND_NAME
    }

    pub fn follow_the_scope_of(&self, binder: &TypedBinder) -> bool {
        self.follow_the_drop_of(&binder.ty) && self.binds(binder)
    }

    pub fn follow_the_drop_of(&self, ty: &Type) -> bool {
        self.drops.runs_destructor(ty)
    }

    pub fn include_every_borrow_of(&self, ty: &Type) -> bool {
        self.drops.runs_destructor(ty)
            && self
                .every_borrow
                .answer(ty, |ty| self.reach_every_borrow(ty))
    }

    pub fn locals_kept_by(&self, value: &'p TypedExpr) -> Option<KeptLocals<'p>> {
        KeptLocals::of(self.program, value)
    }

    pub fn arguments_read_in_the_result_of(&self, callee: &TypedExpr) -> Vec<usize> {
        let Type::Function(_, passed, result) = &callee.ty else {
            return Vec::new();
        };
        if !self.drops.runs_destructor(result) {
            return Vec::new();
        }
        let Some(Type::Function(_, declared, result)) = self.declared_type(callee) else {
            return Vec::new();
        };
        let read: Vec<BorrowNames> = (self.drops.types_with_a_destructor_in(result).iter())
            .map(|ty| BorrowNames::of(self.program, ty))
            .collect();
        (declared.iter().zip(passed).enumerate())
            .filter(|(_, (declared, passed))| self.lend_to_any(&read, declared, passed))
            .map(|(position, _)| position)
            .collect()
    }

    fn declared_type<'c>(&'c self, callee: &'c TypedExpr) -> Option<&'c Type> {
        match callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(_)) => Some(&callee.ty),
            _ => {
                (self.definitions.called_definition(callee)).map(|definition| &definition.value.ty)
            }
        }
    }

    fn lend_to_any(&self, read: &[BorrowNames], declared: &Type, passed: &Type) -> bool {
        let names = BorrowNames::of(self.program, declared);
        let holds_a_borrow = self
            .borrow_holding
            .include(Self::beneath_references(passed));
        read.iter().any(|read| {
            names.share_a_lifetime(read) || holds_a_borrow && names.share_a_generic(read)
        })
    }

    fn beneath_references(ty: &Type) -> &Type {
        match ty {
            Type::Ref(_, inner) | Type::Mut(_, inner) => Self::beneath_references(inner),
            _ => ty,
        }
    }

    fn reach_every_borrow(&self, ty: &Type) -> bool {
        self.reach_every_borrow_beyond(ty, &mut FxHashSet::default())
    }

    fn reach_every_borrow_beyond(&self, ty: &Type, reached: &mut FxHashSet<Type>) -> bool {
        if !self.borrow_holding.include(ty)
            || self.drops.has_destructor(ty)
            || !reached.insert(ty.clone())
            || PlainDrop::gives_up_on(ty, reached.len())
        {
            return true;
        }
        if !self.drops.runs_destructor(ty) {
            return false;
        }
        let parts = DroppedParts::new(self.program.declarations.types())
            .of(ty)
            .unwrap_or_default();
        let read_lifetimes = self.read_lifetimes(&parts);
        parts.iter().all(|part| {
            let shares_read_lifetimes = self.declares_a_borrow(part)
                && part.borrowed_lifetimes().is_subset(&read_lifetimes);
            shares_read_lifetimes || self.reach_every_borrow_beyond(&part.ty, reached)
        })
    }

    fn read_lifetimes(&self, parts: &[DroppedPart]) -> FxHashSet<Lifetime> {
        (parts.iter())
            .filter(|part| self.declares_a_borrow(part) && self.drops.runs_destructor(&part.ty))
            .flat_map(DroppedPart::borrowed_lifetimes)
            .collect()
    }

    fn declares_a_borrow(&self, part: &DroppedPart) -> bool {
        part.declared()
            .is_some_and(|declared| self.program.type_holds_borrow(declared))
    }
}
