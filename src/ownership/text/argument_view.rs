use super::text_view_node::TextViewNode;
use crate::types::{Borrow, TextViewRow, TypedArgument};

#[derive(Clone, Debug)]
pub struct ArgumentView {
    position: usize,
    node: TextViewNode,
    borrow: Borrow,
}

impl ArgumentView {
    pub fn new(position: usize, row: &TextViewRow, borrow: Borrow) -> Self {
        Self {
            position,
            node: TextViewNode::new(row),
            borrow,
        }
    }

    pub fn node(&self) -> &TextViewNode {
        &self.node
    }

    pub fn place(&self, arguments: &mut [TypedArgument]) {
        let argument = &mut arguments[self.position];
        argument.value = self.node.viewing(argument.value.clone());
        argument.borrow = self.borrow;
    }
}
