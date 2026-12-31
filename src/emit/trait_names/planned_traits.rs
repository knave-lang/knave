use std::cell::OnceCell;

use super::trait_method_names::{RenamedMethods, TraitMethodNames};
use crate::core::ModuleId;
use crate::emit::trait_scope::TraitScope;
use crate::emit::trait_scopes::TraitScopes;
use crate::types::{TypedDefinition, TypedProgram};

pub struct PlannedTraits<'p> {
    program: &'p TypedProgram,
    scopes: TraitScopes<'p>,
    bodies: Vec<&'p TypedDefinition>,
    renamed_methods: OnceCell<RenamedMethods>,
}

impl<'p> PlannedTraits<'p> {
    pub(in crate::emit) fn new(
        program: &'p TypedProgram,
        bodies: &[(ModuleId, &'p TypedDefinition)],
    ) -> Self {
        let mut scopes = TraitScopes::new(program);
        for (module, body) in bodies {
            scopes.record_uses(*module, &body.value);
        }
        Self {
            program,
            scopes,
            bodies: bodies.iter().map(|(_, body)| *body).collect(),
            renamed_methods: OnceCell::new(),
        }
    }

    pub(in crate::emit) fn scope(&self, module: ModuleId) -> TraitScope<'_> {
        self.scopes.of_module(module)
    }

    pub(in crate::emit) fn method_names(&self) -> TraitMethodNames<'_> {
        let renamed = (self.renamed_methods)
            .get_or_init(|| RenamedMethods::of(self.program, &self.scopes, &self.bodies));
        TraitMethodNames::new(self.program, renamed)
    }
}

#[cfg(test)]
mod tests {
    use super::PlannedTraits;
    use crate::core::ModulePath;
    use crate::typed_fixtures::TypedProgramFixture;

    struct NameFixture {
        source: TypedProgramFixture,
    }

    impl NameFixture {
        const MODULE: &'static str = "fixture";
        const TRAIT: &'static str = "(deftrait captures (size! (fn ((mut self)) int)))";

        fn implemented_for(implementor: &str, declarations: &str) -> Self {
            let source = format!(
                "{declarations} {} (impl captures {implementor} (size! (p) 7)) (defn main () 1)",
                Self::TRAIT
            );
            Self::of(&source)
        }

        fn of(source: &str) -> Self {
            Self {
                source: TypedProgramFixture::new(source),
            }
        }

        fn in_module(mut self, path: &str) -> Self {
            let program = self.source.program_mut();
            let mut modules = program.modules.iter_mut();
            let module = modules
                .find(|module| module.path.as_str() == Self::MODULE)
                .expect("the source is a module");
            module.path = ModulePath::new(path);
            self
        }

        fn implemented_for_a_rust_type(text: &str) -> Self {
            Self::implemented_for("pattern", &format!("(deftype pattern (rust \"{text}\"))"))
        }

        fn new_name(&self) -> String {
            let mut names = self.new_names().into_iter();
            names.next().expect("the method has a new name")
        }

        fn new_names(&self) -> Vec<String> {
            let traits = PlannedTraits::new(self.source.program(), &[]);
            let renamed = traits.method_names().renamed();
            let mut names: Vec<String> = renamed.map(|(name, _)| name.to_string()).collect();
            names.sort();
            names
        }

        fn renames_the_method(&self) -> bool {
            let traits = PlannedTraits::new(self.source.program(), &[]);
            traits.method_names().renamed().next().is_some()
        }
    }

    #[test]
    fn a_method_on_a_type_of_the_standard_library_is_named_after_its_trait() {
        for text in ["std::time::Duration", "Vec<i64>", "(i64, String)"] {
            let fixture = NameFixture::implemented_for_a_rust_type(text);
            assert_eq!(fixture.new_name(), "captures_size", "{text}");
        }
    }

    #[test]
    fn a_method_on_a_type_that_a_crate_may_define_also_names_its_module_and_a_number() {
        for text in [
            "finder::Pattern",
            "std::sync::Arc<finder::Pattern>",
            "Pattern",
        ] {
            let fixture = NameFixture::implemented_for_a_rust_type(text);
            assert_eq!(fixture.new_name(), "fixture_captures_size_2", "{text}");
        }
    }

    #[test]
    fn a_method_of_a_program_whose_text_may_name_a_crate_is_numbered() {
        for declarations in [
            r#"(deftype pattern (rust "finder::Pattern"))"#,
            r#"(deftype (held item) (rust "Vec<{0}>") (int "finder::Numbers"))"#,
            r#"(defenum lamp (rust "finder::Lamp") (lit int) dark)"#,
            r#"(deftrait searched (rust "finder::Searched") int)"#,
            r#"(def limit (rust "finder::LIMIT" int))"#,
            r#"(def mark (rust "finder::mark({0})" (fn (int) int)))"#,
            r#"(defn mark (n) ((rust "finder::mark({0})" (fn (int) int)) n))"#,
            r#"(deftrait shown (seen (fn ((ref self)) int)))
               (impl shown int (seen (n) ((rust "finder::mark({0})" (fn (int) int)) 1)))"#,
            r#"(deftrait shown (seen (fn ((ref self)) int)
                 ((rust "finder::mark({0})" (fn (int) int)) 1)))"#,
            r#"(def marks (rust "vec![{0}]" (fn (int) (vec int))
                 (lent (ref (slice int)) "finder::marks({0})")))"#,
            r#"(text-view (vec (ref (own str))) (vec str) "finder::views({0})")"#,
        ] {
            let fixture = NameFixture::implemented_for("int", declarations);
            assert_eq!(
                fixture.new_name(),
                "fixture_captures_size_2",
                "{declarations}"
            );
        }
    }

    #[test]
    fn a_method_of_a_program_whose_texts_name_only_the_standard_library_is_named_after_its_trait() {
        for declarations in [
            "",
            r#"(deftrait hashed (rust "std::hash::Hash") int)"#,
            r#"(def exit (rust "std::process::exit({0} as i32)" (fn (int) unit)))"#,
            r#"(def grown (rust "{0} + 1" (fn (int) int)))"#,
        ] {
            let fixture = NameFixture::implemented_for("(box a)", declarations);
            assert_eq!(fixture.new_name(), "captures_size", "{declarations}");
        }
    }

    #[test]
    fn a_new_name_that_is_the_getter_of_a_field_also_names_its_module() {
        let declarations = r#"
            (defstruct crate :captures-size int)
            (defstruct pallet :captures-size int)
            (type size-of (where ((a (has :captures-size int))) (fn ((ref a)) int)))
            (defn size-of (item) (:captures-size item))"#;
        let fixture = NameFixture::implemented_for("int", declarations);
        assert_eq!(fixture.new_name(), "fixture_captures_size");
    }

    #[test]
    fn a_new_name_with_its_module_that_another_trait_declares_is_numbered() {
        let declarations = r#"
            (deftrait shown
              (captures-size (fn ((ref self)) int))
              (fixture-captures-size (fn ((ref self)) int)))"#;
        let fixture = NameFixture::implemented_for("int", declarations);
        assert_eq!(fixture.new_name(), "fixture_captures_size_2");
    }

    #[test]
    fn a_name_that_two_methods_share_in_a_module_that_starts_with_a_digit_is_an_identifier() {
        let fixture = NameFixture::of(
            "(deftrait captures (by-size! (fn ((mut self)) int)))
            (deftrait captures-by (size! (fn ((mut self)) int)))
            (impl captures int (by-size! (n) 7))
            (impl captures-by int (size! (n) 8))
            (defn main () 1)",
        );
        assert_eq!(
            fixture.in_module("games/2048").new_names(),
            ["_2048_captures_by_size", "_2048_captures_by_size_2"]
        );
    }

    #[test]
    fn a_name_that_starts_as_a_rust_method_in_a_module_that_starts_with_a_digit_is_an_identifier() {
        let fixture = NameFixture::of(
            "(deftrait push (label! (fn ((mut self)) int)))
            (impl push int (label! (n) 7))
            (defn main () 1)",
        );
        let fixture = fixture.in_module("01-vectors");
        assert_eq!(fixture.new_name(), "_01_vectors_push_label");
    }

    #[test]
    fn a_numbered_name_in_a_module_that_starts_with_a_digit_is_an_identifier() {
        let fixture = NameFixture::implemented_for_a_rust_type("finder::Pattern");
        let fixture = fixture.in_module("days/2024");
        assert_eq!(fixture.new_name(), "_2024_captures_size_2");
    }

    #[test]
    fn a_method_is_renamed_beside_a_rust_trait_only_outside_the_rust_prelude() {
        for (path, is_renamed) in [
            ("Clone", false),
            ("std::clone::Clone", false),
            ("std::hash::Hash", true),
        ] {
            let declarations = format!(
                r#"(defstruct crate :weight int)
                (deftrait copied (rust "{path}") int)
                (deftrait (both captures copied) (seen (fn ((ref self)) int)))"#
            );
            let fixture = NameFixture::implemented_for("crate", &declarations);
            assert_eq!(fixture.renames_the_method(), is_renamed, "{path}");
        }
    }
}
