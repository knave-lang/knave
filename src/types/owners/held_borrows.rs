use rustc_hash::FxHashSet;

use super::drop_structure::DropStructure;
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
            Type::Named(_, arguments) => {
                let is_new = reached.insert(ty.clone());
                is_new
                    && (self.structure.is_opaque(ty)
                        || !DropStructure::is_judged(ty)
                        || self.any_reaches_borrow(arguments, reached)
                        || (self.structure.held_parts(ty))
                            .is_none_or(|parts| self.any_reaches_borrow(&parts, reached)))
            }
            _ => true,
        }
    }

    fn any_reaches_borrow(&self, parts: &[Type], reached: &mut FxHashSet<Type>) -> bool {
        parts.iter().any(|part| self.reaches_borrow(part, reached))
    }

    pub fn may_store(&self, ty: &Type) -> bool {
        self.reaches_a_store(ty, &mut FxHashSet::default())
    }

    fn reaches_a_store(&self, ty: &Type, reached: &mut FxHashSet<Type>) -> bool {
        match ty {
            Type::Primitive(_) => false,
            Type::Ref(_, inner) => self.reaches_a_store(inner, reached),
            Type::Named(..) => {
                let is_new = reached.insert(ty.clone());
                is_new && self.may_hold(ty) && self.named_type_stores(ty, reached)
            }
            _ => true,
        }
    }

    fn named_type_stores(&self, ty: &Type, reached: &mut FxHashSet<Type>) -> bool {
        matches!(ty, Type::Named(binding, _) if self.rust_types.get(*binding).is_some())
            || !DropStructure::is_judged(ty)
            || self
                .structure
                .held_parts(ty)
                .is_none_or(|parts| (parts.iter()).any(|part| self.reaches_a_store(part, reached)))
    }

    pub fn drop_may_read(&self, ty: &Type) -> bool {
        self.drop_reaches_borrow(ty, &mut FxHashSet::default())
    }

    fn drop_reaches_borrow(&self, ty: &Type, reached: &mut FxHashSet<Type>) -> bool {
        match ty {
            Type::Primitive(_) | Type::Ref(..) | Type::Mut(..) => false,
            Type::Function(..) | Type::TraitObject(_) | Type::Var(_) => true,
            Type::Generic(_) => !self.structure.is_copy(ty),
            Type::Named(..) => {
                let is_new = reached.insert(ty.clone());
                is_new && self.may_hold(ty) && self.named_drop_reaches_borrow(ty, reached)
            }
        }
    }

    fn named_drop_reaches_borrow(&self, ty: &Type, reached: &mut FxHashSet<Type>) -> bool {
        self.structure.is_opaque(ty)
            || self.structure.has_destructor(ty)
            || !DropStructure::is_judged(ty)
            || self.structure.dropped_parts(ty).is_none_or(|parts| {
                parts
                    .iter()
                    .any(|part| self.drop_reaches_borrow(part, reached))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::HeldBorrows;
    use crate::types::{Type, TypedProgramFixture};

    struct HeldFixture {
        typed: TypedProgramFixture,
    }

    impl HeldFixture {
        const DECLARATIONS: &str = "
            (deftrait drawn (draw (fn ((ref self)) int)))
            (deftype file (rust \"std::fs::File\"))
            (deftype (writer target) (rust \"std::io::BufWriter<{0}>\"))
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

        fn may_store(value_type: &str) -> bool {
            let fixture = Self::holding(value_type);
            HeldBorrows::new(fixture.typed.program()).may_store(fixture.held_type())
        }

        fn drop_may_read(value_type: &str) -> bool {
            let fixture = Self::holding(value_type);
            HeldBorrows::new(fixture.typed.program()).drop_may_read(fixture.held_type())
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
    fn a_value_that_gives_no_way_to_change_it_stores_nothing() {
        let fixed = [
            "int",
            "string",
            "(ref str)",
            "label",
            "opened",
            "(holder (ref str))",
        ];
        HeldFixture::assert_each(&fixed, HeldFixture::may_store, false);
    }

    #[test]
    fn a_value_that_may_change_inside_may_store_a_borrow() {
        let storing = [
            "(mut int)",
            "(vec (ref str))",
            "(ref (vec (ref str)))",
            "(holder (vec (ref str)))",
            "(fn () int)",
            "item",
            "(nested int)",
        ];
        HeldFixture::assert_each(&storing, HeldFixture::may_store, true);
    }
}
