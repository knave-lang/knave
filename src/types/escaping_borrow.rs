use rustc_hash::FxHashMap;

use super::fields::{FieldReader, FieldTraitPlan};
use super::read_kind::ReadKind;
use super::ty::{GenericId, Type};
use super::typed::TypedProgram;
use super::unborrowed::Unborrowed;

pub(super) struct EscapingBorrow<'p> {
    program: &'p TypedProgram,
}

impl<'p> EscapingBorrow<'p> {
    pub(super) fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub(super) fn escapes(&self, reader: &FieldReader, plan: &FieldTraitPlan) -> bool {
        plan.kind != ReadKind::BorrowOfStruct && self.escapes_copied_owner(reader, plan)
    }

    pub(super) fn escapes_copied_owner(&self, reader: &FieldReader, plan: &FieldTraitPlan) -> bool {
        if !self.holds_borrow(&plan.read) {
            return false;
        }
        let settled: FxHashMap<GenericId, Type> = match reader.read {
            Type::Generic(open) => std::iter::once((open, plan.read.clone())).collect(),
            _ => FxHashMap::default(),
        };
        let exits = self.exits(reader).into_iter();
        exits
            .map(|exit| exit.substitute(&settled))
            .any(|exit| self.holds_borrow(&exit))
    }

    fn exits(&self, reader: &FieldReader) -> Vec<Type> {
        let definitions = (self.program.modules.iter()).flat_map(|module| &module.definitions);
        let mut readers = definitions.filter(|definition| definition.binding == reader.binding);
        match readers.next().map(|definition| &definition.scheme.body) {
            Some(Type::Function(_, parameters, result)) => {
                let holders = parameters
                    .iter()
                    .map(|parameter| Unborrowed::of(parameter).clone());
                holders
                    .chain(std::iter::once(result.as_ref().clone()))
                    .collect()
            }
            _ => Vec::new(),
        }
    }

    fn holds_borrow(&self, read: &Type) -> bool {
        match read {
            Type::Ref(..) | Type::Mut(..) | Type::Function(..) => true,
            Type::Named(binding, arguments) => {
                self.program.has_lifetime_parameter(*binding)
                    || arguments.iter().any(|argument| self.holds_borrow(argument))
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::EscapingBorrow;
    use crate::core::BindingId;
    use crate::types::fields::{FieldReader, FieldTraitPlan};
    use crate::types::inferred_at::InferredAt;
    use crate::types::read_kind::ReadKind;
    use crate::types::ty::Type;
    use crate::types::typed_program_fixture::TypedProgramFixture;

    struct EscapeFixture {
        typed: TypedProgramFixture,
    }

    impl EscapeFixture {
        const SOURCE: &str = "(defn passed-on (value) value) (defn main ())";
        const FIELD_TRAIT: BindingId = BindingId::from_index(0);

        fn new() -> Self {
            Self {
                typed: TypedProgramFixture::new(Self::SOURCE),
            }
        }

        fn escapes(&self, read: Type) -> bool {
            let plan = FieldTraitPlan {
                read,
                kind: ReadKind::StoredBorrow,
                implementors: Vec::new(),
                changes: Default::default(),
            };
            EscapingBorrow::new(self.typed.program()).escapes(&self.reader(), &plan)
        }

        fn reader(&self) -> FieldReader {
            let definition = self.typed.definition("passed-on");
            let returned = definition.scheme.params[0].id;
            FieldReader {
                binding: definition.binding,
                owner: returned,
                read: Type::Generic(returned),
                field: "text".into(),
                trait_binding: Self::FIELD_TRAIT,
                inferred_at: InferredAt::default(),
            }
        }

        fn option_of(&self, value: Type) -> Type {
            let rust_types = self.typed.program().declarations.types().rust_types();
            let option = rust_types
                .option_binding()
                .expect("the prelude declares `option`");
            Type::Named(option, vec![value])
        }
    }

    #[test]
    fn a_stored_borrow_that_the_reader_returns_escapes() {
        assert!(EscapeFixture::new().escapes(Type::str_ref()));
    }

    #[test]
    fn a_borrow_inside_a_returned_option_escapes() {
        let fixture = EscapeFixture::new();
        assert!(fixture.escapes(fixture.option_of(Type::str_ref())));
    }
}
