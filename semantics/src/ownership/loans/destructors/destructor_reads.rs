use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use super::read_slots::ReadSlots;
use crate::ownership::loan_slots::{PartLinks, Slot, SlotLinks, SlotMove, SlotStep, TypeSlots};
use crate::types::owners::{DroppedPart, DroppedParts, KeptLocals, PlainDrop};
use crate::types::{Type, TypedBinder, TypedExpr, TypedProgram};

pub struct DestructorReads<'p> {
    program: &'p TypedProgram,
    drops: PlainDrop<'p>,
    links: PartLinks<'p>,
    known: RefCell<FxHashMap<Type, Rc<ReadSlots>>>,
}

impl<'p> DestructorReads<'p> {
    const UNBOUND_NAME: &'static str = "_";

    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            drops: PlainDrop::new(program),
            links: PartLinks::new(program, TypeSlots::new(program)),
            known: RefCell::default(),
        }
    }

    pub fn can_happen(&self) -> bool {
        self.drops.knows_a_destructor()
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

    pub fn locals_kept_by(&self, value: &'p TypedExpr) -> Option<KeptLocals<'p>> {
        KeptLocals::of(self.program, value)
    }

    pub fn slots_of(&self, ty: &Type) -> Rc<ReadSlots> {
        if let Some(known) = self.known.borrow().get(ty) {
            return Rc::clone(known);
        }
        let every = self.links.slots().of(ty);
        let every = every.iter().map(|held| held.slot());
        let slots = Rc::new(ReadSlots::among(every, self.read_in(ty)));
        (self.known.borrow_mut()).insert(ty.clone(), Rc::clone(&slots));
        slots
    }

    fn read_in(&self, whole: &Type) -> Vec<Slot> {
        let mut read = Vec::new();
        let mut reached = FxHashSet::default();
        let mut pending = VecDeque::from([(whole.clone(), SlotMove::STAY)]);
        while let Some((part, into_whole)) = pending.pop_front() {
            if PlainDrop::gives_up_on(&part, reached.len())
                || !reached.insert((part.clone(), into_whole))
            {
                continue;
            }
            if self.drops.has_destructor(&part) {
                let slots = self.links.slots().of(&part);
                read.extend(
                    slots
                        .iter()
                        .filter_map(|held| into_whole.carry(held.region())),
                );
            } else {
                pending.extend(self.parts_of(&part, into_whole));
            }
        }
        read
    }

    fn parts_of(&self, holder: &Type, into_whole: SlotMove) -> Vec<(Type, SlotMove)> {
        let parts = DroppedParts::new(self.program.declarations.types())
            .of(holder)
            .unwrap_or_default();
        (parts.into_iter().enumerate())
            .flat_map(|(position, part)| {
                let links = self.links_into(holder, position, &part);
                let moves: Vec<SlotMove> = (links.moves())
                    .filter_map(|link| link.then(into_whole))
                    .collect();
                moves.into_iter().map(move |link| (part.ty.clone(), link))
            })
            .collect()
    }

    fn links_into(&self, holder: &Type, position: usize, part: &DroppedPart) -> SlotLinks {
        match part.declared() {
            Some(declared) => self.links.links_into(holder, declared),
            None if self.program.is_box(holder) => SlotMove::STAY.into(),
            None => {
                let argument = Slot::TOP.step(SlotStep::Argument(position));
                SlotMove::subtree(Slot::TOP, argument).into()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::DestructorReads;
    use crate::ownership::loan_slots::{Slot, TypeSlots};
    use crate::typed_fixtures::TypedProgramFixture;
    use crate::types::Type;

    struct ReadsFixture {
        source: TypedProgramFixture,
    }

    impl ReadsFixture {
        const DECLARATIONS: &str = "
            (defstruct (view item) :shown (ref item))
            (impl destructor (view item) (drop (self) (println \"drop\")))
            (defstruct (labeled a b) :read (view a) :unread b)
            (defenum (choice a b) (left (view a)) (right b))
            (defstruct (plain item) :shown (ref item))
            (defenum (chain item) (link (box (chain item))) (end item))";

        fn holding(value: &str) -> Self {
            let text = format!(
                "{}\n(defn main ()\n  (local s (str \"a\"))\n  (local r (ref s))\n  (local made {value}))",
                Self::DECLARATIONS
            );
            Self {
                source: TypedProgramFixture::new(&text),
            }
        }

        fn ty(&self) -> &Type {
            &self.source.last_let_value("main").ty
        }

        fn reads(&self) -> DestructorReads<'_> {
            DestructorReads::new(self.source.program())
        }

        fn read_slots(value: &str) -> Vec<bool> {
            let fixture = Self::holding(value);
            let read = fixture.reads().slots_of(fixture.ty());
            let every = TypeSlots::new(fixture.source.program()).of(fixture.ty());
            every.iter().map(|held| read.include(held.slot())).collect()
        }

        fn reads_an_unknown_slot(value: &str) -> bool {
            let fixture = Self::holding(value);
            let read = fixture.reads().slots_of(fixture.ty());
            read.include(Slot::ANYWHERE)
        }
    }

    #[test]
    fn a_destructor_reads_each_borrow_of_its_own_type() {
        assert_eq!(ReadsFixture::read_slots("(->view :shown r)"), [true]);
    }

    #[test]
    fn a_destructor_in_one_half_of_a_pair_leaves_the_other_half() {
        let read = ReadsFixture::read_slots("(pair (->view :shown r) r)");
        assert_eq!(read, [true, false]);
    }

    #[test]
    fn a_destructor_in_one_field_leaves_the_other_field() {
        let read = ReadsFixture::read_slots("(->labeled :read (->view :shown r) :unread r)");
        assert_eq!(read, [true, false]);
    }

    #[test]
    fn a_destructor_in_one_variant_leaves_the_other_variant() {
        let read =
            ReadsFixture::read_slots("(if true (choice/left (->view :shown r)) (choice/right r))");
        assert_eq!(read, [true, false]);
    }

    #[test]
    fn a_destructor_two_types_deep_leaves_the_borrows_beside_it() {
        let read = ReadsFixture::read_slots("(pair (pair (->view :shown r) r) r)");
        assert_eq!(read, [true, false, false]);
    }

    #[test]
    fn a_destructor_is_found_in_a_box() {
        assert_eq!(ReadsFixture::read_slots("(box (->view :shown r))"), [true]);
    }

    #[test]
    fn a_destructor_is_found_among_the_items_of_a_vec() {
        assert_eq!(ReadsFixture::read_slots("(vec (->view :shown r))"), [true]);
    }

    #[test]
    fn a_destructor_is_found_in_a_type_that_holds_itself() {
        let read = ReadsFixture::read_slots("(chain/end (->view :shown r))");
        assert_eq!(read, [true]);
    }

    #[test]
    fn a_type_without_a_destructor_has_no_read_slot() {
        assert_eq!(ReadsFixture::read_slots("(->plain :shown r)"), [false]);
    }

    #[test]
    fn an_unknown_slot_is_read_only_where_a_destructor_reads_every_slot() {
        assert!(ReadsFixture::reads_an_unknown_slot("(->view :shown r)"));
        assert!(!ReadsFixture::reads_an_unknown_slot(
            "(pair (->view :shown r) r)"
        ));
    }

    #[test]
    fn a_type_asked_for_twice_has_one_answer() {
        let fixture = ReadsFixture::holding("(->view :shown r)");
        let reads = fixture.reads();
        let first = reads.slots_of(fixture.ty());
        assert!(std::rc::Rc::ptr_eq(&first, &reads.slots_of(fixture.ty())));
    }
}
