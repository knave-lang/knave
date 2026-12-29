use std::rc::Rc;

use super::links::Links;
use super::passage::Passage;
use crate::run::function::Function;
use crate::run::leaf::Leaf;
use crate::run::natives::Native;
use crate::run::node::{Call, Callee, Control, Node};
use crate::run::value::{Closure, Value};
use crate::source::Span;
use crate::types::{Type, Unborrowed};

pub enum LinkedLeaf {
    Function(usize),
    Constant(usize),
    Native(Native),
    TextView,
}

impl LinkedLeaf {
    pub fn taken(&self, parameters: &[Type]) -> Vec<Type> {
        match self {
            Self::Function(_) | Self::Constant(_) => parameters.to_vec(),
            Self::Native(_) | Self::TextView => (parameters.iter())
                .map(|parameter| Unborrowed::of(parameter).clone())
                .collect(),
        }
    }

    pub fn called(self, arguments: Vec<Node>, span: Option<Span>) -> Node {
        match self {
            Self::Function(function) => Self::call(Callee::Function(function), arguments, span),
            Self::Constant(constant) => {
                let constant = Node::Leaf(Leaf::Constant(constant));
                Self::call(Callee::Closure(constant), arguments, span)
            }
            Self::Native(native) => Self::call(Callee::Native(native), arguments, span),
            Self::TextView => Node::Control(Control::Sequence(arguments)),
        }
    }

    pub fn value(self, ty: &Type, links: &mut Links<'_>) -> Node {
        match (self, ty) {
            (Self::Function(function), _) => Self::function(function),
            (Self::Constant(constant), _) => Node::Leaf(Leaf::Constant(constant)),
            (called, Type::Function(_, parameters, _)) => {
                let slots = parameters.len();
                let arguments = (parameters.iter().zip(called.taken(parameters)).enumerate())
                    .map(|(slot, (parameter, taken))| {
                        Passage::between(parameter, &taken).of(Node::Leaf(Leaf::Local(slot)))
                    })
                    .collect();
                let body = called.called(arguments, None);
                Self::function(links.add_function(Function { slots, body }))
            }
            (constant, _) => constant.called(Vec::new(), None),
        }
    }

    fn call(callee: Callee, arguments: Vec<Node>, span: Option<Span>) -> Node {
        Node::Call(Box::new(Call {
            callee,
            arguments,
            span,
        }))
    }

    fn function(function: usize) -> Node {
        Node::Leaf(Leaf::Value(Value::Closure(Rc::new(Closure {
            function,
            captured: Vec::new(),
        }))))
    }
}

#[cfg(test)]
mod tests {
    use super::LinkedLeaf;
    use crate::types::Type;

    #[test]
    fn a_native_takes_what_a_borrow_refers_to_and_a_function_takes_the_borrow() {
        let borrowed = [Type::mutable(Type::bool())];
        assert_eq!(LinkedLeaf::TextView.taken(&borrowed), [Type::bool()]);
        assert_eq!(LinkedLeaf::Function(0).taken(&borrowed), borrowed);
    }
}
