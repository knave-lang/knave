use super::closure_shape::ClosureShape;
use super::shape_pair::ShapePair;
use crate::types::Type;

pub struct TemplateCall<'c, 'p> {
    template: &'c Type,
    passed: &'c [ClosureShape<'p>],
}

impl<'c, 'p> TemplateCall<'c, 'p> {
    pub fn new(template: &'c Type, passed: &'c [ClosureShape<'p>]) -> Self {
        Self { template, passed }
    }

    pub fn result(&self) -> ClosureShape<'p> {
        match self.template {
            Type::Function(_, _, result) => self.built(result),
            _ => ClosureShape::Unknown,
        }
    }

    fn built(&self, part: &Type) -> ClosureShape<'p> {
        if let Some(agreed) = self.agreed_by_parameters(part) {
            return agreed;
        }
        match part {
            Type::Named(owner, arguments) => {
                let parts = arguments.iter().map(|argument| self.built(argument));
                ClosureShape::holder(*owner, parts.collect())
            }
            _ => ClosureShape::Unknown,
        }
    }

    fn agreed_by_parameters(&self, part: &Type) -> Option<ClosureShape<'p>> {
        let parameters = self.template.parameters().unwrap_or_default();
        Self::agreed(part, parameters, self.passed)
    }

    fn agreed(
        part: &Type,
        types: &[Type],
        shapes: &[ClosureShape<'p>],
    ) -> Option<ClosureShape<'p>> {
        (types.iter().enumerate())
            .filter(|(_, ty)| ty.contains(part))
            .map(|(position, ty)| {
                let shape = shapes.get(position).unwrap_or(&ClosureShape::Unknown);
                Self::taken_out(part, ty, shape)
            })
            .reduce(|agreed, shape| ShapePair::new(&agreed, &shape).agreed())
    }

    fn taken_out(part: &Type, holder: &Type, shape: &ClosureShape<'p>) -> ClosureShape<'p> {
        match holder.referent() {
            held if held == part => shape.clone(),
            Type::Named(owner, arguments) => Self::agreed(part, arguments, shape.parts_of(*owner))
                .unwrap_or(ClosureShape::Unknown),
            _ => ClosureShape::Unknown,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::TemplateCall;
    use crate::core::BindingId;
    use crate::ownership::arm_closures::closure_identity::ClosureIdentity;
    use crate::ownership::arm_closures::closure_shape::ClosureShape;
    use crate::types::{ClosureKind, GenericId, Type};

    struct SameTypeTwice;

    impl SameTypeTwice {
        fn holds_a_known_function(passed: [ClosureShape<'static>; 2]) -> bool {
            let generic = Type::Generic(GenericId::new(0));
            let parameters = vec![generic.clone(), generic.clone()];
            let template = Type::Function(ClosureKind::Fn, parameters, Box::new(generic));
            TemplateCall::new(&template, &passed).result().is_known()
        }

        fn function(index: u32) -> ClosureShape<'static> {
            ClosureShape::Function(ClosureIdentity::Parameter(BindingId::from_index(index)))
        }
    }

    #[test]
    fn a_result_holds_the_function_that_each_argument_of_its_type_holds() {
        let [first, same] = [1, 1].map(SameTypeTwice::function);
        assert!(SameTypeTwice::holds_a_known_function([first, same]));
    }

    #[test]
    fn a_result_holds_no_function_that_only_one_argument_of_its_type_holds() {
        let [first, other] = [1, 2].map(SameTypeTwice::function);
        assert!(!SameTypeTwice::holds_a_known_function([
            first.clone(),
            other
        ]));
        assert!(!SameTypeTwice::holds_a_known_function([
            first,
            ClosureShape::Unknown
        ]));
    }
}
