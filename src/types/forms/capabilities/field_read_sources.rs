use crate::types::fields::{FieldBounds, OpenFieldReads};

pub(in crate::types) trait FieldReadSources {
    fn field_bounds(&self) -> FieldBounds<'_>;
    fn open_field_reads(&mut self) -> OpenFieldReads<'_>;
}
