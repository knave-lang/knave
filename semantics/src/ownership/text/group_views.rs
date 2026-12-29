use super::argument_view::ArgumentView;

pub struct GroupViews {
    pub nodes: Vec<ArgumentView>,
    pub passed: Vec<usize>,
}
