use super::ty::TypeVar;

pub(super) trait BoundedVariables {
    fn bounded_variables(&self) -> impl Iterator<Item = TypeVar>;
}
