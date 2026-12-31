use crate::run::capture::Capture;

pub struct ScopeLayout {
    pub slots: usize,
    pub captures: Vec<Capture>,
}
