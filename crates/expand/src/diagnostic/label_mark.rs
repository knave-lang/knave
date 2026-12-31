#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LabelMark {
    MacroCall,
    Definition,
    Cause,
}
