use super::super::ty::Type;
use crate::core::{PrimitiveType, WideInteger};
use crate::reader::NumberValue;

pub struct LiteralFit;

impl LiteralFit {
    pub fn is_representable(value: &NumberValue) -> bool {
        match value {
            NumberValue::Float(float) => float.is_finite(),
            NumberValue::Integer(_) => true,
        }
    }

    pub fn fits(value: &NumberValue, candidate: &Type) -> bool {
        let Type::Primitive(primitive) = candidate else {
            return false;
        };
        if *primitive == PrimitiveType::Form {
            return true;
        }
        match value {
            NumberValue::Float(float) => {
                primitive.is_float() && Self::is_finite_as(*float, *primitive)
            }
            NumberValue::Integer(_) if primitive.is_float() => true,
            NumberValue::Integer(integer) => primitive
                .integer_range()
                .is_some_and(|range| range.contains(&WideInteger::from(*integer))),
        }
    }

    fn is_finite_as(float: f64, primitive: PrimitiveType) -> bool {
        match primitive {
            PrimitiveType::F32 => (float as f32).is_finite(),
            _ => float.is_finite(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::LiteralFit;
    use crate::core::PrimitiveType;
    use crate::reader::NumberValue;
    use crate::types::ty::Type;

    #[test]
    fn every_number_fits_a_form() {
        let form = Type::Primitive(PrimitiveType::Form);
        assert!(LiteralFit::fits(&NumberValue::Integer(i128::MAX), &form));
        assert!(LiteralFit::fits(&NumberValue::Float(1.5), &form));
    }

    #[test]
    fn a_float_does_not_fit_an_integer_type() {
        let integer = Type::Primitive(PrimitiveType::I64);
        assert!(!LiteralFit::fits(&NumberValue::Float(1.5), &integer));
    }
}
