use super::held_closures::HeldClosures;

pub(super) struct AssociatedItem {
    held: HeldClosures,
}

impl AssociatedItem {
    pub(super) fn new(held: HeldClosures) -> Self {
        Self { held }
    }

    pub(super) fn join_in(&self, collection: &mut HeldClosures, depth: usize) {
        match collection {
            HeldClosures::Parts(parts) if depth > 0 => {
                if let Some(item) = parts.last_mut() {
                    self.join_in(item, depth - 1);
                }
            }
            item => *item = item.joined(&self.held),
        }
    }
}
