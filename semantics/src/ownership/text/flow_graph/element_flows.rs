use std::ops::Range;

use rustc_hash::FxHashSet;

use super::element_marks::ElementMarks;
use crate::ownership::text::node_id::NodeId;

#[derive(Clone, Default)]
pub struct ElementFlows {
    elements: FxHashSet<NodeId>,
    declared: FxHashSet<NodeId>,
    passing: FxHashSet<usize>,
    marks: ElementMarks,
}

impl ElementFlows {
    pub fn pass(&mut self, element: NodeId, flows: Range<usize>) {
        self.elements.insert(element);
        self.passing.extend(flows);
    }

    pub fn declare(&mut self, element: NodeId) {
        self.declared.insert(element);
    }

    pub fn marks(&self) -> &ElementMarks {
        &self.marks
    }

    pub fn marks_mut(&mut self) -> &mut ElementMarks {
        &mut self.marks
    }

    pub fn hold(&self, node: NodeId) -> bool {
        self.elements.contains(&node)
    }

    pub fn are_declared_at(&self, node: NodeId) -> bool {
        self.declared.contains(&node)
    }

    pub fn are_passed_by(&self, flow: usize) -> bool {
        self.passing.contains(&flow)
    }
}
