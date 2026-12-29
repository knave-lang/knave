#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DropEffect {
    Plain,
    Unknown,
    RunsDestructor,
}
