use crate::core::PrimitiveType;
use crate::types::{Type, Unborrowed};

pub struct Operands {
    primitives: Vec<PrimitiveType>,
}

impl Operands {
    pub fn of(types: &[Type]) -> Option<Self> {
        (types.iter())
            .map(|operand| Self::held_primitive(operand))
            .collect::<Option<_>>()
            .map(|primitives| Self { primitives })
    }

    pub fn primitives(&self) -> &[PrimitiveType] {
        &self.primitives
    }

    pub fn shared_number(&self) -> Option<PrimitiveType> {
        match self.primitives.as_slice() {
            [left, right] if left == right && Self::is_number(*left) => Some(*left),
            _ => None,
        }
    }

    fn held_primitive(operand: &Type) -> Option<PrimitiveType> {
        match Unborrowed::of(operand) {
            Type::Primitive(PrimitiveType::Char | PrimitiveType::U128) => None,
            Type::Primitive(primitive) => Some(*primitive),
            _ => None,
        }
    }

    fn is_number(primitive: PrimitiveType) -> bool {
        primitive.is_integer() || primitive.is_float()
    }
}

#[cfg(test)]
mod tests {
    use super::Operands;
    use crate::core::PrimitiveType;
    use crate::types::Type;

    struct OperandsFixture;

    impl OperandsFixture {
        fn shared_number(primitives: &[PrimitiveType]) -> Option<PrimitiveType> {
            let types: Vec<Type> = (primitives.iter()).map(|p| Type::Primitive(*p)).collect();
            Operands::of(&types)?.shared_number()
        }
    }

    #[test]
    fn two_operands_of_one_number_type_share_it() {
        for number in [PrimitiveType::I64, PrimitiveType::F32] {
            assert_eq!(
                OperandsFixture::shared_number(&[number, number]),
                Some(number)
            );
        }
    }

    #[test]
    fn other_operands_share_no_number_type() {
        let refused: [&[PrimitiveType]; 4] = [
            &[PrimitiveType::I64],
            &[PrimitiveType::I64, PrimitiveType::I32],
            &[PrimitiveType::Bool, PrimitiveType::Bool],
            &[PrimitiveType::U128, PrimitiveType::U128],
        ];
        for primitives in refused {
            assert_eq!(OperandsFixture::shared_number(primitives), None);
        }
    }

    #[test]
    fn only_a_primitive_that_a_value_holds_is_an_operand() {
        let borrowed = Type::shared(Type::mutable(Type::bool()));
        let operands = Operands::of(&[borrowed]).expect("a borrowed bool is an operand");
        assert_eq!(operands.primitives(), [PrimitiveType::Bool]);
        assert!(Operands::of(&[Type::Primitive(PrimitiveType::Char)]).is_none());
        assert!(Operands::of(&[Type::Var(crate::types::TypeVar::new(0))]).is_none());
    }
}
