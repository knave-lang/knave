use super::enclosing_scope::EnclosingScope;
use super::never_result::NeverResult;
use crate::types::component::ComponentTypes;
use crate::types::locals::LocalTypes;
use crate::types::obligations::ObligationScheduler;
use crate::types::ty::{Type, TypeVar};
use crate::types::type_variables::TypeVariables;
use crate::types::unifier::Unifier;

pub(in crate::types) struct ResultSettlement<'s> {
    unifier: &'s mut Unifier,
    component: &'s ComponentTypes,
    locals: &'s LocalTypes,
}

impl<'s> ResultSettlement<'s> {
    pub(in crate::types) fn new(
        unifier: &'s mut Unifier,
        component: &'s ComponentTypes,
        locals: &'s LocalTypes,
    ) -> Self {
        Self {
            unifier,
            component,
            locals,
        }
    }

    pub(in crate::types) fn of_local(self, ty: &Type, enclosing: &EnclosingScope) -> Option<Type> {
        let locals = (enclosing.locals().iter()).map(|local| self.locals.of(*local));
        let mut outer: Vec<Type> = locals.cloned().collect();
        outer.extend(self.component.bodies().cloned());
        self.settled(ty, &outer)
    }

    pub(in crate::types) fn of_definition(self, ty: &Type) -> Option<Type> {
        self.settled(ty, &[])
    }

    fn settled(self, ty: &Type, outer: &[Type]) -> Option<Type> {
        let ty = self.unifier.resolve(ty);
        let var = NeverResult::open_variable(&ty)?;
        let is_shared = self.is_free_in(var, outer.iter().chain(self.component.monomorphic()));
        let is_set_elsewhere = is_shared || ObligationScheduler::new(self.unifier).constrains(var);
        (!is_set_elsewhere).then(|| NeverResult::left_by(&ty, var))
    }

    fn is_free_in<'t>(&self, var: TypeVar, types: impl IntoIterator<Item = &'t Type>) -> bool {
        TypeVariables::new(self.unifier)
            .free_in_order(types)
            .any(|free| free == var)
    }
}

#[cfg(test)]
mod tests {
    use super::ResultSettlement;
    use crate::core::{BindingId, PrimitiveType};
    use crate::types::ClosureKind;
    use crate::types::component::ComponentTypes;
    use crate::types::generalization::EnclosingScope;
    use crate::types::locals::Locals;
    use crate::types::ty::Type;
    use crate::types::unifier::Unifier;
    use crate::types::written_parameters::WrittenExtent;

    #[derive(Default)]
    struct SettlementFixture {
        unifier: Unifier,
        component: ComponentTypes,
        locals: Locals,
    }

    impl SettlementFixture {
        const LOCAL: BindingId = BindingId::from_index(1);
        const NEVER: Type = Type::Primitive(PrimitiveType::Never);

        fn function(parameter: Type, result: Type) -> Type {
            Type::Function(ClosureKind::Fn, vec![parameter], Box::new(result))
        }

        fn bind_local(&mut self, ty: &Type) {
            (self.locals).bind(Self::LOCAL, ty.clone(), WrittenExtent::Nowhere);
        }

        fn settlement(&mut self) -> ResultSettlement<'_> {
            ResultSettlement::new(&mut self.unifier, &self.component, self.locals.types())
        }

        fn of_local(&mut self, ty: &Type) -> Option<Type> {
            let enclosing = EnclosingScope::of(self.locals.types().bound());
            self.settlement().of_local(ty, &enclosing)
        }
    }

    #[test]
    fn a_result_that_nothing_sets_is_never() {
        let mut fixture = SettlementFixture::default();
        let (parameter, result) = (fixture.unifier.fresh(), fixture.unifier.fresh());
        let function = SettlementFixture::function(parameter.clone(), result);
        let settled = SettlementFixture::function(parameter, SettlementFixture::NEVER);
        assert_eq!(fixture.of_local(&function), Some(settled.clone()));
        assert_eq!(fixture.settlement().of_definition(&function), Some(settled));
    }

    #[test]
    fn a_result_that_a_parameter_sets_stays_open() {
        let mut fixture = SettlementFixture::default();
        let passed = fixture.unifier.fresh();
        let function = SettlementFixture::function(passed.clone(), passed);
        assert_eq!(fixture.of_local(&function), None);
    }

    #[test]
    fn a_result_of_an_enclosing_local_stays_open() {
        let mut fixture = SettlementFixture::default();
        let result = fixture.unifier.fresh();
        fixture.bind_local(&SettlementFixture::function(Type::unit(), result.clone()));
        assert_eq!(fixture.of_local(&result), None);
    }

    #[test]
    fn a_result_of_a_local_inside_the_value_is_never() {
        let mut fixture = SettlementFixture::default();
        let outside = EnclosingScope::of(std::iter::empty());
        let result = fixture.unifier.fresh();
        fixture.bind_local(&result);
        let settled = fixture.settlement().of_local(&result, &outside);
        assert_eq!(settled, Some(SettlementFixture::NEVER));
    }

    #[test]
    fn a_result_of_the_open_component_stays_open_in_a_local() {
        let mut fixture = SettlementFixture::default();
        let result = fixture.unifier.fresh();
        (fixture.component).expect(SettlementFixture::LOCAL, result.clone());
        assert_eq!(fixture.of_local(&result), None);
    }

    #[test]
    fn a_result_of_an_earlier_value_stays_open() {
        let mut fixture = SettlementFixture::default();
        let result = fixture.unifier.fresh();
        fixture.component.hold_monomorphic(result.clone());
        assert_eq!(fixture.settlement().of_definition(&result), None);
    }

    #[test]
    fn a_known_type_has_no_result_to_settle() {
        let mut fixture = SettlementFixture::default();
        assert_eq!(fixture.of_local(&Type::unit()), None);
    }
}
