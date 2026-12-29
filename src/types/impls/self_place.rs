use crate::core::{BindingId, TypeExpr, TypeExprKind};
use crate::types::projection::ProjectionTable;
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

struct SelfSearch<'s> {
    self_variable: BindingId,
    projections: &'s ProjectionTable,
}

impl SelfPlace {
    pub(in crate::types) fn of(
        signature: &TypeExpr,
        self_variable: BindingId,
        projections: &ProjectionTable,
    ) -> Option<Self> {
        let search = SelfSearch {
            self_variable,
            projections,
        };
        let mut steps = search.steps_from_self(signature)?;
        steps.reverse();
        Some(Self { steps })
    }

    pub(in crate::types) fn implementor<'t>(&self, called: &'t Type) -> Option<&'t Type> {
        self.steps
            .iter()
            .try_fold(called, |held, step| step.reached_in(held))
    }
}

impl SelfSearch<'_> {
    fn steps_from_self(&self, written: &TypeExpr) -> Option<Vec<Step>> {
        match written.kind() {
            TypeExprKind::Named(binding, _) if *binding == self.self_variable => Some(Vec::new()),
            TypeExprKind::Named(binding, _) if self.projections.is_projection(*binding) => None,
            TypeExprKind::Reference(_, _, referent) => self.steps_through(Step::Referent, referent),
            _ => self.steps_from_part(written),
        }
    }

    fn steps_from_part(&self, written: &TypeExpr) -> Option<Vec<Step>> {
        let mut parts = written.parts().into_iter().enumerate();
        parts.find_map(|(position, part)| self.steps_through(Step::Part(position), part))
    }

    fn steps_through(&self, step: Step, part: &TypeExpr) -> Option<Vec<Step>> {
        let mut steps = self.steps_from_self(part)?;
        steps.push(step);
        Some(steps)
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
    use crate::types::projection::{AssociatedType, ProjectionTable};
    use crate::types::written_type_fixture::WrittenTypeFixture as Fixture;
    use crate::types::{ClosureKind, Type};

    struct PlaceFixture {
        self_variable: BindingId,
        list: BindingId,
        item: BindingId,
        projections: ProjectionTable,
    }

    impl PlaceFixture {
        fn new() -> Self {
            let mut fixture = Fixture::new();
            let item = fixture.type_variable("item");
            let associated = AssociatedType {
                trait_binding: fixture.named_trait("holder"),
                parameter: "target".into(),
                rust_name: "Item".into(),
            };
            let mut projections = ProjectionTable::default();
            projections.declare(item, associated);
            Self {
                self_variable: fixture.type_variable("self"),
                list: fixture.type_variable("list"),
                item,
                projections,
            }
        }

        fn written_self(&self) -> TypeExpr {
            Fixture::named(self.self_variable, Vec::new())
        }

        fn item_of_self(&self) -> TypeExpr {
            Fixture::named(self.item, vec![self.written_self()])
        }

        fn place(&self, signature: &TypeExpr) -> Option<SelfPlace> {
            SelfPlace::of(signature, self.self_variable, &self.projections)
        }

        fn implementor(&self, signature: &TypeExpr, called: Type) -> Option<Type> {
            self.place(signature)?.implementor(&called).cloned()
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
        assert_eq!(fixture.place(&signature), None);
    }

    #[test]
    fn an_associated_type_before_self_is_passed_over() {
        let fixture = PlaceFixture::new();
        let parameters = vec![fixture.item_of_self(), fixture.written_self()];
        let signature = Fixture::function(parameters, Fixture::integer());
        let item = Type::Named(fixture.list, vec![Type::unit()]);
        let called = PlaceFixture::function(vec![item, Type::bool()], Type::unit());
        assert_eq!(fixture.implementor(&signature, called), Some(Type::bool()));
    }

    #[test]
    fn an_associated_type_beside_self_in_a_holder_is_passed_over() {
        let fixture = PlaceFixture::new();
        let held = vec![fixture.item_of_self(), fixture.written_self()];
        let signature =
            Fixture::function(vec![Fixture::named(fixture.list, held)], Fixture::integer());
        let list = Type::Named(fixture.list, vec![Type::unit(), Type::bool()]);
        let called = PlaceFixture::function(vec![list], Type::unit());
        assert_eq!(fixture.implementor(&signature, called), Some(Type::bool()));
    }

    #[test]
    fn a_signature_with_self_only_in_an_associated_type_has_no_place() {
        let fixture = PlaceFixture::new();
        let signature = Fixture::function(vec![fixture.item_of_self()], Fixture::integer());
        assert_eq!(fixture.place(&signature), None);
    }

    #[test]
    fn a_call_of_another_shape_gives_no_implementor() {
        let fixture = PlaceFixture::new();
        let signature = Fixture::function(vec![fixture.written_self()], Fixture::integer());
        assert_eq!(fixture.implementor(&signature, Type::bool()), None);
    }
}
