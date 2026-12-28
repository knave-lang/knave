use rustc_hash::FxHashMap;

use crate::core::BindingId;

mod written_extent;
mod written_parts;
pub(super) use written_extent::WrittenExtent;
pub(super) use written_parts::WrittenParts;

#[derive(Default)]
pub(super) struct WrittenParameters {
    written: FxHashMap<BindingId, Vec<Option<WrittenExtent>>>,
    values: FxHashMap<BindingId, Vec<WrittenExtent>>,
}

impl WrittenParameters {
    pub(super) fn record(&mut self, binding: BindingId, written: Vec<Option<WrittenExtent>>) {
        self.written.insert(binding, written);
    }

    pub(super) fn record_value(&mut self, binding: BindingId, written: Vec<WrittenExtent>) {
        self.values.insert(binding, written);
    }

    pub(super) fn written_at(&self, callee: BindingId, position: usize) -> bool {
        self.written
            .get(&callee)
            .and_then(|written| written.get(position))
            .is_none_or(Option::is_some)
    }

    pub(super) fn extent_at(&self, callee: BindingId, position: usize) -> WrittenExtent {
        if let Some(written) = self.written.get(&callee) {
            let written = written.get(position).copied().flatten();
            return written.unwrap_or(WrittenExtent::Nowhere);
        }
        self.values
            .get(&callee)
            .map_or(WrittenExtent::Whole, |written| {
                (written.get(position).copied()).unwrap_or(WrittenExtent::Nowhere)
            })
    }

    pub(super) fn written_parameter_count(&self, callee: BindingId) -> usize {
        self.written.get(&callee).map_or(0, Vec::len)
    }
}

#[cfg(test)]
mod tests {
    use super::WrittenParameters;
    use crate::core::BindingId;
    use crate::types::written_parameters::WrittenExtent;

    struct WrittenFixture;

    impl WrittenFixture {
        const PICK: BindingId = BindingId::from_index(0);
        const SUM: BindingId = BindingId::from_index(1);
        const VALUE: BindingId = BindingId::from_index(2);
        const WRITTEN: usize = 0;
        const UNWRITTEN: usize = 1;

        fn parameters() -> WrittenParameters {
            let mut parameters = WrittenParameters::default();
            parameters.record(Self::PICK, vec![Some(WrittenExtent::Whole), None]);
            parameters.record_value(Self::VALUE, vec![WrittenExtent::Whole]);
            parameters
        }
    }

    #[test]
    fn a_parameter_with_a_written_type_is_written() {
        let parameters = WrittenFixture::parameters();
        assert!(parameters.written_at(WrittenFixture::PICK, WrittenFixture::WRITTEN));
    }

    #[test]
    fn a_parameter_without_a_written_type_is_not_written() {
        let parameters = WrittenFixture::parameters();
        assert!(!parameters.written_at(WrittenFixture::PICK, WrittenFixture::UNWRITTEN));
    }

    #[test]
    fn a_function_with_no_recorded_parameters_counts_them_as_written() {
        let parameters = WrittenFixture::parameters();
        assert!(parameters.written_at(WrittenFixture::SUM, WrittenFixture::WRITTEN));
    }

    #[test]
    fn the_written_parameters_are_counted() {
        let parameters = WrittenFixture::parameters();
        assert_eq!(parameters.written_parameter_count(WrittenFixture::PICK), 2);
    }

    #[test]
    fn a_function_with_no_recorded_parameters_counts_none() {
        let parameters = WrittenFixture::parameters();
        assert_eq!(parameters.written_parameter_count(WrittenFixture::SUM), 0);
    }

    #[test]
    fn an_unwritten_parameter_has_no_written_extent() {
        let extent =
            WrittenFixture::parameters().extent_at(WrittenFixture::PICK, WrittenFixture::UNWRITTEN);
        assert_eq!(extent, WrittenExtent::Nowhere);
    }

    #[test]
    fn a_value_with_a_signature_has_the_extent_of_its_parameter() {
        let extent =
            WrittenFixture::parameters().extent_at(WrittenFixture::VALUE, WrittenFixture::WRITTEN);
        assert_eq!(extent, WrittenExtent::Whole);
    }

    #[test]
    fn a_value_writes_no_parameter_past_its_signature() {
        let extent = WrittenFixture::parameters()
            .extent_at(WrittenFixture::VALUE, WrittenFixture::UNWRITTEN);
        assert_eq!(extent, WrittenExtent::Nowhere);
    }

    #[test]
    fn a_function_with_no_recorded_type_writes_its_parameters() {
        let extent =
            WrittenFixture::parameters().extent_at(WrittenFixture::SUM, WrittenFixture::WRITTEN);
        assert_eq!(extent, WrittenExtent::Whole);
    }
}
