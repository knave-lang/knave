use rustc_hash::FxHashMap;

use crate::core::BindingId;
use crate::modules::ModuleSources;
use crate::types::declarations::EnumDefinition;
use crate::types::instantiation::TypeShape;
use crate::types::rust_types::RustType;
use crate::types::ty::Type;
use crate::types::typed::TypedProgram;

pub(in crate::types::instantiation) struct ValuelessTypes<'p> {
    program: &'p TypedProgram,
    known: FxHashMap<Type, bool>,
    enclosing: Vec<Type>,
}

impl<'p> ValuelessTypes<'p> {
    pub(in crate::types::instantiation) fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            known: FxHashMap::default(),
            enclosing: Vec::new(),
        }
    }

    pub(in crate::types::instantiation) fn is_valueless(&mut self, ty: &Type) -> bool {
        if let Some(known) = self.known.get(ty) {
            return *known;
        }
        self.known.insert(ty.clone(), false);
        self.enclosing.push(ty.clone());
        let is_valueless = self.judge(ty);
        self.enclosing.pop();
        self.known.insert(ty.clone(), is_valueless);
        is_valueless
    }

    fn judge(&mut self, ty: &Type) -> bool {
        let Type::Named(binding, arguments) = ty else {
            return self.is_any_valueless(ty.parts());
        };
        let types = self.program.declarations.types();
        if let Some(declared) = types.enums().get(*binding) {
            return self.lacks_every_variant(declared, arguments);
        }
        if let Some(declared) = types.structs().get(*binding) {
            let fields = declared.instantiated_fields(arguments);
            return self.is_any_valueless(fields.iter().map(|(_, field)| field));
        }
        let named = types.rust_types().get(*binding);
        named.is_some_and(RustType::is_uninhabited)
            || self.is_written_by_the_program(*binding)
            || self.is_any_valueless(ty.parts())
    }

    fn lacks_every_variant(&mut self, declared: &EnumDefinition, arguments: &[Type]) -> bool {
        (0..declared.variants.len()).all(|variant| {
            let payload = declared.instantiated_payload(variant, arguments);
            self.is_any_valueless(payload.iter().flatten())
        })
    }

    fn is_any_valueless<'t>(&mut self, held: impl IntoIterator<Item = &'t Type>) -> bool {
        held.into_iter()
            .any(|held| !self.outgrows_an_enclosing_type(held) && self.is_valueless(held))
    }

    fn outgrows_an_enclosing_type(&self, held: &Type) -> bool {
        let size = TypeShape::of(held).size();
        let mut enclosing = self.enclosing.iter();
        enclosing.any(|outer| outer.shares_head_with(held) && TypeShape::of(outer).size() < size)
    }

    fn is_written_by_the_program(&self, binding: BindingId) -> bool {
        let kind = self.program.bindings.get(binding).kind();
        let mut modules = self.program.modules.iter();
        modules.any(|module| {
            Some(module.id) == kind.defining_module() && !ModuleSources::is_prelude(&module.path)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::ValuelessTypes;
    use crate::typed_fixtures::TypedProgramFixture;

    struct FieldFixture;

    impl FieldFixture {
        fn is_valueless(field: &str) -> bool {
            let typed = TypedProgramFixture::new(&format!(
                r#"(deftype never (rust "std::convert::Infallible"))
                   (deftype unknown (rust "std::process::ExitCode"))
                   (defenum void)
                   (defenum (choice a) (chosen a) (skipped))
                   (defenum (chain a) (link a (chain a)) (end))
                   (defenum (nested a) (deeper a (nested (vec a))))
                   (defstruct (cell a) :inner a)
                   (defstruct sealed :inner never)
                   (defstruct holder :field {field})
                   (defn main () (println 1))"#
            ));
            let program = typed.program();
            let structs = program.declarations.types().structs();
            let named = |binding| program.bindings.get(binding).name() == "holder";
            let mut fields = structs.iter().filter(|(binding, _)| named(*binding));
            let (_, holder) = fields.next().expect("the source declares the holder");
            let field = holder.field("field").expect("the holder has the field");
            ValuelessTypes::new(program).is_valueless(field)
        }
    }

    #[test]
    fn a_type_that_may_have_no_values_is_valueless() {
        for field in [
            "never",
            "infallible",
            "void",
            "sealed",
            "(cell never)",
            "(cell (cell infallible))",
            "(pair int void)",
            "(fn (int) never)",
            "unknown",
            "(box void)",
            "(result never void)",
        ] {
            assert!(FieldFixture::is_valueless(field), "{field}");
        }
    }

    #[test]
    fn a_type_with_values_is_not_valueless() {
        for field in [
            "int",
            "(vec int)",
            "(cell int)",
            "(choice int)",
            "(chain int)",
            "(option never)",
            "(result int infallible)",
            "(nested int)",
        ] {
            assert!(!FieldFixture::is_valueless(field), "{field}");
        }
    }
}
