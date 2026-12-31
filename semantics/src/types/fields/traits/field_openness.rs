use crate::core::{FieldLabel, ModuleId};

pub(in crate::types::fields) enum FieldOpenness {
    EveryModule,
    Module(ModuleId),
    NoModule,
}

impl FieldOpenness {
    pub(in crate::types::fields) fn of(mut private_to: impl Iterator<Item = ModuleId>) -> Self {
        let Some(first) = private_to.next() else {
            return Self::EveryModule;
        };
        if private_to.all(|module| module == first) {
            Self::Module(first)
        } else {
            Self::NoModule
        }
    }

    pub(in crate::types::fields) fn includes(&self, label: &FieldLabel) -> bool {
        match self {
            Self::EveryModule => true,
            Self::Module(module) => label.written_in.id() == Some(*module),
            Self::NoModule => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::FieldOpenness;
    use crate::core::{FieldLabel, FieldSpelling, ModuleId, WritingModule};
    use crate::source::{SourceId, Span};

    struct OpennessFixture;

    impl OpennessFixture {
        fn readers(private_to: &[usize]) -> Vec<Option<usize>> {
            let modules = private_to.iter().map(|index| ModuleId::new(*index));
            let openness = FieldOpenness::of(modules);
            ([None, Some(0), Some(1)].into_iter())
                .filter(|writer| openness.includes(&Self::label(*writer)))
                .collect()
        }

        fn label(writer: Option<usize>) -> FieldLabel {
            FieldLabel {
                name: "x".into(),
                span: Span::new(SourceId::new(0), 0..1),
                spelling: FieldSpelling::Keyword,
                written_in: WritingModule::from(writer.map(ModuleId::new)),
            }
        }
    }

    #[test]
    fn a_field_of_exported_structs_is_open_to_every_module() {
        assert_eq!(OpennessFixture::readers(&[]), [None, Some(0), Some(1)]);
    }

    #[test]
    fn a_field_private_to_one_module_is_open_to_that_module() {
        assert_eq!(OpennessFixture::readers(&[1, 1]), [Some(1)]);
    }

    #[test]
    fn a_field_private_to_two_modules_is_open_to_no_module() {
        assert_eq!(OpennessFixture::readers(&[0, 1]), []);
    }
}
