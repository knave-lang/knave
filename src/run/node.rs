use super::natives::Native;
use super::pattern::Pattern;
use super::value::Value;
use crate::source::Span;

pub struct LinkedProgram {
    pub entry: usize,
    pub functions: Vec<Function>,
    pub constants: Vec<Function>,
}

pub struct Function {
    pub slots: usize,
    pub body: Node,
}

pub enum Node {
    Leaf(Leaf),
    Call(Box<Call>),
    Access(Access),
    Store(Store),
    Control(Control),
    Record(Construction),
}

pub enum Leaf {
    Value(Value),
    Local(usize),
    Constant(usize),
    Closure(ClosureNode),
}

pub enum Access {
    Borrow(Box<Node>),
    Follow(Box<Node>),
    Part(Box<Node>, usize),
}

pub enum Store {
    Let(usize, Box<Node>),
    Assign(Box<Assignment>),
}

pub enum Control {
    Sequence(Vec<Node>),
    If(Box<Branches>),
    Match(Box<Node>, Vec<Arm>),
    Try(Box<Node>, ErrorConversion),
    Recur(Vec<NextParameter>),
}

pub enum Construction {
    New(RecordNode),
    Update(Box<Node>, UpdateOrder, Vec<(usize, Node)>),
}

pub struct ClosureNode {
    pub function: usize,
    pub captures: Vec<Capture>,
    pub holding: CaptureHolding,
}

#[derive(Clone, Copy)]
pub struct Capture {
    pub outer: usize,
    pub inner: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaptureHolding {
    Copies,
    Cells,
}

pub struct Call {
    pub callee: Callee,
    pub arguments: Vec<Node>,
    pub span: Option<Span>,
}

pub enum Callee {
    Closure(Node),
    Function(usize),
    Native(Native),
}

pub enum NextParameter {
    Rebound(Node),
    WrittenThrough(Node),
}

#[derive(Clone, Copy)]
pub enum ErrorConversion {
    Identity,
    Wrapped { variant: usize },
}

pub struct Branches {
    pub test: Node,
    pub then: Node,
    pub otherwise: Node,
}

pub struct Arm {
    pub pattern: Pattern,
    pub body: Node,
}

pub struct RecordNode {
    pub variant: usize,
    pub parts: Vec<(usize, Node)>,
}

#[derive(Clone, Copy)]
pub enum UpdateOrder {
    PartsFirst,
    BaseFirst,
}

pub struct Assignment {
    pub place: Node,
    pub value: Node,
}
