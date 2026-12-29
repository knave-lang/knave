use std::cell::{Cell, OnceCell};

use super::field_implementor::FieldImplementor;
use crate::types::traits::LoweredRows;

pub(in crate::types) struct FieldRows {
    unlowered: Cell<Box<[FieldImplementor]>>,
    lowered: OnceCell<LoweredRows>,
}

impl FieldRows {
    pub(in crate::types) fn new(implementors: Box<[FieldImplementor]>) -> Self {
        Self {
            unlowered: Cell::new(implementors),
            lowered: OnceCell::new(),
        }
    }

    pub(in crate::types) fn lowered(&self) -> &LoweredRows {
        self.lowered.get_or_init(|| self.lower())
    }

    fn lower(&self) -> LoweredRows {
        let implementors = self.unlowered.take().into_iter();
        let rows = implementors.map(FieldImplementor::into_row).collect();
        LoweredRows::new(rows, Vec::new())
    }
}

#[cfg(test)]
mod tests {
    use super::FieldRows;
    use crate::core::BindingId;
    use crate::types::fields::field_implementor::FieldImplementor;
    use crate::types::structs::StructTable;
    use crate::types::ty::Type;
    use crate::types::typed_program_fixture::TypedProgramFixture;

    struct FieldRowsFixture {
        structs: StructTable,
    }

    impl FieldRowsFixture {
        fn new() -> Self {
            let mut typed =
                TypedProgramFixture::new("(defstruct chip :code int) (defn main () (do))");
            let declarations = &typed.program_mut().declarations;
            Self {
                structs: declarations.types().structs().clone(),
            }
        }

        fn chip(&self) -> BindingId {
            (self.structs.iter())
                .find_map(|(binding, chip)| chip.field("code").map(|_| binding))
                .expect("the source declares a chip")
        }

        fn rows(&self) -> FieldRows {
            let chip = self.chip();
            let definition = self.structs.get(chip).expect("the source declares a chip");
            FieldRows::new([FieldImplementor::new(chip, definition, Type::bool())].into())
        }
    }

    #[test]
    fn every_query_finds_the_rows_that_the_first_one_lowered() {
        let fixture = FieldRowsFixture::new();
        let rows = fixture.rows();
        for _ in 0..2 {
            let found: Vec<_> = (rows.lowered().implementors().iter())
                .map(|row| (row.scheme.body.clone(), row.argument.clone()))
                .collect();
            let chip = Type::Named(fixture.chip(), Vec::new());
            assert_eq!(found, [(chip, Some(Type::bool()))]);
        }
    }
}
