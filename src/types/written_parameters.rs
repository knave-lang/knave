use rustc_hash::FxHashMap;

use crate::core::BindingId;

#[derive(Default)]
pub(super) struct WrittenParameters {
    written: FxHashMap<BindingId, Vec<bool>>,
}

impl WrittenParameters {
    pub(super) fn record(&mut self, binding: BindingId, written: Vec<bool>) {
        self.written.insert(binding, written);
    }

    pub(super) fn written_at(&self, callee: BindingId, position: usize) -> bool {
        (self.written.get(&callee))
            .is_none_or(|written| written.get(position).copied().unwrap_or(false))
    }

    pub(super) fn written_parameter_count(&self, callee: BindingId) -> usize {
        self.written.get(&callee).map_or(0, Vec::len)
    }
}

#[cfg(test)]
mod tests {
    use super::WrittenParameters;
    use crate::core::BindingId;

    struct WrittenFixture;

    impl WrittenFixture {
        const PICK: BindingId = BindingId::from_index(0);
        const SUM: BindingId = BindingId::from_index(1);
        const WRITTEN: usize = 0;
        const UNWRITTEN: usize = 1;

        fn parameters() -> WrittenParameters {
            let mut parameters = WrittenParameters::default();
            parameters.record(Self::PICK, vec![true, false]);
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
    fn a_position_past_the_recorded_parameters_is_not_written() {
        let parameters = WrittenFixture::parameters();
        let past_the_end = parameters.written_parameter_count(WrittenFixture::PICK);
        assert!(!parameters.written_at(WrittenFixture::PICK, past_the_end));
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
}
