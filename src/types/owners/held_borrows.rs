use rustc_hash::FxHashSet;

use super::copied_borrows::CopiedBorrows;
use super::drop_structure::DropStructure;
use super::iterator_drop::IteratorDrop;
use crate::core::ClosureKind;
use crate::core::RustDrop;
use crate::types::{RustTypeTable, Type, TypedProgram};

pub struct HeldBorrows<'p> {
    structure: DropStructure<'p>,
    rust_types: &'p RustTypeTable,
}

impl<'p> HeldBorrows<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            structure: DropStructure::new(program),
            rust_types: program.declarations.types().rust_types(),
        }
    }

    pub fn may_hold(&self, ty: &Type) -> bool {
        self.reaches_borrow(ty, &mut FxHashSet::default())
    }

    fn reaches_borrow(&self, ty: &Type, reached: &mut FxHashSet<Type>) -> bool {
        match ty {
            Type::Primitive(_) => false,
            Type::Named(..) => {
                let is_new = reached.insert(ty.clone());
                is_new
                    && (self.structure.is_opaque(ty)
                        || !DropStructure::is_judged(ty)
                        || (self.structure.held_parts(ty))
                            .is_none_or(|parts| self.any_reaches_borrow(&parts, reached)))
            }
            _ => true,
        }
    }

    fn any_reaches_borrow(&self, parts: &[Type], reached: &mut FxHashSet<Type>) -> bool {
        parts.iter().any(|part| self.reaches_borrow(part, reached))
    }

    pub fn may_hold_a_function(&self, ty: &Type) -> bool {
        self.reaches_a_function(ty, &mut FxHashSet::default())
    }

    fn reaches_a_function(&self, ty: &Type, reached: &mut FxHashSet<Type>) -> bool {
        match ty {
            Type::Primitive(_) | Type::Generic(_) => false,
            Type::Function(..) | Type::TraitObject(_) | Type::Var(_) => true,
            Type::Ref(_, inner) | Type::Mut(_, inner) => self.reaches_a_function(inner, reached),
            Type::Named(..) => {
                let is_new = reached.insert(ty.clone());
                is_new
                    && (self.structure.is_opaque(ty)
                        || self.any_held_part(ty, |part| self.reaches_a_function(part, reached)))
            }
        }
    }

    pub fn may_write_through(&self, ty: &Type) -> bool {
        self.reaches_a_write(ty, &mut FxHashSet::default())
    }

    fn reaches_a_write(&self, ty: &Type, reached: &mut FxHashSet<Type>) -> bool {
        match ty {
            Type::Primitive(_) | Type::Generic(_) => false,
            Type::Function(kind, ..) => *kind != ClosureKind::Fn,
            Type::Mut(..) | Type::TraitObject(_) | Type::Var(_) => true,
            Type::Ref(_, inner) => self.may_change_inside(inner),
            Type::Named(..) => {
                reached.insert(ty.clone())
                    && self.any_held_part(ty, |part| self.reaches_a_write(part, reached))
            }
        }
    }

    pub fn may_change_inside(&self, ty: &Type) -> bool {
        self.reaches_an_inner_change(ty, &mut FxHashSet::default())
    }

    fn reaches_an_inner_change(&self, ty: &Type, reached: &mut FxHashSet<Type>) -> bool {
        match ty {
            Type::Primitive(_) | Type::Generic(_) | Type::Function(..) => false,
            Type::TraitObject(_) | Type::Var(_) => true,
            Type::Ref(_, inner) | Type::Mut(_, inner) => {
                self.reaches_an_inner_change(inner, reached)
            }
            Type::Named(..) => {
                let is_new = reached.insert(ty.clone());
                is_new && self.may_hold(ty) && self.named_type_changes_inside(ty, reached)
            }
        }
    }

    fn named_type_changes_inside(&self, ty: &Type, reached: &mut FxHashSet<Type>) -> bool {
        !self.changes_only_through_mut(ty)
            || self.any_held_part(ty, |part| self.reaches_an_inner_change(part, reached))
    }

    fn changes_only_through_mut(&self, ty: &Type) -> bool {
        let Type::Named(binding, _) = ty else {
            return true;
        };
        (self.rust_types.get(*binding)).is_none_or(|rust| rust.drop == RustDrop::Nothing)
    }

    fn any_held_part(&self, ty: &Type, matches: impl FnMut(&Type) -> bool) -> bool {
        (self.structure.held_parts(ty)).is_none_or(|parts| parts.iter().any(matches))
    }

    pub fn drop_may_read(&self, ty: &Type, iterators: IteratorDrop) -> bool {
        let mut search = DropSearch {
            held: self,
            iterators,
            reached: FxHashSet::default(),
        };
        search.reaches_borrow(ty)
    }
}

struct DropSearch<'h, 'p> {
    held: &'h HeldBorrows<'p>,
    iterators: IteratorDrop,
    reached: FxHashSet<Type>,
}

impl DropSearch<'_, '_> {
    fn reaches_borrow(&mut self, ty: &Type) -> bool {
        match ty {
            Type::Primitive(_) | Type::Ref(..) | Type::Mut(..) => false,
            Type::Function(..) | Type::TraitObject(_) | Type::Var(_) => true,
            Type::Generic(_) => !self.held.structure.is_copy(ty),
            Type::Named(..) => {
                let is_new = self.reached.insert(ty.clone());
                is_new
                    && self.held.may_hold(ty)
                    && !self.is_a_plain_iterator(ty)
                    && self.named_drop_reaches_borrow(ty)
            }
        }
    }

    fn is_a_plain_iterator(&self, ty: &Type) -> bool {
        self.iterators.is_plain() && self.held.structure.is_opaque(ty)
    }

    fn named_drop_reaches_borrow(&mut self, ty: &Type) -> bool {
        let structure = &self.held.structure;
        structure.has_destructor(ty)
            || !DropStructure::is_judged(ty)
            || (structure.dropped_parts(ty))
                .is_none_or(|parts| parts.iter().any(|part| self.reaches_borrow(part)))
    }
}

impl CopiedBorrows for HeldBorrows<'_> {
    fn may_copy_a_borrow(&self, copied: &Type) -> bool {
        self.may_hold(copied)
    }
}

#[cfg(test)]
mod tests {
    use super::HeldBorrows;
    use crate::types::owners::IteratorDrop;
    use crate::types::{Type, TypedProgramFixture};

    struct HeldFixture {
        typed: TypedProgramFixture,
    }

    impl HeldFixture {
        const DECLARATIONS: &str = "
            (deftrait drawn (draw (fn ((ref self)) int)))
            (deftype file (rust \"std::fs::File\"))
            (deftype (writer target) (rust \"std::io::BufWriter<{0}>\"))
            (deftype (cell item) (rust \"std::cell::RefCell<{0}>\"))
            (defstruct plain :count int :source file)
            (defstruct label :text (ref str))
            (defstruct (holder item) :item item)
            (defstruct opened :source file :seen (ref file))
            (defstruct tracked :text (ref str))
            (impl destructor tracked (drop (self) (println (:text self))))
            (defstruct beside :tracked session :text (ref str))
            (defstruct session :name string)
            (impl destructor session (drop (self) (println (:name self))))
            (defenum chain (link int (box chain)) end)
            (defenum views (seen (ref str) (box views)) unseen)
            (defenum (nested item) (deeper (box (nested (vec item)))) (innermost item))";

        fn holding(value_type: &str) -> Self {
            Self {
                typed: TypedProgramFixture::new(&format!(
                    "{}
                     (type hold (where (item (copied-item copy))
                       (fn ({value_type} (ref item) (ref copied-item)) unit)))
                     (defn hold (value first-item second-item) (do))
                     (defn main ())",
                    Self::DECLARATIONS
                )),
            }
        }

        fn held_type(&self) -> &Type {
            let hold = &self.typed.definition_value("hold").ty;
            &hold.parameters().expect("the definition is a function")[0]
        }

        fn may_hold(value_type: &str) -> bool {
            let fixture = Self::holding(value_type);
            HeldBorrows::new(fixture.typed.program()).may_hold(fixture.held_type())
        }

        fn may_hold_a_function(value_type: &str) -> bool {
            let fixture = Self::holding(value_type);
            HeldBorrows::new(fixture.typed.program()).may_hold_a_function(fixture.held_type())
        }

        fn may_write_through(value_type: &str) -> bool {
            let fixture = Self::holding(value_type);
            HeldBorrows::new(fixture.typed.program()).may_write_through(fixture.held_type())
        }

        fn may_change_inside(value_type: &str) -> bool {
            let fixture = Self::holding(value_type);
            HeldBorrows::new(fixture.typed.program()).may_change_inside(fixture.held_type())
        }

        fn drop_may_read(value_type: &str) -> bool {
            let fixture = Self::holding(value_type);
            HeldBorrows::new(fixture.typed.program())
                .drop_may_read(fixture.held_type(), IteratorDrop::Unknown)
        }

        fn drop_beside_plain_iterators_may_read(value_type: &str) -> bool {
            let fixture = Self::holding(value_type);
            HeldBorrows::new(fixture.typed.program())
                .drop_may_read(fixture.held_type(), IteratorDrop::Plain)
        }

        fn assert_each(value_types: &[&str], judge: fn(&str) -> bool, expected: bool) {
            for value_type in value_types {
                assert_eq!(judge(value_type), expected, "{value_type}");
            }
        }
    }

    #[test]
    fn a_type_built_of_owned_parts_holds_no_borrow() {
        let owned = ["int", "string", "file", "plain", "(holder int)", "chain"];
        HeldFixture::assert_each(&owned, HeldFixture::may_hold, false);
    }

    #[test]
    fn a_type_with_a_borrowed_part_may_hold_one() {
        let borrowing = [
            "(ref str)",
            "(mut int)",
            "label",
            "(holder (ref str))",
            "(vec (ref str))",
            "(writer (ref file))",
            "views",
        ];
        HeldFixture::assert_each(&borrowing, HeldFixture::may_hold, true);
    }

    #[test]
    fn a_type_that_hides_its_parts_may_hold_a_borrow() {
        let hiding = [
            "(iterator int)",
            "(fn () int)",
            "(box drawn)",
            "item",
            "(holder item)",
            "(nested int)",
        ];
        HeldFixture::assert_each(&hiding, HeldFixture::may_hold, true);
    }

    #[test]
    fn a_drop_that_runs_no_code_near_the_borrow_reads_nothing() {
        let harmless = [
            "(ref tracked)",
            "label",
            "opened",
            "beside",
            "(vec (ref file))",
            "(pair (ref file) file)",
            "copied-item",
            "session",
            "views",
        ];
        HeldFixture::assert_each(&harmless, HeldFixture::drop_may_read, false);
    }

    #[test]
    fn a_drop_that_can_reach_the_borrow_may_read_it() {
        let reading = [
            "tracked",
            "(vec tracked)",
            "(writer (ref file))",
            "(iterator int)",
            "(fn () int)",
            "(box drawn)",
            "item",
            "(nested int)",
        ];
        HeldFixture::assert_each(&reading, HeldFixture::drop_may_read, true);
    }

    #[test]
    fn a_drop_reads_nothing_through_an_iterator_that_drops_plainly() {
        let judge = HeldFixture::drop_beside_plain_iterators_may_read;
        let harmless = [
            "(iterator (ref str))",
            "(pair (iterator (ref str)) int)",
            "(option (iterator tracked))",
        ];
        HeldFixture::assert_each(&harmless, judge, false);
        let reading = [
            "(fn () int)",
            "(writer (ref file))",
            "(pair (iterator int) tracked)",
        ];
        HeldFixture::assert_each(&reading, judge, true);
    }

    #[test]
    fn a_value_with_no_exclusive_borrow_writes_nowhere_else() {
        let owning = [
            "int",
            "label",
            "item",
            "(vec (ref str))",
            "(ref (vec (ref str)))",
            "(iterator (ref str))",
            "(fn () int)",
        ];
        HeldFixture::assert_each(&owning, HeldFixture::may_write_through, false);
    }

    #[test]
    fn a_value_with_an_exclusive_borrow_may_write_through_it() {
        let writing = [
            "(mut int)",
            "(holder (mut int))",
            "(iterator (mut int))",
            "(fn-mut () int)",
            "(box drawn)",
            "(ref (cell (ref str)))",
        ];
        HeldFixture::assert_each(&writing, HeldFixture::may_write_through, true);
    }

    #[test]
    fn a_shared_borrow_of_a_type_of_the_prelude_changes_nothing() {
        let fixed = [
            "int",
            "item",
            "file",
            "label",
            "(vec (ref str))",
            "(ref (vec (ref str)))",
            "(mut (vec (ref str)))",
            "(cell int)",
            "(fn-mut () int)",
        ];
        HeldFixture::assert_each(&fixed, HeldFixture::may_change_inside, false);
    }

    #[test]
    fn a_shared_borrow_of_an_unknown_rust_type_may_change_it() {
        let changing = [
            "(cell (ref str))",
            "(holder (cell (ref str)))",
            "(ref (cell (ref str)))",
            "(vec (cell (ref str)))",
            "(box drawn)",
        ];
        HeldFixture::assert_each(&changing, HeldFixture::may_change_inside, true);
    }

    #[test]
    fn a_type_that_can_carry_a_function_may_hold_one() {
        let holding = [
            "(fn () int)",
            "(ref (fn () int))",
            "(mut (vec (fn () int)))",
            "(holder (fn () int))",
            "(iterator int)",
            "(box drawn)",
        ];
        HeldFixture::assert_each(&holding, HeldFixture::may_hold_a_function, true);
    }

    #[test]
    fn a_type_of_plain_parts_holds_no_function() {
        let plain = [
            "int",
            "item",
            "label",
            "(vec (ref str))",
            "(holder int)",
            "chain",
        ];
        HeldFixture::assert_each(&plain, HeldFixture::may_hold_a_function, false);
    }
}
