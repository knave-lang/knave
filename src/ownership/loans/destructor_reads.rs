use rustc_hash::FxHashSet;

use super::borrow_holding_types::BorrowHoldingTypes;
use super::borrow_names::BorrowNames;
use super::type_memo::TypeMemo;
use crate::types::owners::{DroppedPart, DroppedParts, KeptLocals, PlainDrop};
use crate::types::{
    DefinitionTable, Lifetime, PositionTie, Type, TypedBinder, TypedExpr, TypedExprKind, TypedLeaf,
    TypedProgram,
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

    pub fn arguments_read_in_the_result_of(&self, callee: &TypedExpr) -> Vec<(usize, PositionTie)> {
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
            .filter_map(|(position, (declared, passed))| {
                Some((position, self.tie_to_any(&read, declared, passed)?))
            })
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

    fn tie_to_any(
        &self,
        read: &[BorrowNames],
        declared: &Type,
        passed: &Type,
    ) -> Option<PositionTie> {
        let names = BorrowNames::of(self.program, declared);
        if read.iter().any(|read| names.share_a_lifetime(read)) {
            return Some(PositionTie::Lent);
        }
        let holds_a_borrow = self
            .borrow_holding
            .include(Self::beneath_references(passed));
        (holds_a_borrow && read.iter().any(|read| names.share_a_generic(read)))
            .then(|| Self::tie_of_what_is_held_by(declared))
    }

    fn tie_of_what_is_held_by(declared: &Type) -> PositionTie {
        if declared.is_reference() {
            PositionTie::HeldBeneath
        } else {
            PositionTie::Held
        }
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

#[cfg(test)]
mod tests {
    use super::DestructorReads;
    use crate::types::{PassedCall, PositionTie, TypedProgramFixture};

    struct ReadsFixture;

    impl ReadsFixture {
        const DECLARATIONS: &str = "
            (defstruct (owner item) :item item)
            (impl destructor (owner item) (drop (self) (println \"drop\")))
            (type owned (where (a) (fn (a) (owner a))))
            (defn owned (item) (->owner :item item))
            (type copied (where ((a clone)) (fn ((ref a)) (owner a))))
            (defn copied (item) (->owner :item (clone item)))";

        fn arguments_read_by(call: &str) -> Vec<(usize, PositionTie)> {
            let text = format!(
                "{}\n(defn main ()\n  (local s (str \"a\"))\n  (local found (some (ref s)))\n  (local made {call}))",
                Self::DECLARATIONS
            );
            let source = TypedProgramFixture::new(&text);
            let call = PassedCall::of(source.last_let_value("main")).expect("a call");
            DestructorReads::new(source.program()).arguments_read_in_the_result_of(call.callee)
        }
    }

    #[test]
    fn a_destructor_reads_all_that_a_value_passed_as_its_part_holds() {
        let read = ReadsFixture::arguments_read_by("(owned (some (ref s)))");
        assert_eq!(read, [(0, PositionTie::Held)]);
    }

    #[test]
    fn a_destructor_reads_what_lies_beneath_a_reference_to_its_part() {
        let read = ReadsFixture::arguments_read_by("(copied (ref found))");
        assert_eq!(read, [(0, PositionTie::HeldBeneath)]);
    }

    #[test]
    fn a_destructor_reads_no_reference_to_a_part_that_holds_no_borrow() {
        let read = ReadsFixture::arguments_read_by("(copied (ref s))");
        assert_eq!(read, []);
    }
}
