use super::error_conversion::ErrorConversion;
use super::leaf::Leaf;
use super::natives::Native;
use super::pattern::Pattern;
use super::update_order::UpdateOrder;
use crate::source::Span;

pub enum Node {
    Leaf(Leaf),
    Call(Box<Call>),
    Access(Access),
    Store(Store),
    Control(Control),
    Record(Construction),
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

pub struct Assignment {
    pub place: Node,
    pub value: Node,
}
