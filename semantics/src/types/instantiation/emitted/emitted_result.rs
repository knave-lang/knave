use crate::types::instantiation::TypeShape;
use crate::types::ty::Type;

pub(in crate::types::instantiation) struct EmittedResult;

impl EmittedResult {
    pub(in crate::types::instantiation) fn of_lambda(
        checked: &Type,
        parameters: Vec<Type>,
        returned: Type,
    ) -> Type {
        match checked {
            Type::Function(kind, ..) => Type::Function(*kind, parameters, Box::new(returned)),
            _ => checked.clone(),
        }
    }

    pub(in crate::types::instantiation) fn of_call(called: Type) -> Type {
        match called {
            Type::Function(_, _, result) => *result,
            other => other,
        }
    }

    pub(in crate::types::instantiation) fn without_references(called: Type) -> Type {
        match called {
            Type::Function(kind, parameters, result) => {
                let result = TypeShape::of(&result).without_references();
                Type::Function(kind, parameters, Box::new(result))
            }
            value => TypeShape::of(&value).without_references(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::EmittedResult;
    use crate::types::ClosureKind;
    use crate::types::ty::Type;

    #[test]
    fn a_lambda_returns_the_type_that_its_body_emits() {
        let (unit, lent) = (Type::unit(), Type::shared(Type::unit()));
        let returning = |result| Type::Function(ClosureKind::Fn, Vec::new(), Box::new(result));
        let checked = returning(lent.clone());
        assert_eq!(
            EmittedResult::of_lambda(&checked, Vec::new(), unit.clone()),
            returning(unit.clone())
        );
        assert_eq!(EmittedResult::of_lambda(&lent, Vec::new(), unit), lent);
    }

    #[test]
    fn a_call_has_the_result_of_the_called_function() {
        let (unit, lent) = (Type::unit(), Type::shared(Type::unit()));
        let called = Type::Function(ClosureKind::Fn, vec![unit], Box::new(lent.clone()));
        assert_eq!(EmittedResult::of_call(called), lent);
        assert_eq!(EmittedResult::of_call(lent.clone()), lent);
    }

    #[test]
    fn a_result_without_references_keeps_the_references_of_the_parameters() {
        let (unit, lent) = (Type::unit(), Type::shared(Type::unit()));
        let returning =
            |result| Type::Function(ClosureKind::Fn, vec![lent.clone()], Box::new(result));
        let called = EmittedResult::without_references(returning(lent.clone()));
        assert_eq!(called, returning(unit.clone()));
        assert_eq!(EmittedResult::without_references(lent.clone()), unit);
    }
}
