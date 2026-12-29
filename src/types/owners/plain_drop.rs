use std::cell::RefCell;

use rustc_hash::{FxHashMap, FxHashSet};

use super::drop_effect::DropEffect;
use super::dropped_parts::DroppedParts;
use crate::core::BindingId;
use crate::types::{CopyRules, Declarations, Destructors, Type, TypedProgram};

pub struct PlainDrop<'p> {
    declarations: &'p Declarations,
    copy: CopyRules<'p>,
    parts: DroppedParts<'p>,
    dropping_traits: Vec<BindingId>,
    answers: RefCell<FxHashMap<Type, DropEffect>>,
}

impl<'p> PlainDrop<'p> {
    const LARGEST_JUDGED_TYPE: usize = 256;
    const MOST_JUDGED_TYPES: usize = 1024;

    pub fn new(program: &'p TypedProgram) -> Self {
        let declarations = &program.declarations;
        Self {
            declarations,
            copy: CopyRules::new(declarations, &program.generics),
            parts: DroppedParts::new(declarations.types()),
            dropping_traits: Destructors::new(declarations.traits()).implemented_traits(),
            answers: RefCell::default(),
        }
    }

    pub fn is_plain(&self, ty: &Type) -> bool {
        self.effect(ty) == DropEffect::Plain
    }

    pub fn runs_destructor(&self, ty: &Type) -> bool {
        !self.dropping_traits.is_empty() && self.effect(ty) == DropEffect::RunsDestructor
    }

    pub fn has_destructor(&self, ty: &Type) -> bool {
        let traits = self.declarations.traits().table();
        self.dropping_traits
            .iter()
            .any(|dropping| traits.rows(*dropping).fits_subject(ty))
    }

    pub fn types_with_a_destructor_in(&self, ty: &Type) -> Vec<Type> {
        let mut reached = FxHashSet::default();
        let mut found = Vec::new();
        let mut pending = vec![ty.clone()];
        while let Some(ty) = pending.pop() {
            if Self::gives_up_on(&ty, reached.len()) || !reached.insert(ty.clone()) {
                continue;
            }
            pending.extend(self.parts.of(&ty).into_iter().flatten().map(|part| part.ty));
            if self.has_destructor(&ty) {
                found.push(ty);
            }
        }
        found
    }

    fn effect(&self, ty: &Type) -> DropEffect {
        let effect = self.reached_effect(ty, &mut FxHashSet::default());
        self.answers.borrow_mut().insert(ty.clone(), effect);
        effect
    }

    fn reached_effect(&self, ty: &Type, reached: &mut FxHashSet<Type>) -> DropEffect {
        if let Some(known) = self.answers.borrow().get(ty) {
            return *known;
        }
        match ty {
            Type::Primitive(_) | Type::Ref(..) | Type::Mut(..) => DropEffect::Plain,
            Type::Function(..) | Type::TraitObject(_) | Type::Var(_) => DropEffect::Unknown,
            Type::Generic(_) if self.copy.is_copy(ty) => DropEffect::Plain,
            Type::Generic(_) => DropEffect::Unknown,
            Type::Named(..) if !reached.insert(ty.clone()) => DropEffect::Plain,
            Type::Named(..) => self.effect_of_named(ty, reached),
        }
    }

    fn effect_of_named(&self, ty: &Type, reached: &mut FxHashSet<Type>) -> DropEffect {
        if self.has_destructor(ty) {
            DropEffect::RunsDestructor
        } else if self.copy.is_copy(ty) {
            DropEffect::Plain
        } else {
            self.remembered_effect_of_parts(ty, reached)
        }
    }

    fn remembered_effect_of_parts(&self, ty: &Type, reached: &mut FxHashSet<Type>) -> DropEffect {
        let effect = self.effect_of_parts(ty, reached);
        if effect == DropEffect::RunsDestructor {
            self.answers.borrow_mut().insert(ty.clone(), effect);
        }
        effect
    }

    fn effect_of_parts(&self, ty: &Type, reached: &mut FxHashSet<Type>) -> DropEffect {
        if Self::gives_up_on(ty, reached.len()) {
            return DropEffect::Unknown;
        }
        let Some(parts) = self.parts.of(ty) else {
            return DropEffect::Unknown;
        };
        (parts.iter())
            .map(|part| self.reached_effect(&part.ty, reached))
            .max()
            .unwrap_or(DropEffect::Plain)
    }

    pub fn gives_up_on(ty: &Type, reached: usize) -> bool {
        reached > Self::MOST_JUDGED_TYPES || Self::node_count(ty) > Self::LARGEST_JUDGED_TYPE
    }

    fn node_count(ty: &Type) -> usize {
        1 + ty.parts().into_iter().map(Self::node_count).sum::<usize>()
    }
}

#[cfg(test)]
mod tests {
    use super::PlainDrop;
    use crate::types::{Type, TypedProgramFixture};

    struct PlainFixture {
        typed: TypedProgramFixture,
    }

    impl PlainFixture {
        const DECLARATIONS: &str = "
            (use kernel rust-trait)
            (deftype file (rust \"std::fs::File\"))
            (deftype (writer target) (rust \"std::io::BufWriter<{0}>\"))
            (deftype ticket (rust \"std::thread::ThreadId\"))
            (rust-trait duplicate \"Copy\" (requires clone) ticket)
            (defenum guard (rust \"Guard\") held)
            (rust-trait full-path \"core::ops::Drop\" (method drop (fn ((mut self)) unit)))
            (defstruct point :x int :label string)
            (defstruct archive :name string :source file)
            (defstruct (labeled item) :label string :item item)
            (defstruct (view item) :shown (ref item))
            (defstruct session :name string)
            (impl destructor session (drop (self) (println (:name self))))
            (defstruct lease :name string)
            (impl full-path lease (drop (self) (println (:name self))))
            (defstruct (tracked item) :label string :item item)
            (impl destructor (tracked item) (drop (self) (println (:label self))))
            (defstruct outer :session session)
            (defstruct counter :id int)
            (impl destructor counter (drop (self) (println (:id self))))
            (defenum shape (circle float) (named :title string) empty)
            (defenum source (opened file) closed)
            (defenum numbers (cons int (box numbers)) done)
            (defenum files (link (box files)) (last file))
            (defenum left (to-right (box right)) left-end)
            (defenum right (to-left (box left)) (right-end file))
            (defenum (nested item) (deeper (box (nested (vec item)))) (innermost item))";

        fn holding(value_type: &str) -> Self {
            Self::declaring(Self::DECLARATIONS, value_type)
        }

        fn declaring(declarations: &str, value_type: &str) -> Self {
            Self {
                typed: TypedProgramFixture::new(&format!(
                    "(deftrait drawn (draw (fn ((ref self)) int)))
                     {declarations}
                     (type hold (where (item (copied-item copy))
                       (fn ({value_type} (ref item) (ref copied-item)) unit)))
                     (defn hold (value first-item second-item) (do))
                     (defn main ())"
                )),
            }
        }

        fn held_type(&self) -> &Type {
            let hold = &self.typed.definition_value("hold").ty;
            &hold.parameters().expect("the definition is a function")[0]
        }

        fn is_plain(&self) -> bool {
            PlainDrop::new(self.typed.program()).is_plain(self.held_type())
        }

        fn runs_destructor(value_type: &str) -> bool {
            let fixture = Self::holding(value_type);
            PlainDrop::new(fixture.typed.program()).runs_destructor(fixture.held_type())
        }

        fn plain_types<'t>(value_types: &[&'t str]) -> Vec<&'t str> {
            value_types
                .iter()
                .copied()
                .filter(|value_type| Self::holding(value_type).is_plain())
                .collect()
        }

        fn assert_plain(value_types: &[&str]) {
            assert_eq!(Self::plain_types(value_types), value_types);
        }

        fn assert_may_drop(value_types: &[&str]) {
            assert_eq!(Self::plain_types(value_types), Vec::<&str>::new());
        }
    }

    #[test]
    fn a_primitive_is_plain() {
        PlainFixture::assert_plain(&["int", "bool", "string", "unit"]);
    }

    #[test]
    fn a_reference_is_plain_whatever_it_borrows() {
        PlainFixture::assert_plain(&["(ref file)", "(mut file)", "(view file)"]);
    }

    #[test]
    fn a_copy_type_is_plain_whatever_rust_type_it_names() {
        PlainFixture::assert_plain(&["duration", "instant", "infallible", "ticket"]);
    }

    #[test]
    fn a_type_parameter_is_plain_only_when_it_is_copy() {
        PlainFixture::assert_plain(&["copied-item", "(labeled copied-item)"]);
        PlainFixture::assert_may_drop(&["item", "(labeled item)"]);
    }

    #[test]
    fn a_struct_is_plain_when_each_field_is() {
        PlainFixture::assert_plain(&["point", "(labeled point)"]);
        PlainFixture::assert_may_drop(&["archive", "(labeled file)", "outer"]);
    }

    #[test]
    fn an_enum_is_plain_when_each_payload_is() {
        PlainFixture::assert_plain(&["shape"]);
        PlainFixture::assert_may_drop(&["source"]);
    }

    #[test]
    fn a_type_with_a_destructor_may_drop() {
        PlainFixture::assert_may_drop(&["session", "counter", "(tracked int)", "(vec session)"]);
    }

    #[test]
    fn a_destructor_of_any_trait_that_names_drop_counts() {
        PlainFixture::assert_may_drop(&["lease"]);
    }

    #[test]
    fn a_program_that_uses_no_destructor_has_plain_types() {
        assert!(PlainFixture::declaring("(defstruct point :x string)", "point").is_plain());
    }

    #[test]
    fn a_rust_type_of_the_program_may_drop() {
        PlainFixture::assert_may_drop(&["file", "(writer int)", "guard"]);
    }

    #[test]
    fn a_drop_none_type_is_plain_when_its_arguments_are() {
        PlainFixture::assert_plain(&[
            "(vec string)",
            "(sorted-map string int)",
            "(hash-map string int)",
            "(box string)",
            "(option string)",
            "(result string int)",
            "(pair string int)",
            "stdin",
            "parse-int-error",
        ]);
        PlainFixture::assert_may_drop(&[
            "(vec file)",
            "(sorted-map string file)",
            "(option file)",
            "(result string file)",
            "(pair file int)",
        ]);
    }

    #[test]
    fn a_prelude_type_without_drop_none_may_drop() {
        PlainFixture::assert_may_drop(&["io-error", "(iterator int)"]);
    }

    #[test]
    fn a_function_and_a_trait_object_may_drop() {
        PlainFixture::assert_may_drop(&["(fn () int)", "(box drawn)"]);
    }

    #[test]
    fn a_recursive_type_is_plain_when_nothing_on_its_cycle_may_drop() {
        PlainFixture::assert_plain(&["numbers"]);
        PlainFixture::assert_may_drop(&["files", "left", "right"]);
    }

    #[test]
    fn a_type_that_nests_in_itself_without_end_may_drop() {
        PlainFixture::assert_may_drop(&["(nested int)"]);
    }

    #[test]
    fn a_destructor_runs_wherever_a_dropped_part_has_one() {
        for value_type in [
            "session",
            "lease",
            "(option session)",
            "(vec (tracked int))",
            "(pair file session)",
            "outer",
        ] {
            assert!(PlainFixture::runs_destructor(value_type), "{value_type}");
        }
    }

    #[test]
    fn no_destructor_is_known_to_run_behind_a_borrow_or_in_an_unknown_part() {
        for value_type in [
            "point",
            "file",
            "(ref session)",
            "(view session)",
            "(writer session)",
            "(fn () session)",
            "(box drawn)",
            "item",
            "(nested int)",
        ] {
            assert!(!PlainFixture::runs_destructor(value_type), "{value_type}");
        }
    }

    #[test]
    fn a_type_that_nests_in_itself_along_two_paths_is_judged_in_bounded_time() {
        let declarations = format!(
            "{} (defenum (forked item)
                 (left-fork (box (forked (vec item))))
                 (right-fork (box (forked (option item))))
                 (leaf item))",
            PlainFixture::DECLARATIONS
        );
        assert!(!PlainFixture::declaring(&declarations, "(forked int)").is_plain());
    }

    #[test]
    fn asking_again_gives_the_same_answer() {
        let fixture = PlainFixture::holding("(pair point session)");
        let plain_drop = PlainDrop::new(fixture.typed.program());
        let held = fixture.held_type();
        assert!(!plain_drop.is_plain(held));
        assert!(!plain_drop.is_plain(held));
    }
}
