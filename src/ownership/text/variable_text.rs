use super::reaching_text::ReachingText;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VariableText {
    pub reaching: ReachingText,
    pub moved_onward: ReachingText,
}
