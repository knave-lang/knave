use std::cell::RefCell;

use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::{BindingId, RustDrop};
use crate::types::{CopyRules, Declarations, Destructors, EnumDefinition, Type, TypedProgram};

pub struct PlainDrop<'p> {
    declarations: &'p Declarations,
    copy: CopyRules<'p>,
    dropping_traits: Vec<BindingId>,
    answers: RefCell<FxHashMap<Type, bool>>,
}

impl<'p> PlainDrop<'p> {
    const LARGEST_JUDGED_TYPE: usize = 256;

    pub fn new(program: &'p TypedProgram) -> Self {
        let declarations = &program.declarations;
        Self {
            declarations,
            copy: CopyRules::new(declarations, &program.generics),
            dropping_traits: Destructors::new(declarations.traits()).implemented_traits(),
            answers: RefCell::default(),
        }
    }

    pub fn is_plain(&self, ty: &Type) -> bool {
        if let Some(known) = self.answers.borrow().get(ty) {
            return *known;
        }
        let plain = self.reaches_only_plain(ty, &mut FxHashSet::default());
        self.answers.borrow_mut().insert(ty.clone(), plain);
        plain
    }

    pub fn every_part(&self, ty: &Type) -> Option<FxHashSet<Type>> {
        let mut reached = FxHashSet::default();
        (self.reaches_only_known(ty, &mut reached)).then_some(reached)
    }

    fn reaches_only_known(&self, ty: &Type, reached: &mut FxHashSet<Type>) -> bool {
        if !reached.insert(ty.clone()) {
            return true;
        }
        match ty {
            Type::Primitive(_) | Type::Generic(_) => true,
            Type::Function(..) | Type::TraitObject(_) | Type::Var(_) => false,
            Type::Ref(_, value) | Type::Mut(_, value) => self.reaches_only_known(value, reached),
            Type::Named(..) => {
                Self::node_count(ty) <= Self::LARGEST_JUDGED_TYPE
                    && self.dropped_parts(ty).is_some_and(|parts| {
                        (parts.iter()).all(|part| self.reaches_only_known(part, reached))
                    })
            }
        }
    }

    fn reaches_only_plain(&self, ty: &Type, reached: &mut FxHashSet<Type>) -> bool {
        match ty {
            Type::Primitive(_) | Type::Ref(..) | Type::Mut(..) => true,
            Type::Function(..) | Type::TraitObject(_) | Type::Var(_) => false,
            Type::Generic(_) => self.copy.is_copy(ty),
            Type::Named(..) => {
                let already_reached = !reached.insert(ty.clone());
                already_reached
                    || !self.has_destructor(ty)
                        && (self.copy.is_copy(ty) || self.drops_only_plain_parts(ty, reached))
            }
        }
    }

    fn drops_only_plain_parts(&self, ty: &Type, reached: &mut FxHashSet<Type>) -> bool {
        Self::node_count(ty) <= Self::LARGEST_JUDGED_TYPE
            && self.dropped_parts(ty).is_some_and(|parts| {
                parts
                    .iter()
                    .all(|part| self.reaches_only_plain(part, reached))
            })
    }

    fn node_count(ty: &Type) -> usize {
        1 + ty.parts().into_iter().map(Self::node_count).sum::<usize>()
    }

    fn has_destructor(&self, ty: &Type) -> bool {
        let traits = self.declarations.traits().table();
        self.dropping_traits
            .iter()
            .any(|dropping| traits.rows(*dropping).fits_subject(ty))
    }

    fn dropped_parts(&self, ty: &Type) -> Option<Vec<Type>> {
        let Type::Named(binding, arguments) = ty else {
            return None;
        };
        let types = self.declarations.types();
        if let Some(definition) = types.structs().get(*binding) {
            let fields = definition.instantiated_fields(arguments).into_iter();
            return Some(fields.map(|(_, field)| field).collect());
        }
        let rust_type = types.rust_types().get(*binding);
        if rust_type.is_some_and(|rust_type| rust_type.drop == RustDrop::Unstated) {
            return None;
        }
        match types.enums().get(*binding) {
            Some(definition) => Self::payload_types(definition, arguments),
            None => rust_type.map(|_| arguments.clone()),
        }
    }

    fn payload_types(definition: &EnumDefinition, arguments: &[Type]) -> Option<Vec<Type>> {
        let payloads: Option<Vec<Vec<Type>>> = (0..definition.variants.len())
            .map(|variant| definition.instantiated_payload(variant, arguments))
            .collect();
        payloads.map(|payloads| payloads.concat())
    }
}

#[cfg(test)]
mod tests {
    use super::PlainDrop;
    use crate::typed_fixtures::TypedProgramFixture;
    use crate::types::Type;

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
    fn asking_again_gives_the_same_answer() {
        let fixture = PlainFixture::holding("(pair point session)");
        let plain_drop = PlainDrop::new(fixture.typed.program());
        let held = fixture.held_type();
        assert!(!plain_drop.is_plain(held));
        assert!(!plain_drop.is_plain(held));
    }
}
