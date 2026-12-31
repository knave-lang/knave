use rustc_hash::FxHashMap;

use crate::core::PrimitiveType;
use crate::types::ty::{Type, TypeVar};

pub(in crate::types) struct NeverResult;

impl NeverResult {
    const TYPE: Type = Type::Primitive(PrimitiveType::Never);

    pub(in crate::types) fn opened(ty: Type, fresh: impl FnOnce() -> Type) -> Type {
        if Self::ends(&ty) {
            Self::replaced(ty, fresh())
        } else {
            ty
        }
    }

    pub(super) fn left_by(ty: &Type, unset: TypeVar) -> Type {
        ty.substitute_vars(&FxHashMap::from_iter([(unset, Self::TYPE)]))
    }

    pub(super) fn open_variable(ty: &Type) -> Option<TypeVar> {
        match ty {
            Type::Var(var) => Some(*var),
            Type::Function(_, parameters, result) => Self::open_variable(result).filter(|var| {
                !parameters
                    .iter()
                    .any(|part| part.contains(&Type::Var(*var)))
            }),
            _ => None,
        }
    }

    fn ends(ty: &Type) -> bool {
        match ty {
            Type::Function(_, _, result) => Self::ends(result),
            _ => *ty == Self::TYPE,
        }
    }

    fn replaced(ty: Type, result: Type) -> Type {
        match ty {
            Type::Function(kind, parameters, inner) => {
                Type::Function(kind, parameters, Box::new(Self::replaced(*inner, result)))
            }
            _ => result,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::NeverResult;
    use crate::types::ClosureKind;
    use crate::types::ty::Type;

    #[test]
    fn a_never_result_opens_inside_the_function_that_returns_it() {
        let returning = |result| Type::Function(ClosureKind::Fn, Vec::new(), Box::new(result));
        let nested = returning(returning(NeverResult::TYPE));
        let opened = NeverResult::opened(nested, Type::unit);
        assert_eq!(opened, returning(returning(Type::unit())));
    }

    #[test]
    fn another_result_keeps_its_type() {
        let opened = NeverResult::opened(Type::bool(), || panic!("nothing is open"));
        assert_eq!(opened, Type::bool());
    }
}
