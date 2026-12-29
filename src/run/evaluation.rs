use std::rc::Rc;

use super::capture_holding::CaptureHolding;
use super::closure_node::ClosureNode;
use super::error_conversion::ErrorConversion;
use super::frame::Frame;
use super::function::Function;
use super::interruption::{Evaluated, Interruption};
use super::leaf::Leaf;
use super::matched::Matched;
use super::node::{
    Access, Arm, Assignment, Branches, Call, Callee, Control, NextParameter, Node, Store,
};
use super::node_evaluation::NodeEvaluation;
use super::panic::Panic;
use super::place::Place;
use super::program_calls::ProgramCalls;
use super::record_evaluation::RecordEvaluation;
use super::value::{CapturedCell, Closure, Value};

pub struct Evaluation<'m> {
    program: &'m mut dyn ProgramCalls,
    frame: Frame,
}

impl<'m, 'r> Evaluation<'m> {
    pub fn new(program: &'m mut dyn ProgramCalls, frame: Frame) -> Self {
        Self { program, frame }
    }

    pub fn returned_by(mut self, function: &'r Function) -> Result<Value, Panic> {
        loop {
            match self.value(&function.body) {
                Ok(value) | Err(Interruption::Return(value)) => return Ok(value),
                Err(Interruption::Panic(panic)) => return Err(panic),
                Err(Interruption::Recur) => {}
            }
        }
    }

    fn leaf(&mut self, leaf: &Leaf) -> Evaluated {
        match leaf {
            Leaf::Value(value) => Ok(value.clone()),
            Leaf::Local(slot) => Ok(self.frame.value(*slot)),
            Leaf::Constant(constant) => Ok(self.program.constant(*constant)?),
            Leaf::Closure(closure) => Ok(self.closure(closure)),
        }
    }

    fn access(&mut self, access: &'r Access) -> Evaluated {
        match access {
            Access::Borrow(place) => Ok(Value::Reference(self.place(place)?)),
            Access::Follow(reference) => Ok(self.value(reference)?.into_place().read()),
            Access::Part(owner, part) => Ok(self.value(owner)?.part(*part)),
        }
    }

    fn store(&mut self, store: &'r Store) -> Evaluated {
        match store {
            Store::Let(slot, value) => self.bind(*slot, value),
            Store::Assign(assignment) => self.assign(assignment),
        }
    }

    fn control(&mut self, control: &'r Control) -> Evaluated {
        match control {
            Control::Sequence(nodes) => self.sequence(nodes),
            Control::If(branches) => self.branch(branches),
            Control::Match(value, arms) => self.select(value, arms),
            Control::Try(value, conversion) => self.propagate(value, *conversion),
            Control::Recur(parameters) => self.recur(parameters),
        }
    }

    fn closure(&mut self, closure: &ClosureNode) -> Value {
        let captured = (closure.captures.iter())
            .map(|capture| CapturedCell {
                slot: capture.inner,
                cell: match closure.holding {
                    CaptureHolding::Copies => self.frame.value(capture.outer).into_cell(),
                    CaptureHolding::Cells => self.frame.cell(capture.outer),
                },
            })
            .collect();
        Value::Closure(Rc::new(Closure {
            function: closure.function,
            captured,
        }))
    }

    fn call(&mut self, call: &'r Call) -> Evaluated {
        let returned = self.returned(call)?;
        Ok(returned.map_err(|panic| panic.reached_by(call.span))?)
    }

    fn returned(&mut self, call: &'r Call) -> Evaluated<Result<Value, Panic>> {
        match &call.callee {
            Callee::Closure(callee) => self.closure_returned(callee, &call.arguments),
            Callee::Function(function) => {
                let arguments = self.values(&call.arguments)?;
                Ok(self.program.call_function(*function, arguments, &[]))
            }
            Callee::Native(native) => {
                let arguments = self.values(&call.arguments)?;
                Ok(self.program.call_native(native, arguments))
            }
        }
    }

    fn closure_returned(
        &mut self,
        callee: &'r Node,
        arguments: &'r [Node],
    ) -> Evaluated<Result<Value, Panic>> {
        let callee = self.value(callee)?;
        let arguments = self.values(arguments)?;
        let Value::Closure(closure) = callee else {
            unreachable!("a checked program calls a function only");
        };
        Ok((self.program).call_function(closure.function, arguments, &closure.captured))
    }

    fn values(&mut self, nodes: &'r [Node]) -> Evaluated<Vec<Value>> {
        nodes.iter().map(|node| self.value(node)).collect()
    }

    fn recur(&mut self, parameters: &'r [NextParameter]) -> Evaluated {
        let next: Vec<Value> = (parameters.iter())
            .map(|parameter| match parameter {
                NextParameter::Rebound(node) | NextParameter::WrittenThrough(node) => {
                    self.value(node)
                }
            })
            .collect::<Evaluated<_>>()?;
        for (slot, (parameter, value)) in parameters.iter().zip(next).enumerate() {
            match parameter {
                NextParameter::Rebound(_) => self.frame.bind(slot, value),
                NextParameter::WrittenThrough(_) => {
                    self.frame.value(slot).into_place().write(value)
                }
            }
        }
        Err(Interruption::Recur)
    }

    fn propagate(&mut self, value: &'r Node, conversion: ErrorConversion) -> Evaluated {
        let value = self.value(value)?;
        if value.as_record().variant == Value::SUCCESS_VARIANT {
            return Ok(value.part(0));
        }
        Err(Interruption::Return(match conversion {
            ErrorConversion::Identity => value,
            ErrorConversion::Wrapped { variant } => Value::record(
                value.as_record().variant,
                vec![Value::record(variant, vec![value.part(0)])],
            ),
        }))
    }

    fn place(&mut self, node: &'r Node) -> Evaluated<Place<Value>> {
        match node {
            Node::Leaf(Leaf::Local(slot)) => Ok(Place::of_cell(self.frame.cell(*slot))),
            Node::Access(Access::Part(owner, part)) => Ok(self.place(owner)?.part(*part)),
            Node::Access(Access::Follow(reference)) => {
                Ok(self.place(reference)?.read().into_place())
            }
            _ => Ok(Place::of_cell(self.value(node)?.into_cell())),
        }
    }

    fn sequence(&mut self, nodes: &'r [Node]) -> Evaluated {
        let mut last = Value::Unit;
        for node in nodes {
            last = self.value(node)?;
        }
        Ok(last)
    }

    fn bind(&mut self, slot: usize, value: &'r Node) -> Evaluated {
        let value = self.value(value)?;
        self.frame.bind(slot, value);
        Ok(Value::Unit)
    }

    fn branch(&mut self, branches: &'r Branches) -> Evaluated {
        match self.value(&branches.test)? {
            Value::Bool(true) => self.value(&branches.then),
            _ => self.value(&branches.otherwise),
        }
    }

    fn select(&mut self, value: &'r Node, arms: &'r [Arm]) -> Evaluated {
        let matched = Matched::Held(self.value(value)?);
        let arm = (arms.iter())
            .find(|arm| arm.pattern.matches(&matched, &mut self.frame))
            .unwrap_or_else(|| unreachable!("a checked `match` covers every value"));
        self.value(&arm.body)
    }

    fn assign(&mut self, assignment: &'r Assignment) -> Evaluated {
        let value = self.value(&assignment.value)?;
        self.place(&assignment.place)?.write(value);
        Ok(Value::Unit)
    }
}

impl<'r> NodeEvaluation<'r> for Evaluation<'_> {
    fn value(&mut self, node: &'r Node) -> Evaluated {
        match node {
            Node::Leaf(leaf) => self.leaf(leaf),
            Node::Call(call) => self.call(call),
            Node::Access(access) => self.access(access),
            Node::Store(store) => self.store(store),
            Node::Control(control) => self.control(control),
            Node::Record(construction) => RecordEvaluation::new(self).construct(construction),
        }
    }
}
