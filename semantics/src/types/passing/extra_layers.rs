use crate::types::ty::Type;
use crate::types::typed::{Borrow, TypedArgument};

pub struct ExtraLayers<'a> {
    borrow: Borrow,
    passed: &'a Type,
    parameter: Option<&'a Type>,
}

impl<'a> ExtraLayers<'a> {
    pub fn of(argument: &'a TypedArgument, parameter: Option<&'a Type>) -> Self {
        Self {
            borrow: argument.borrow,
            passed: &argument.value.ty,
            parameter,
        }
    }

    pub fn passing(self, passed: &'a Type) -> Self {
        Self { passed, ..self }
    }

    pub fn collapse_written(arguments: &mut [TypedArgument], parameters: &[Type]) {
        for (argument, parameter) in arguments.iter_mut().zip(parameters) {
            let layers = ExtraLayers::of(argument, Some(parameter)).count();
            if layers > 0 && argument.borrow == Borrow::None {
                argument.borrow = Borrow::Collapse(layers);
            }
        }
    }

    pub fn count(&self) -> usize {
        match self.borrow {
            Borrow::Deref(layers) | Borrow::Collapse(layers) => layers,
            _ => self.beyond_the_parameter(),
        }
    }

    pub fn count_after_the_pin(&self) -> usize {
        self.count().max(self.beyond_the_parameter())
    }

    fn beyond_the_parameter(&self) -> usize {
        (self.parameter.filter(|parameter| parameter.is_reference()))
            .map_or(0, |parameter| self.beyond(parameter))
    }

    fn beyond(&self, parameter: &Type) -> usize {
        (self.passed.depth_of_references_and_muts())
            .saturating_sub(parameter.depth_of_references_and_muts())
    }
}

#[cfg(test)]
mod tests {
    use super::ExtraLayers;
    use crate::types::Type;
    use crate::types::passing::PassingFixture;
    use crate::types::typed::{Borrow, TypedArgument};

    struct LayersFixture;

    impl LayersFixture {
        fn twice_borrowed(borrow: Borrow) -> TypedArgument {
            let ty = Type::shared(Type::shared(Type::bool()));
            TypedArgument {
                value: PassingFixture::new().local(ty),
                borrow,
            }
        }

        fn count(borrow: Borrow, parameter: Option<&Type>) -> usize {
            ExtraLayers::of(&Self::twice_borrowed(borrow), parameter).count()
        }

        fn collapsed(borrow: Borrow, parameter: Type) -> Borrow {
            let mut arguments = [Self::twice_borrowed(borrow)];
            ExtraLayers::collapse_written(&mut arguments, &[parameter]);
            arguments[0].borrow
        }
    }

    #[test]
    fn a_reference_parameter_takes_off_the_references_that_it_does_not_name() {
        let borrowed = Type::shared(Type::bool());
        let twice = Type::shared(borrowed.clone());
        let value = Type::bool();
        let as_written = |parameter| LayersFixture::count(Borrow::None, parameter);
        assert_eq!(as_written(Some(&borrowed)), 1);
        assert_eq!(as_written(Some(&twice)), 0);
        assert_eq!(as_written(Some(&value)), 0);
        assert_eq!(as_written(None), 0);
    }

    #[test]
    fn a_written_dereference_takes_off_its_own_layers() {
        let borrowed = Type::shared(Type::bool());
        for borrow in [Borrow::Deref(2), Borrow::Collapse(2)] {
            let taken_off = LayersFixture::count(borrow, Some(&borrowed));
            assert_eq!(taken_off, 2, "{borrow:?}");
        }
    }

    #[test]
    fn a_pinned_type_takes_off_the_references_that_the_first_check_left() {
        let borrowed = Type::shared(Type::bool());
        let argument = LayersFixture::twice_borrowed(Borrow::Deref(1));
        let passed = Type::shared(Type::shared(borrowed.clone()));
        let after_the_pin = |parameter| {
            ExtraLayers::of(&argument, Some(parameter))
                .passing(&passed)
                .count_after_the_pin()
        };
        assert_eq!(after_the_pin(&borrowed), 2);
        assert_eq!(after_the_pin(&passed), 1);
    }

    #[test]
    fn only_an_argument_passed_as_written_with_an_extra_layer_collapses() {
        let borrowed = Type::shared(Type::bool());
        let twice = Type::shared(borrowed.clone());
        let collapsed = LayersFixture::collapsed(Borrow::None, borrowed.clone());
        assert_eq!(collapsed, Borrow::Collapse(1));
        assert_eq!(LayersFixture::collapsed(Borrow::None, twice), Borrow::None);
        let dereferenced = LayersFixture::collapsed(Borrow::Deref(1), borrowed);
        assert_eq!(dereferenced, Borrow::Deref(1));
    }
}
