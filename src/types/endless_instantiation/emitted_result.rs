use super::TypeShape;
use crate::types::ty::Type;

pub(super) struct EmittedResult;

impl EmittedResult {
    pub(super) fn of_lambda(returned: Type, checked: &Type) -> Type {
        match checked {
            Type::Function(kind, parameters, _) => {
                Type::Function(*kind, parameters.clone(), Box::new(returned))
            }
            _ => checked.clone(),
        }
    }

    pub(super) fn of_call(called: Type) -> Type {
        match called {
            Type::Function(_, _, result) => *result,
            other => other,
        }
    }

    pub(super) fn without_references(called: Type) -> Type {
        match called {
            Type::Function(kind, parameters, result) => {
                let result = TypeShape::of(&result).without_references();
                Type::Function(kind, parameters, Box::new(result))
            }
            other => other,
        }
    }

    pub(super) fn of_branches(branches: Vec<Type>) -> Type {
        let smallest = branches
            .into_iter()
            .min_by_key(|branch| TypeShape::of(branch).size());
        smallest.unwrap_or_else(Type::unit)
    }
}

#[cfg(test)]
mod tests {
    use super::EmittedResult;
    use crate::types::ClosureKind;
    use crate::types::ty::Type;

    #[test]
    fn branches_agree_on_the_type_with_the_fewest_references() {
        let unit = Type::unit();
        let lent = Type::shared(unit.clone());
        assert_eq!(
            EmittedResult::of_branches(vec![lent.clone(), unit.clone()]),
            unit
        );
        assert_eq!(EmittedResult::of_branches(vec![unit.clone(), lent]), unit);
    }

    #[test]
    fn a_lambda_returns_the_type_that_its_body_emits() {
        let (unit, lent) = (Type::unit(), Type::shared(Type::unit()));
        let returning = |result| Type::Function(ClosureKind::Fn, Vec::new(), Box::new(result));
        let checked = returning(lent.clone());
        assert_eq!(
            EmittedResult::of_lambda(unit.clone(), &checked),
            returning(unit.clone())
        );
        assert_eq!(EmittedResult::of_lambda(unit, &lent), lent);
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
        assert_eq!(called, returning(unit));
        assert_eq!(EmittedResult::without_references(lent.clone()), lent);
    }
}
