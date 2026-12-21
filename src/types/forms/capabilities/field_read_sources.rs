use crate::types::field_bounds::FieldBounds;
use crate::types::open_field_reads::OpenFieldReads;

pub(in crate::types) trait FieldReadSources {
    fn field_bounds(&self) -> FieldBounds<'_>;
    fn open_field_reads(&mut self) -> OpenFieldReads<'_>;
}
