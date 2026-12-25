use rustc_hash::FxHashMap;

use super::declarations::DeclaredVariant;
use super::enums::EnumDefinition;
use super::payload_lowering::PayloadLowering;
use super::ty::Type;
use super::undeclared_variant::UndeclaredVariant;
use super::unlowered_variant::UnloweredVariant;
use super::variant_shape::VariantShape;
use crate::core::{BindingId, VariantInfo};

#[derive(Clone, Default)]
pub struct EnumTable {
    enums: FxHashMap<BindingId, EnumDefinition>,
}

impl EnumTable {
    pub fn add(&mut self, binding: BindingId, definition: EnumDefinition) {
        self.enums.insert(binding, definition);
    }

    pub fn get(&self, binding: BindingId) -> Option<&EnumDefinition> {
        self.enums.get(&binding)
    }

    pub fn is_rust(&self, binding: BindingId) -> bool {
        self.get(binding)
            .is_some_and(|definition| definition.rust.is_some())
    }

    pub fn get_mut(&mut self, binding: BindingId) -> Option<&mut EnumDefinition> {
        self.enums.get_mut(&binding)
    }

    pub(super) fn variant_shape(&self, info: VariantInfo) -> Box<dyn VariantShape + '_> {
        let Some(definition) = self.get(info.owner) else {
            return Box::new(UndeclaredVariant::new(info.arity));
        };
        let variant = &definition.variants[info.index];
        match variant.lowering {
            PayloadLowering::Failed => Box::new(UnloweredVariant::new(variant)),
            PayloadLowering::Complete => Box::new(DeclaredVariant::new(definition, info.index)),
        }
    }

    pub fn result_error<'t>(&self, function: &'t Type) -> Option<&'t Type> {
        let Type::Function(_, _, result) = function else {
            return None;
        };
        let Type::Named(binding, arguments) = result.as_ref() else {
            return None;
        };
        let definition = self.get(*binding)?;
        (definition.is_result_shaped() && arguments.len() == 2).then(|| &arguments[1])
    }

    pub fn iter(&self) -> impl Iterator<Item = (BindingId, &EnumDefinition)> {
        self.enums
            .iter()
            .map(|(binding, definition)| (*binding, definition))
    }
}

#[cfg(test)]
mod tests {
    use crate::types::declarations::DeclarationsFixture;
    use crate::types::{ClosureKind, Type};

    const SOURCE: &str = "
        (use kernel enum struct)
        (struct point)
        (enum level (rust \"Level\") low high)
        (enum mood calm angry)
        (defenum (either a b) (left a) (right b))
        (defn main () (do))";

    #[test]
    fn only_an_enum_backed_by_rust_is_a_rust_enum() {
        let declarations = DeclarationsFixture::new(SOURCE);
        let enums = declarations.types().enums();
        assert!(enums.is_rust(declarations.type_named("level")));
        assert!(!enums.is_rust(declarations.type_named("mood")));
        assert!(!enums.is_rust(declarations.type_named("point")));
    }

    #[test]
    fn an_enum_with_two_type_arguments_that_is_no_result_has_no_error() {
        let declarations = DeclarationsFixture::new(SOURCE);
        let either = declarations.type_named("either");
        let returned = Type::Named(either, vec![Type::unit(), Type::bool()]);
        let function = Type::Function(ClosureKind::Fn, Vec::new(), Box::new(returned));
        assert_eq!(declarations.types().enums().result_error(&function), None);
    }
}
