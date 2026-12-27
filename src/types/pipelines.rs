mod hidden_values;
mod type_position;

pub use self::hidden_values::HiddenValues;
pub use self::type_position::TypePosition;
use super::rust_types::RustTypeTable;
use super::ty::Type;

#[derive(Clone, Copy)]
pub struct Pipelines<'a> {
    rust_types: &'a RustTypeTable,
}

impl<'a> Pipelines<'a> {
    pub fn new(rust_types: &'a RustTypeTable) -> Self {
        Self { rust_types }
    }

    pub fn is_pipeline(&self, ty: &Type) -> bool {
        self.yielded_item(ty).is_some()
    }

    pub fn yielded_item<'t>(&self, ty: &'t Type) -> Option<&'t Type> {
        let Type::Named(binding, arguments) = ty else {
            return None;
        };
        arguments.get(self.rust_types.yielded_position(*binding)?)
    }

    pub fn may_hold_a_closure(&self, ty: &Type) -> bool {
        match ty {
            Type::Function(..) => true,
            Type::Ref(_, inner) | Type::Mut(_, inner) => self.may_hold_a_closure(inner),
            Type::Named(_, arguments) => {
                self.is_pipeline(ty)
                    || arguments
                        .iter()
                        .any(|argument| self.may_hold_a_closure(argument))
            }
            Type::Var(_) | Type::Generic(_) | Type::Primitive(_) | Type::TraitObject(_) => false,
        }
    }

    pub fn hidden_in(&self, ty: &Type, position: TypePosition) -> Option<HiddenValues> {
        match ty {
            Type::Function(..) => position.hides_functions().then_some(HiddenValues::Closures),
            Type::Named(..) if self.is_pipeline(ty) => Some(HiddenValues::Iterators),
            Type::Ref(_, inner) | Type::Mut(_, inner) => self.hidden_in(inner, position.inner()),
            Type::Named(_, arguments) => (arguments.iter())
                .filter_map(|argument| self.hidden_in(argument, position.inner()))
                .reduce(HiddenValues::joined),
            Type::Var(_) | Type::Generic(_) | Type::Primitive(_) | Type::TraitObject(_) => None,
        }
    }

    pub fn has_an_impl_parameter(&self, parameters: &[Type]) -> bool {
        parameters
            .iter()
            .any(|parameter| self.emits_an_impl_parameter(parameter))
    }

    fn emits_an_impl_parameter(&self, parameter: &Type) -> bool {
        match parameter {
            Type::Function(..) => true,
            Type::Named(binding, _) => self.rust_types.is_opaque(*binding),
            _ => false,
        }
    }

    pub fn holds_an_iterator(&self, ty: &Type) -> bool {
        match ty {
            Type::Named(_, arguments) => {
                self.is_pipeline(ty)
                    || arguments
                        .iter()
                        .any(|argument| self.holds_an_iterator(argument))
            }
            Type::Ref(_, inner) | Type::Mut(_, inner) => self.holds_an_iterator(inner),
            Type::Function(..)
            | Type::Var(_)
            | Type::Generic(_)
            | Type::Primitive(_)
            | Type::TraitObject(_) => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Pipelines;
    use crate::core::{BindingId, ClosureKind, ParameterMark};
    use crate::types::{HiddenValues, RustType, RustTypeTable, Type, TypePosition};

    struct PipelineFixture {
        rust_types: RustTypeTable,
    }

    impl PipelineFixture {
        const ITERATOR: BindingId = BindingId::from_index(0);
        const VECTOR: BindingId = BindingId::from_index(1);

        fn new() -> Self {
            let mut rust_types = RustTypeTable::default();
            rust_types.add(Self::ITERATOR, Self::iterator_type());
            rust_types.add(Self::VECTOR, RustType::vector());
            Self { rust_types }
        }

        fn iterator_type() -> RustType {
            let mut rust_type = RustType::spelled("impl Iterator<Item = {0}>");
            rust_type.marks.add(0, ParameterMark::Yielded);
            rust_type
        }

        fn function() -> Type {
            Type::Function(ClosureKind::Fn, Vec::new(), Box::new(Type::bool()))
        }

        fn iterator() -> Type {
            Type::Named(Self::ITERATOR, vec![Type::bool()])
        }

        fn vector(items: Vec<Type>) -> Type {
            Type::Named(Self::VECTOR, items)
        }

        fn hidden_in(&self, ty: &Type, position: TypePosition) -> Option<HiddenValues> {
            Pipelines::new(&self.rust_types).hidden_in(ty, position)
        }
    }

    #[test]
    fn a_signature_hides_a_function_only_outside_other_types() {
        let fixture = PipelineFixture::new();
        let function = PipelineFixture::function();
        let hidden = |ty: &Type| fixture.hidden_in(ty, TypePosition::Signature);
        assert_eq!(hidden(&function), Some(HiddenValues::Closures));
        assert_eq!(hidden(&Type::shared(function.clone())), None);
        assert_eq!(hidden(&PipelineFixture::vector(vec![function])), None);
    }

    #[test]
    fn a_static_result_hides_a_function_at_any_depth() {
        let fixture = PipelineFixture::new();
        let held = PipelineFixture::vector(vec![Type::shared(PipelineFixture::function())]);
        assert_eq!(
            fixture.hidden_in(&held, TypePosition::StaticResult),
            Some(HiddenValues::Closures)
        );
    }

    #[test]
    fn an_iterator_is_hidden_at_any_depth_of_a_signature() {
        let fixture = PipelineFixture::new();
        let held = PipelineFixture::vector(vec![Type::shared(PipelineFixture::iterator())]);
        assert_eq!(
            fixture.hidden_in(&held, TypePosition::Signature),
            Some(HiddenValues::Iterators)
        );
    }

    #[test]
    fn a_type_that_holds_both_hides_both() {
        let fixture = PipelineFixture::new();
        let parts = vec![PipelineFixture::function(), PipelineFixture::iterator()];
        let held = PipelineFixture::vector(parts);
        assert_eq!(
            fixture.hidden_in(&held, TypePosition::StaticResult),
            Some(HiddenValues::ClosuresAndIterators)
        );
    }

    #[test]
    fn a_type_without_functions_or_iterators_hides_nothing() {
        let fixture = PipelineFixture::new();
        let held = PipelineFixture::vector(vec![Type::bool()]);
        assert_eq!(fixture.hidden_in(&held, TypePosition::StaticResult), None);
    }
}
