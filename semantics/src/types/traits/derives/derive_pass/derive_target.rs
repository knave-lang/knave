use super::definition_kind::DefinitionKind;
use crate::core::{BindingId, CoreModule, ItemKind};

pub(in crate::types) struct DeriveTarget {
    pub(in crate::types) binding: BindingId,
    pub(in crate::types) arity: usize,
    pub(in crate::types) kind: DefinitionKind,
}

impl DeriveTarget {
    pub(in crate::types) fn all(modules: &[CoreModule]) -> Vec<Self> {
        modules
            .iter()
            .flat_map(|module| &module.items)
            .filter_map(|item| match &item.kind {
                ItemKind::Struct(binding, params, _) => {
                    Some(Self::new(*binding, params.len(), DefinitionKind::Struct))
                }
                ItemKind::Enum(binding, params, ..) => {
                    Some(Self::new(*binding, params.len(), DefinitionKind::Enum))
                }
                _ => None,
            })
            .collect()
    }

    fn new(binding: BindingId, arity: usize, kind: DefinitionKind) -> Self {
        Self {
            binding,
            arity,
            kind,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::DeriveTarget;
    use crate::types::declarations::DeclarationsFixture;
    use crate::types::traits::derives::derive_pass::DefinitionKind;

    const SOURCE: &str = "
        (use kernel enum struct)
        (struct (duet a b) (left a) (right b))
        (enum signal on off)
        (defn main () (do))";

    struct TargetFixture {
        declarations: DeclarationsFixture,
    }

    impl TargetFixture {
        fn new() -> Self {
            Self {
                declarations: DeclarationsFixture::new(SOURCE),
            }
        }

        fn target(&self, name: &str) -> DeriveTarget {
            let binding = self.declarations.type_named(name);
            DeriveTarget::all(self.declarations.modules())
                .into_iter()
                .find(|target| target.binding == binding)
                .expect("the type is a derive target")
        }
    }

    #[test]
    fn a_struct_is_a_target_with_its_arity() {
        let duet = TargetFixture::new().target("duet");
        assert_eq!(duet.arity, 2);
        assert!(matches!(duet.kind, DefinitionKind::Struct));
    }

    #[test]
    fn an_enum_is_a_target_of_the_enum_kind() {
        let signal = TargetFixture::new().target("signal");
        assert_eq!(signal.arity, 0);
        assert!(matches!(signal.kind, DefinitionKind::Enum));
    }
}
