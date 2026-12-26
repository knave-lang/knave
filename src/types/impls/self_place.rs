use crate::core::{BindingId, TypeExpr, TypeExprKind};
use crate::types::ty::Type;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelfPlace {
    steps: Vec<Step>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Referent,
    Part(usize),
}

impl SelfPlace {
    pub(in crate::types) fn of(signature: &TypeExpr, self_variable: BindingId) -> Option<Self> {
        let mut steps = Self::steps_from_self(signature, self_variable)?;
        steps.reverse();
        Some(Self { steps })
    }

    fn steps_from_self(written: &TypeExpr, self_variable: BindingId) -> Option<Vec<Step>> {
        if matches!(written.kind(), TypeExprKind::Named(binding, _) if *binding == self_variable) {
            return Some(Vec::new());
        }
        let is_reference = matches!(written.kind(), TypeExprKind::Reference(..));
        let mut parts = written.parts().into_iter().enumerate();
        parts.find_map(|(position, part)| {
            let mut steps = Self::steps_from_self(part, self_variable)?;
            steps.push(if is_reference {
                Step::Referent
            } else {
                Step::Part(position)
            });
            Some(steps)
        })
    }

    pub(in crate::types) fn implementor<'t>(&self, called: &'t Type) -> Option<&'t Type> {
        self.steps
            .iter()
            .try_fold(called, |held, step| step.reached_in(held))
    }
}

impl Step {
    fn reached_in(self, held: &Type) -> Option<&Type> {
        match self {
            Self::Referent => Some(held.referent()),
            Self::Part(position) if held.is_reference() => {
                Self::Part(position).reached_in(held.referent())
            }
            Self::Part(position) => held.parts().into_iter().nth(position),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::SelfPlace;
    use crate::core::{BindingId, ReferenceKind, TypeExpr};
    use crate::types::written_type_fixture::WrittenTypeFixture as Fixture;
    use crate::types::{ClosureKind, Type};

    struct PlaceFixture {
        self_variable: BindingId,
        list: BindingId,
    }

    impl PlaceFixture {
        fn new() -> Self {
            let mut fixture = Fixture::new();
            Self {
                self_variable: fixture.type_variable("self"),
                list: fixture.type_variable("list"),
            }
        }

        fn written_self(&self) -> TypeExpr {
            Fixture::named(self.self_variable, Vec::new())
        }

        fn implementor(&self, signature: &TypeExpr, called: Type) -> Option<Type> {
            let place = SelfPlace::of(signature, self.self_variable)?;
            place.implementor(&called).cloned()
        }

        fn function(parameters: Vec<Type>, result: Type) -> Type {
            Type::Function(ClosureKind::Fn, parameters, Box::new(result))
        }
    }

    #[test]
    fn a_receiver_gives_the_type_behind_the_borrow_that_the_method_writes() {
        let fixture = PlaceFixture::new();
        let receiver = Fixture::reference(ReferenceKind::Shared, fixture.written_self());
        let signature = Fixture::function(vec![receiver], Fixture::integer());
        let borrowed = Type::shared(Type::bool());
        let called = PlaceFixture::function(vec![Type::shared(borrowed.clone())], Type::unit());
        assert_eq!(fixture.implementor(&signature, called), Some(borrowed));
    }

    #[test]
    fn a_receiver_given_without_its_borrow_gives_its_own_type() {
        let fixture = PlaceFixture::new();
        let receiver = Fixture::reference(ReferenceKind::Shared, fixture.written_self());
        let signature = Fixture::function(vec![receiver], Fixture::integer());
        let called = PlaceFixture::function(vec![Type::bool()], Type::unit());
        assert_eq!(fixture.implementor(&signature, called), Some(Type::bool()));
    }

    #[test]
    fn a_result_gives_the_type_that_the_call_expects() {
        let fixture = PlaceFixture::new();
        let signature = Fixture::function(vec![Fixture::integer()], fixture.written_self());
        let called = PlaceFixture::function(vec![Type::unit()], Type::bool());
        assert_eq!(fixture.implementor(&signature, called), Some(Type::bool()));
    }

    #[test]
    fn a_part_of_a_parameter_given_as_a_borrow_gives_its_type() {
        let fixture = PlaceFixture::new();
        let listed = Fixture::named(
            fixture.list,
            vec![Fixture::integer(), fixture.written_self()],
        );
        let signature = Fixture::function(vec![listed], Fixture::integer());
        let held = Type::Named(fixture.list, vec![Type::unit(), Type::bool()]);
        let called = PlaceFixture::function(vec![Type::shared(held)], Type::unit());
        assert_eq!(fixture.implementor(&signature, called), Some(Type::bool()));
    }

    #[test]
    fn a_signature_without_self_has_no_place() {
        let fixture = PlaceFixture::new();
        let signature = Fixture::function(vec![Fixture::integer()], Fixture::integer());
        assert_eq!(SelfPlace::of(&signature, fixture.self_variable), None);
    }

    #[test]
    fn a_call_of_another_shape_gives_no_implementor() {
        let fixture = PlaceFixture::new();
        let signature = Fixture::function(vec![fixture.written_self()], Fixture::integer());
        assert_eq!(fixture.implementor(&signature, Type::bool()), None);
    }
}
