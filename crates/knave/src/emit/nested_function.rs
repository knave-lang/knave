use super::fragment::Fragment;

pub(super) struct NestedFunction {
    pub name: String,
    pub parameters: Vec<String>,
    pub body: Vec<Fragment>,
}
