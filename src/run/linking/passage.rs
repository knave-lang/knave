use super::held_borrows::HeldBorrows;
use crate::run::node::{Access, Node};
use crate::types::Type;

#[derive(Clone, Copy)]
pub struct Passage {
    held: usize,
    taken: usize,
}

impl Passage {
    pub fn between(held: &Type, taken: &Type) -> Self {
        Self {
            held: HeldBorrows::count(held),
            taken: HeldBorrows::count(taken),
        }
    }

    pub fn of(self, node: Node) -> Node {
        if self.held < self.taken {
            return Node::Access(Access::Borrow(Box::new(node)));
        }
        (self.taken..self.held).fold(node, |node, _| Node::Access(Access::Follow(Box::new(node))))
    }
}
