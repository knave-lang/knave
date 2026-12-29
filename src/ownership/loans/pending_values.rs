use super::holdings::Holdings;
use crate::core::BindingId;

#[derive(Default)]
pub struct PendingValues {
    read_from: Vec<BindingId>,
}

impl PendingValues {
    pub fn count(&self) -> usize {
        self.read_from.len()
    }

    pub fn hold(&mut self, held: &Holdings) {
        self.read_from
            .extend(held.known().values().map(|value| value.binding()));
    }

    pub fn release_to(&mut self, count: usize) {
        self.read_from.truncate(count);
    }

    pub fn are_read_from(&self, binding: BindingId) -> bool {
        self.read_from.contains(&binding)
    }
}

#[cfg(test)]
mod tests {
    use super::PendingValues;
    use crate::core::BindingId;
    use crate::ownership::loans::held_value::HeldValue;
    use crate::ownership::loans::holdings::Holdings;

    #[test]
    fn a_value_is_pending_from_its_read_to_its_release() {
        let (outer, inner) = (BindingId::from_index(1), BindingId::from_index(2));
        let mut pending = PendingValues::default();
        pending.hold(&Holdings::from(HeldValue::of(outer)));
        let count = pending.count();
        pending.hold(&Holdings::from(HeldValue::of(inner)));
        assert!(pending.are_read_from(outer) && pending.are_read_from(inner));
        pending.release_to(count);
        assert!(pending.are_read_from(outer) && !pending.are_read_from(inner));
    }
}
