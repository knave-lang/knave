use super::Instance;
use crate::source::Span;

pub(super) struct InstantiationStep {
    pub(super) instance: Instance,
    pub(super) site: Span,
    pub(super) caller: Option<usize>,
}

pub(super) struct InstantiationPath<'s> {
    steps: Vec<&'s InstantiationStep>,
}

impl<'s> InstantiationPath<'s> {
    const RUST_RECURSION_LIMIT: usize = 128;
    const TYPE_SIZE_LIMIT: usize = 65_536;

    pub(super) fn to(last: usize, all: &'s [InstantiationStep]) -> Self {
        let callers = std::iter::successors(Some(&all[last]), |step| Some(&all[step.caller?]));
        let mut steps: Vec<&InstantiationStep> = callers.collect();
        steps.reverse();
        Self { steps }
    }

    pub(super) fn steps(&self) -> &[&'s InstantiationStep] {
        &self.steps
    }

    pub(super) fn reaches_a_limit(&self) -> bool {
        let Some((last, earlier)) = self.steps.split_last() else {
            return false;
        };
        let definition = last.instance.definition();
        let since_a_definition_without_parameters = earlier
            .iter()
            .rev()
            .take_while(|step| !step.instance.arguments().is_empty());
        let around = since_a_definition_without_parameters
            .filter(|step| step.instance.definition() == definition);
        let depth = around.count();
        depth > Self::RUST_RECURSION_LIMIT
            || (depth > 0 && last.instance.size() > Self::TYPE_SIZE_LIMIT)
    }
}

#[cfg(test)]
mod tests {
    use super::{InstantiationPath, InstantiationStep};
    use crate::core::{BindingId, ClosureKind};
    use crate::source::{SourceId, Span};
    use crate::types::endless_instantiation::Instance;
    use crate::types::ty::Type;

    struct LargeStepFixture;

    impl LargeStepFixture {
        fn called_by(caller: Option<usize>) -> InstantiationStep {
            InstantiationStep {
                instance: Instance::of_method(BindingId::from_index(0), &[Self::large_type()]),
                site: Span::new(SourceId::new(0), 0..0),
                caller,
            }
        }

        fn without_parameters_called_by(caller: usize) -> InstantiationStep {
            InstantiationStep {
                instance: Instance::of_method(BindingId::from_index(1), &[]),
                ..Self::called_by(Some(caller))
            }
        }

        fn large_type() -> Type {
            let parameters = vec![Type::unit(); InstantiationPath::TYPE_SIZE_LIMIT];
            Type::Function(ClosureKind::Fn, parameters, Box::new(Type::unit()))
        }
    }

    #[test]
    fn a_large_type_is_endless_only_inside_its_own_definition() {
        let steps = [None, Some(0)].map(LargeStepFixture::called_by);
        assert!(!InstantiationPath::to(0, &steps).reaches_a_limit());
        assert!(InstantiationPath::to(1, &steps).reaches_a_limit());
    }

    #[test]
    fn a_definition_without_parameters_ends_the_nesting() {
        let steps = [
            LargeStepFixture::called_by(None),
            LargeStepFixture::without_parameters_called_by(0),
            LargeStepFixture::called_by(Some(1)),
        ];
        assert!(!InstantiationPath::to(2, &steps).reaches_a_limit());
    }
}
