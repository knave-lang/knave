use std::borrow::Borrow;
use std::collections::BTreeSet;

use super::ty::{Lifetime, Type};
use super::type_lifetimes::TypeLifetimes;

pub struct LifetimeTies;

impl LifetimeTies {
    pub fn lent_positions<P: Borrow<Type>>(parameters: &[P], result: &Type) -> Vec<usize> {
        let outputs = TypeLifetimes::of(result).all();
        let tied: BTreeSet<usize> = (Self::inputs(parameters).into_iter())
            .filter(|(_, input)| outputs.iter().any(|output| Self::lends(*input, *output)))
            .map(|(position, _)| position)
            .collect();
        tied.into_iter().collect()
    }

    pub fn signature_names_each_lender(signature: &Type) -> bool {
        match signature {
            Type::Function(_, parameters, result) => Self::name_each_lender(parameters, result),
            _ => true,
        }
    }

    pub fn name_each_lender<P: Borrow<Type>>(parameters: &[P], result: &Type) -> bool {
        let outputs = TypeLifetimes::of(result).all();
        !outputs.contains(&Lifetime::Elided) || Self::inputs(parameters).len() == 1
    }

    fn inputs<P: Borrow<Type>>(parameters: &[P]) -> Vec<(usize, Lifetime)> {
        (parameters.iter().enumerate())
            .flat_map(|(position, parameter)| {
                (TypeLifetimes::of(parameter.borrow()).all().into_iter())
                    .map(move |lifetime| (position, lifetime))
            })
            .collect()
    }

    fn lends(input: Lifetime, output: Lifetime) -> bool {
        output == Lifetime::Elided || input == output
    }
}

#[cfg(test)]
mod tests {
    use super::LifetimeTies;
    use crate::core::{BindingId, ClosureKind, PrimitiveType};
    use crate::types::ty::{Lifetime, Type};

    struct LentText;

    impl LentText {
        fn written(index: u32) -> Type {
            let lifetime = Lifetime::written(BindingId::from_index(index));
            Type::Ref(lifetime, Box::new(Type::Primitive(PrimitiveType::Str)))
        }
    }

    #[test]
    fn an_elided_result_is_lent_from_each_parameter_that_carries_a_lifetime() {
        let count = Type::Primitive(PrimitiveType::Usize);
        let parameters = [Type::str_ref(), count, LentText::written(1)];
        assert_eq!(
            LifetimeTies::lent_positions(&parameters, &Type::str_ref()),
            [0, 2]
        );
    }

    #[test]
    fn a_written_result_is_lent_only_from_the_parameters_that_name_its_lifetime() {
        let parameters = [LentText::written(1), LentText::written(2), Type::str_ref()];
        assert_eq!(
            LifetimeTies::lent_positions(&parameters, &LentText::written(2)),
            [1]
        );
    }

    #[test]
    fn a_result_that_borrows_nothing_is_lent_from_no_parameter() {
        assert!(LifetimeTies::lent_positions(&[Type::str_ref()], &Type::bool()).is_empty());
    }

    #[test]
    fn an_elided_result_names_its_lender_only_beside_one_lifetime() {
        let text = Type::str_ref();
        let of_texts = |parameters: &[Type]| LifetimeTies::name_each_lender(parameters, &text);
        assert!(of_texts(std::slice::from_ref(&text)));
        assert!(!of_texts(&[text.clone(), text.clone()]));
        assert!(!of_texts(&[Type::shared(text.clone())]));
        assert!(LifetimeTies::name_each_lender(
            &[LentText::written(1), LentText::written(2)],
            &LentText::written(2)
        ));
    }

    #[test]
    fn a_signature_that_is_no_function_leaves_no_lender_unnamed() {
        assert!(LifetimeTies::signature_names_each_lender(&Type::str_ref()));
    }

    #[test]
    fn a_signature_with_two_texts_that_may_lend_its_result_leaves_them_unnamed() {
        let parameters = vec![Type::str_ref(), Type::str_ref()];
        let signature = Type::Function(ClosureKind::Fn, parameters, Box::new(Type::str_ref()));
        assert!(!LifetimeTies::signature_names_each_lender(&signature));
    }
}
