use crate::core::{BindingArena, BindingId, ModulePath, ModulePaths};
use crate::types::projection::ProjectionTable;
use crate::types::ty::Type;

#[derive(Clone, Copy)]
pub(super) struct Namesakes<'a> {
    bindings: &'a BindingArena,
    projections: Option<&'a ProjectionTable>,
}

impl<'a> Namesakes<'a> {
    pub(super) fn new(
        bindings: &'a BindingArena,
        projections: Option<&'a ProjectionTable>,
    ) -> Self {
        Self {
            bindings,
            projections,
        }
    }

    pub(super) fn any_in(&self, compared: &[&Type], binding: BindingId) -> bool {
        (compared.iter()).any(|shown| self.is_in(shown, binding))
    }

    fn is_in(&self, shown: &Type, binding: BindingId) -> bool {
        let normalized = self.projections.and_then(|table| table.normalize(shown));
        if let Some(normalized) = normalized {
            return self.is_in(&normalized, binding);
        }
        self.heads(shown, binding) || shown.parts().iter().any(|part| self.is_in(part, binding))
    }

    fn heads(&self, shown: &Type, binding: BindingId) -> bool {
        match shown {
            Type::Named(head, _) | Type::TraitObject(head) => self.are_namesakes(*head, binding),
            _ => false,
        }
    }

    fn are_namesakes(&self, head: BindingId, binding: BindingId) -> bool {
        let name_of = |named| self.bindings.get(named).name();
        name_of(head) == name_of(binding) && self.module_of(head) != self.module_of(binding)
    }

    pub(super) fn module_of(&self, binding: BindingId) -> Option<&'a ModulePath> {
        let paths: &ModulePaths = self.bindings.as_ref();
        paths.path_of(self.bindings.get(binding).kind().defining_module()?)
    }
}

#[cfg(test)]
mod tests {
    use super::Namesakes;
    use crate::core::{
        BindingArena, BindingId, BindingInfo, BindingKind, ModuleId, ModulePath, ModulePaths,
    };
    use crate::types::obligations::Implementor;
    use crate::types::projection::ProjectionTable;
    use crate::types::ty::{Scheme, Type};

    struct NamesakesFixture {
        bindings: BindingArena,
        projections: ProjectionTable,
        screen_point: BindingId,
        map_point: BindingId,
    }

    impl NamesakesFixture {
        fn new() -> Self {
            let (screen, map) = (ModuleId::new(0), ModuleId::new(1));
            let mut bindings = BindingArena::default();
            let paths = [ModulePath::new("screen"), ModulePath::new("map")];
            *bindings.as_mut() = ModulePaths::new([screen, map].into_iter().zip(&paths));
            let mut define =
                |name: &str, kind| bindings.add(BindingInfo::new(name.into(), kind, None));
            Self {
                screen_point: define("point", BindingKind::Struct(screen)),
                map_point: define("point", BindingKind::Struct(map)),
                bindings,
                projections: ProjectionTable::default(),
            }
        }

        fn define(&mut self, name: &str, kind: BindingKind) -> BindingId {
            self.bindings.add(BindingInfo::new(name.into(), kind, None))
        }

        fn is_beside_a_namesake(&self, compared: &Type) -> bool {
            Namesakes::new(&self.bindings, Some(&self.projections))
                .any_in(&[compared], self.screen_point)
        }

        fn named(binding: BindingId) -> Type {
            Type::Named(binding, Vec::new())
        }
    }

    #[test]
    fn a_type_of_another_module_with_the_same_name_is_a_namesake() {
        let fixture = NamesakesFixture::new();
        let nested = Type::shared(NamesakesFixture::named(fixture.map_point));
        assert!(fixture.is_beside_a_namesake(&nested));
    }

    #[test]
    fn a_type_is_no_namesake_of_itself() {
        let fixture = NamesakesFixture::new();
        assert!(!fixture.is_beside_a_namesake(&NamesakesFixture::named(fixture.screen_point)));
    }

    #[test]
    fn a_type_of_the_same_module_is_no_namesake() {
        let mut fixture = NamesakesFixture::new();
        let introduced = fixture.define("point", BindingKind::Struct(ModuleId::new(0)));
        assert!(!fixture.is_beside_a_namesake(&NamesakesFixture::named(introduced)));
    }

    #[test]
    fn a_type_with_another_name_is_no_namesake() {
        let mut fixture = NamesakesFixture::new();
        let marker = fixture.define("marker", BindingKind::Struct(ModuleId::new(1)));
        assert!(!fixture.is_beside_a_namesake(&NamesakesFixture::named(marker)));
    }

    #[test]
    fn a_trait_object_of_another_module_with_the_same_name_is_a_namesake() {
        let mut fixture = NamesakesFixture::new();
        let object = fixture.define("point", BindingKind::Trait(ModuleId::new(1)));
        assert!(fixture.is_beside_a_namesake(&Type::TraitObject(object)));
    }

    #[test]
    fn a_projection_is_searched_as_the_type_it_stands_for() {
        let mut fixture = NamesakesFixture::new();
        let owner =
            NamesakesFixture::named(fixture.define("town", BindingKind::Struct(ModuleId::new(1))));
        let projection = fixture.define("place", BindingKind::AssociatedType);
        let implementor = Implementor {
            scheme: Scheme::monomorphic(owner.clone()),
            argument: None,
        };
        let value = NamesakesFixture::named(fixture.map_point);
        fixture
            .projections
            .add_rule(projection, &implementor, value);
        assert!(fixture.is_beside_a_namesake(&Type::Named(projection, vec![owner])));
    }
}
