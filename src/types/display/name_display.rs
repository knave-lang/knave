use crate::core::{BindingArena, BindingId, BindingKind, ModulePath, QualifiedName};
use crate::diagnostic::PlacedName;

#[derive(Clone, Copy)]
pub struct NameDisplay<'a> {
    bindings: &'a BindingArena,
    spelling: NameSpelling,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum NameSpelling {
    Placed,
    Bare,
}

impl<'a> NameDisplay<'a> {
    pub fn new(bindings: &'a BindingArena) -> Self {
        Self {
            bindings,
            spelling: NameSpelling::Placed,
        }
    }

    pub fn outside_messages(self) -> Self {
        Self {
            spelling: NameSpelling::Bare,
            ..self
        }
    }

    pub fn show(&self, binding: BindingId) -> String {
        match self.bindings.get(binding).kind() {
            BindingKind::Variant(_, info) => self.case(info.owner, binding),
            _ => self.declared(binding),
        }
    }

    fn case(&self, owner: BindingId, case: BindingId) -> String {
        let written = self.bindings.get(case).name();
        let case_name = QualifiedName::new(written).last_segment();
        ModulePath::joined(&[&self.declared(owner), case_name.unwrap_or(written)])
    }

    fn declared(&self, binding: BindingId) -> String {
        let name = self.bindings.get(binding).name();
        match (self.spelling, self.module_of(binding)) {
            (NameSpelling::Placed, Some(module)) => PlacedName::new(module, name).to_string(),
            _ => name.to_string(),
        }
    }

    fn module_of(&self, binding: BindingId) -> Option<&'a ModulePath> {
        let module = self.bindings.get(binding).kind().defining_module()?;
        self.bindings.origins().module_path(module)
    }
}

#[cfg(test)]
mod tests {
    use super::NameDisplay;
    use crate::core::{
        BindingArena, BindingId, BindingInfo, BindingKind, ModuleId, ModulePath, ModulePaths,
        VariantInfo,
    };
    use crate::diagnostic::PlacedName;

    struct NameFixture {
        bindings: BindingArena,
        shape: BindingId,
        circle: BindingId,
    }

    impl NameFixture {
        fn module() -> ModuleId {
            ModuleId::new(0)
        }

        fn new() -> Self {
            let mut bindings = BindingArena::default();
            let module_paths = [(Self::module(), &Self::module_path())];
            bindings
                .origins_mut()
                .set_module_paths(ModulePaths::new(module_paths.into_iter()));
            let shape = Self::added(&mut bindings, "shape", BindingKind::Enum(Self::module()));
            let info = VariantInfo {
                owner: shape,
                index: 0,
                arity: 1,
            };
            let kind = BindingKind::Variant(Self::module(), info);
            let circle = Self::added(&mut bindings, "shape/circle", kind);
            Self {
                bindings,
                shape,
                circle,
            }
        }

        fn module_path() -> ModulePath {
            ModulePath::new("map")
        }

        fn added(bindings: &mut BindingArena, name: &str, kind: BindingKind) -> BindingId {
            bindings.add(BindingInfo::new(name.into(), kind, None))
        }

        fn names(&self) -> NameDisplay<'_> {
            NameDisplay::new(&self.bindings)
        }
    }

    #[test]
    fn a_declared_type_shows_its_name_with_its_module() {
        let fixture = NameFixture::new();
        let placed = PlacedName::new(&NameFixture::module_path(), "shape").to_string();
        assert_eq!(fixture.names().show(fixture.shape), placed);
    }

    #[test]
    fn a_case_places_the_name_of_its_enum_alone() {
        let fixture = NameFixture::new();
        let shape = fixture.names().show(fixture.shape);
        assert_eq!(
            fixture.names().show(fixture.circle),
            format!("{shape}/circle")
        );
    }

    #[test]
    fn a_name_outside_messages_holds_no_module() {
        let fixture = NameFixture::new();
        let names = fixture.names().outside_messages();
        assert_eq!(names.show(fixture.circle), "shape/circle");
    }
}
