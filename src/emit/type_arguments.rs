use super::fragment::Code;
use super::template::type_names::TypeNames;
use crate::types::Type;

#[derive(Clone, Default)]
pub struct TypeArguments<'p> {
    arguments: Vec<TypeArgument<'p>>,
}

#[derive(Clone)]
struct TypeArgument<'p> {
    parameter: String,
    ty: Type,
    rust: Code,
    names: TypeNames<'p>,
}

impl<'p> TypeArguments<'p> {
    pub fn new(
        bindings: Vec<(String, Type)>,
        names: TypeNames<'p>,
        spelling: impl Fn(&Type) -> String,
    ) -> Self {
        let arguments = bindings
            .into_iter()
            .map(|(parameter, ty)| TypeArgument {
                parameter,
                rust: Code::atom(spelling(&ty)),
                ty,
                names,
            })
            .collect();
        Self { arguments }
    }

    pub fn rust_type(&self, parameter: &str) -> Option<Code> {
        self.argument(parameter)
            .map(|argument| argument.rust.clone())
    }

    pub fn shown_name(&self, parameter: &str) -> Option<Code> {
        self.argument(parameter)
            .map(|argument| argument.names.shown(&argument.ty, &argument.rust))
    }

    pub fn bind_a_reference(&self, ty: &Type) -> bool {
        ty.is_reference() && self.arguments.iter().any(|argument| argument.ty == *ty)
    }

    fn argument(&self, parameter: &str) -> Option<&TypeArgument<'p>> {
        self.arguments
            .iter()
            .find(|argument| argument.parameter == parameter)
    }
}

#[cfg(test)]
mod tests {
    use rustc_hash::FxHashMap;

    use super::TypeArguments;
    use crate::core::{BindingArena, PrimitiveType};
    use crate::emit::fragment::Code;
    use crate::emit::template::type_names::TypeNames;
    use crate::types::{Type, TypeDisplay};

    struct TargetLookup;

    impl TargetLookup {
        fn text(lookup: impl Fn(&TypeArguments) -> Option<Code>) -> Option<String> {
            let (bindings, generics) = (BindingArena::default(), FxHashMap::default());
            let names = TypeNames::new(TypeDisplay::new(&bindings, &generics));
            let target = Type::Primitive(PrimitiveType::I64);
            let types = TypeArguments::new(vec![("target".to_string(), target)], names, |_| {
                "i64".to_string()
            });
            lookup(&types).map(|code| code.text())
        }
    }

    #[test]
    fn finds_the_rust_type_of_a_parameter() {
        let rust = TargetLookup::text(|types| types.rust_type("target"));
        assert_eq!(rust.as_deref(), Some("i64"));
        assert_eq!(TargetLookup::text(|types| types.rust_type("other")), None);
    }

    #[test]
    fn finds_the_shown_name_of_a_parameter() {
        let shown = TargetLookup::text(|types| types.shown_name("target"));
        assert_eq!(shown.as_deref(), Some("\"int\""));
        assert_eq!(TargetLookup::text(|types| types.shown_name("other")), None);
    }

    #[test]
    fn a_reference_is_bound_only_by_a_parameter_of_its_own_type() {
        let (bindings, generics) = (BindingArena::default(), FxHashMap::default());
        let names = TypeNames::new(TypeDisplay::new(&bindings, &generics));
        let bound = vec![("item".to_string(), Type::str_ref())];
        let types = TypeArguments::new(bound, names, |_| "&str".to_string());
        assert!(types.bind_a_reference(&Type::str_ref()));
        assert!(!types.bind_a_reference(&Type::shared(Type::str_ref())));
        assert!(!types.bind_a_reference(&Type::Primitive(PrimitiveType::I64)));
    }
}
