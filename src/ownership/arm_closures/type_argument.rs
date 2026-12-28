use crate::ownership::regions::{UserRust, UserRustTypes};
use crate::types::Type;

#[derive(PartialEq)]
pub enum TypeArgument {
    Settled(Type),
    HoldsFunction,
    NamesUserRust,
}

impl TypeArgument {
    pub fn of(argument: &Type, user_rust: UserRust<'_>) -> Self {
        if UserRustTypes::of(user_rust).occur_in(argument) {
            Self::NamesUserRust
        } else if argument.holds_function() {
            Self::HoldsFunction
        } else {
            Self::Settled(argument.without_written_lifetimes())
        }
    }

    pub fn surely_differs_from(&self, other: &Self) -> bool {
        ![self, other].contains(&&Self::NamesUserRust) && self != other
    }
}

#[cfg(test)]
mod tests {
    use super::TypeArgument;
    use crate::ownership::regions::UserRust;
    use crate::types::{ClosureKind, Type, TypedSource};

    struct FunctionTypes;

    impl FunctionTypes {
        fn argument(kind: ClosureKind) -> TypeArgument {
            let program = TypedSource::expand("(defn main () (println 1))").typed();
            let function = Type::Function(kind, Vec::new(), Box::new(Type::bool()));
            TypeArgument::of(&function, UserRust::of(&program))
        }
    }

    #[test]
    fn two_types_that_hold_a_function_do_not_differ() {
        let [function, other] = [ClosureKind::Fn, ClosureKind::FnMut].map(FunctionTypes::argument);
        assert!(!function.surely_differs_from(&other));
    }

    #[test]
    fn two_settled_types_differ() {
        let settled = TypeArgument::Settled(Type::bool());
        assert!(!settled.surely_differs_from(&TypeArgument::Settled(Type::bool())));
        assert!(settled.surely_differs_from(&TypeArgument::HoldsFunction));
        assert!(TypeArgument::HoldsFunction.surely_differs_from(&settled));
    }

    #[test]
    fn a_type_that_names_user_rust_can_be_any_other_type() {
        let settled = TypeArgument::Settled(Type::bool());
        assert!(!settled.surely_differs_from(&TypeArgument::NamesUserRust));
        assert!(!TypeArgument::NamesUserRust.surely_differs_from(&TypeArgument::HoldsFunction));
    }
}
