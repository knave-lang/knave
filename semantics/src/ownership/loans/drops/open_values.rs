use crate::core::BindingId;

#[derive(Default)]
pub struct OpenValues {
    values: Vec<BindingId>,
    opened_before_each_loop: Vec<usize>,
}

impl OpenValues {
    pub fn open(&mut self, value: BindingId) {
        self.values.push(value);
    }

    pub fn close(&mut self, value: BindingId) {
        if let Some(position) = self.values.iter().rposition(|open| *open == value) {
            self.values.remove(position);
        }
    }

    pub fn enter_loop(&mut self) {
        self.opened_before_each_loop.push(self.values.len());
    }

    pub fn leave_loop(&mut self) {
        self.opened_before_each_loop.pop();
    }

    pub fn every(&self) -> &[BindingId] {
        &self.values
    }

    pub fn of_the_innermost_loop(&self) -> &[BindingId] {
        let opened_before = self.opened_before_each_loop.last().copied();
        &self.values[opened_before.unwrap_or_default()..]
    }
}

#[cfg(test)]
mod tests {
    use super::OpenValues;
    use crate::core::BindingId;

    #[test]
    fn a_closed_value_leaves_the_values_that_stay_open() {
        let [first, second, third] = [1, 2, 3].map(BindingId::from_index);
        let mut open = OpenValues::default();
        for value in [first, second, third] {
            open.open(value);
        }
        open.close(second);
        assert_eq!(open.every(), [first, third]);
        open.close(second);
        assert_eq!(open.every(), [first, third]);
    }

    #[test]
    fn a_loop_holds_the_values_opened_since_its_entry() {
        let [outside, outer, inner] = [1, 2, 3].map(BindingId::from_index);
        let mut open = OpenValues::default();
        open.open(outside);
        assert_eq!(open.of_the_innermost_loop(), [outside]);
        open.enter_loop();
        open.open(outer);
        open.enter_loop();
        open.open(inner);
        assert_eq!(open.of_the_innermost_loop(), [inner]);
        open.close(inner);
        open.leave_loop();
        assert_eq!(open.of_the_innermost_loop(), [outer]);
        assert_eq!(open.every(), [outside, outer]);
    }
}
