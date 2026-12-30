#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum AssemblyForm {
    Literal,
    Call,
    TemplateCall,
}
