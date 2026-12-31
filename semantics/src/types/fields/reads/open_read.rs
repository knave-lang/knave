use super::field_read::FieldRead;
use super::read_kind::ReadKind;
use crate::types::declarations::StructDefinition;
use crate::types::traits::CopyRules;
use crate::types::ty::Type;

pub(in crate::types) struct OpenRead<'a> {
    copy: CopyRules<'a>,
}

impl<'a> OpenRead<'a> {
    pub(in crate::types) fn new(copy: CopyRules<'a>) -> Self {
        Self { copy }
    }

    pub(in crate::types) fn of(
        &self,
        definition: &StructDefinition,
        field: &str,
    ) -> Option<FieldRead> {
        let declared = definition.field(field)?;
        Some(self.classified(declared, declared.without_written_lifetimes()))
    }

    pub(in crate::types) fn instantiated(
        &self,
        definition: &StructDefinition,
        field: &str,
        arguments: &[Type],
    ) -> Option<FieldRead> {
        let declared = definition.field(field)?;
        let field_type = definition.instantiated_field(field, arguments)?;
        Some(self.classified(declared, field_type))
    }

    pub(in crate::types) fn through_bound(
        &self,
        definition: &StructDefinition,
        field: &str,
        arguments: &[Type],
    ) -> Option<FieldRead> {
        let declared = self.of(definition, field)?;
        Some(FieldRead {
            read: definition.instantiated(&declared.read, arguments),
            kind: declared.kind,
        })
    }

    pub(in crate::types) fn of_written(&self, written: &Type) -> Type {
        if !written.is_concrete() {
            return written.clone();
        }
        self.classified(written, written.clone()).read
    }

    fn classified(&self, declared: &Type, field_type: Type) -> FieldRead {
        let kind = match declared {
            Type::Ref(..) => ReadKind::StoredBorrow,
            Type::Function(..) => ReadKind::Value,
            _ if self.copy.is_small_copy(&field_type) => ReadKind::Value,
            _ => ReadKind::BorrowOfStruct,
        };
        let read = match kind {
            ReadKind::BorrowOfStruct => Type::shared(field_type),
            ReadKind::Value | ReadKind::StoredBorrow => field_type,
        };
        FieldRead { read, kind }
    }
}

#[cfg(test)]
mod tests {
    use super::OpenRead;
    use crate::types::declarations::DeclarationsFixture;
    use crate::types::fields::reads::ReadKind;
    use crate::types::traits::CopyRules;
    use crate::types::ty::Type;

    #[test]
    fn a_field_declared_as_a_reference_reads_its_stored_borrow() {
        let declared = DeclarationsFixture::new("(defn main () (do))");
        let copy = CopyRules::new(declared.declarations(), declared.generics());
        let read = OpenRead::new(copy).classified(&Type::str_ref(), Type::str_ref());
        assert!(read.kind == ReadKind::StoredBorrow);
        assert_eq!(read.read, Type::str_ref());
    }
}
