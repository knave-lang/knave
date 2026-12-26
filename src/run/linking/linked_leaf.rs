use std::rc::Rc;

use super::links::Links;
use crate::run::natives::Native;
use crate::run::node::{Call, Callee, Function, Node};
use crate::run::value::{Closure, Value};
use crate::source::Span;
use crate::types::Type;

pub enum LinkedLeaf {
    Function(usize),
    Constant(usize),
    Native(Native),
    TextView,
}

impl LinkedLeaf {
    pub fn called(self, arguments: Vec<Node>, span: Option<Span>) -> Node {
        match self {
            Self::Function(function) => Self::call(Callee::Function(function), arguments, span),
            Self::Constant(constant) => {
                Self::call(Callee::Closure(Node::Constant(constant)), arguments, span)
            }
            Self::Native(native) => Self::call(Callee::Native(native), arguments, span),
            Self::TextView => Node::Sequence(arguments),
        }
    }

    pub fn value(self, ty: &Type, links: &mut Links<'_>) -> Node {
        match (self, ty) {
            (Self::Function(function), _) => Self::function(function),
            (Self::Constant(constant), _) => Node::Constant(constant),
            (called, Type::Function(_, parameters, _)) => {
                let slots = parameters.len();
                let body = called.called((0..slots).map(Node::Local).collect(), None);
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
        Node::Value(Value::Closure(Rc::new(Closure {
            function,
            captured: Vec::new(),
        })))
    }
}
