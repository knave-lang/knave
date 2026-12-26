use std::rc::Rc;

use super::frame::Frame;
use super::node::{
    Arm, Assignment, Branches, Call, Callee, CaptureHolding, ClosureNode, ErrorConversion,
    Function, LinkedProgram, NextParameter, Node, RecordNode, UpdateOrder,
};
use super::panic::Panic;
use super::program_output::ProgramOutput;
use super::value::{CapturedCell, Closure, Place, Value};

pub struct Machine<'r> {
    program: &'r LinkedProgram,
    constants: Vec<Option<Value>>,
    output: &'r mut dyn ProgramOutput,
}

enum Interruption {
    Recur,
    Return(Value),
    Panic(Panic),
}

type Evaluated<T = Value> = Result<T, Interruption>;

impl From<Panic> for Interruption {
    fn from(panic: Panic) -> Self {
        Self::Panic(panic)
    }
}

impl<'r> Machine<'r> {
    pub fn new(program: &'r LinkedProgram, output: &'r mut dyn ProgramOutput) -> Self {
        Self {
            program,
            constants: program.constants.iter().map(|_| None).collect(),
            output,
        }
    }

    pub fn run(&mut self) -> Result<(), Panic> {
        self.call_function(self.program.entry, Vec::new(), &[])
            .map(|_| ())
    }

    fn call_function(
        &mut self,
        function: usize,
        arguments: Vec<Value>,
        captured: &[CapturedCell],
    ) -> Result<Value, Panic> {
        let function = &self.program.functions[function];
        let mut frame = Frame::new(function.slots).capturing(captured);
        frame.bind_parameters(arguments);
        self.evaluate(function, frame)
    }

    fn constant(&mut self, constant: usize) -> Result<Value, Panic> {
        if let Some(value) = &self.constants[constant] {
            return Ok(value.clone());
        }
        let definition = &self.program.constants[constant];
        let value = self.evaluate(definition, Frame::new(definition.slots))?;
        self.constants[constant] = Some(value.clone());
        Ok(value)
    }

    fn evaluate(&mut self, function: &'r Function, frame: Frame) -> Result<Value, Panic> {
        let mut evaluation = Evaluation {
            machine: self,
            frame,
        };
        loop {
            match evaluation.value(&function.body) {
                Ok(value) | Err(Interruption::Return(value)) => return Ok(value),
                Err(Interruption::Panic(panic)) => return Err(panic),
                Err(Interruption::Recur) => {}
            }
        }
    }
}

struct Evaluation<'m, 'r> {
    machine: &'m mut Machine<'r>,
    frame: Frame,
}

impl<'r> Evaluation<'_, 'r> {
    fn value(&mut self, node: &'r Node) -> Evaluated {
        match node {
            Node::Value(value) => Ok(value.clone()),
            Node::Local(slot) => Ok(self.frame.value(*slot)),
            Node::Constant(constant) => Ok(self.machine.constant(*constant)?),
            Node::Closure(closure) => Ok(self.closure(closure)),
            Node::Call(call) => self.call(call),
            Node::Recur(parameters) => self.recur(parameters),
            Node::Try(value, conversion) => self.propagate(value, *conversion),
            Node::Borrow(place) => Ok(Value::Reference(self.place(place)?)),
            Node::Read(value) => Ok(self.value(value)?.through_references()),
            Node::Sequence(nodes) => self.sequence(nodes),
            Node::Let(slot, value) => self.bind(*slot, value),
            Node::If(branches) => self.branch(branches),
            Node::Match(value, arms) => self.select(value, arms),
            Node::Record(record) => self.record(record),
            Node::Update(base, order, parts) => self.update(base, *order, parts),
            Node::Part(owner, part) => Ok(self.value(owner)?.part(*part).through_references()),
            Node::Assign(assignment) => self.assign(assignment),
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
        let returned = match &call.callee {
            Callee::Function(function) => {
                let arguments = self.values(&call.arguments)?;
                self.machine.call_function(*function, arguments, &[])
            }
            Callee::Native(native) => {
                let arguments = self.values(&call.arguments)?;
                native.call(arguments, self.machine.output)
            }
            Callee::Closure(callee) => {
                let callee = self.value(callee)?.through_references();
                let arguments = self.values(&call.arguments)?;
                let Value::Closure(closure) = callee else {
                    unreachable!("a checked program calls a function only");
                };
                (self.machine).call_function(closure.function, arguments, &closure.captured)
            }
        };
        Ok(returned.map_err(|panic| panic.reached_by(call.span))?)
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
                    Place::of_cell(self.frame.cell(slot)).write(value);
                }
            }
        }
        Err(Interruption::Recur)
    }

    fn propagate(&mut self, value: &'r Node, conversion: ErrorConversion) -> Evaluated {
        let value = self.value(value)?.through_references();
        if value.as_record().variant == Value::FIRST_VARIANT {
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

    fn place(&mut self, node: &'r Node) -> Evaluated<Place> {
        match node {
            Node::Local(slot) => Ok(Place::of_cell(self.frame.cell(*slot))),
            Node::Part(owner, part) => Ok(self.place(owner)?.part(*part)),
            Node::Read(inner) | Node::Borrow(inner) => self.place(inner),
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
        match self.value(&branches.test)?.through_references() {
            Value::Bool(true) => self.value(&branches.then),
            _ => self.value(&branches.otherwise),
        }
    }

    fn select(&mut self, value: &'r Node, arms: &'r [Arm]) -> Evaluated {
        let value = self.value(value)?;
        let arm = (arms.iter())
            .find(|arm| arm.pattern.matches(value.clone(), &mut self.frame))
            .unwrap_or_else(|| unreachable!("a checked `match` covers every value"));
        self.value(&arm.body)
    }

    fn record(&mut self, record: &'r RecordNode) -> Evaluated {
        let mut parts = vec![Value::Unit; record.parts.len()];
        for (part, value) in self.changes(&record.parts)? {
            parts[part] = value;
        }
        Ok(Value::record(record.variant, parts))
    }

    fn update(
        &mut self,
        base: &'r Node,
        order: UpdateOrder,
        changed: &'r [(usize, Node)],
    ) -> Evaluated {
        let (mut parts, changed) = match order {
            UpdateOrder::BaseFirst => {
                let parts = self.parts_of(base)?;
                (parts, self.changes(changed)?)
            }
            UpdateOrder::PartsFirst => {
                let changed = self.changes(changed)?;
                (self.parts_of(base)?, changed)
            }
        };
        for (part, value) in changed {
            parts[part] = value;
        }
        Ok(Value::record(Value::FIRST_VARIANT, parts))
    }

    fn parts_of(&mut self, base: &'r Node) -> Evaluated<Vec<Value>> {
        let base = self.value(base)?.through_references();
        Ok(base.as_record().parts.clone())
    }

    fn changes(&mut self, nodes: &'r [(usize, Node)]) -> Evaluated<Vec<(usize, Value)>> {
        (nodes.iter())
            .map(|(part, node)| Ok((*part, self.value(node)?)))
            .collect()
    }

    fn assign(&mut self, assignment: &'r Assignment) -> Evaluated {
        let value = self.value(&assignment.value)?;
        self.place(&assignment.place)?.write(value);
        Ok(Value::Unit)
    }
}
