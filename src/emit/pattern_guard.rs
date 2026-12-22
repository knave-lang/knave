use super::fragment::Code;
use super::pattern_shape::PatternShape;

pub(super) struct PatternGuard<'a> {
    shape: &'a PatternShape,
}

impl<'a> PatternGuard<'a> {
    pub(super) fn new(shape: &'a PatternShape) -> Self {
        Self { shape }
    }

    pub(super) fn matches(&self, expression: &str) -> Code {
        let pattern = self.shape.guard.text();
        let conditions: Vec<String> = self.shape.guards.iter().map(Code::text).collect();
        let guard = match conditions.is_empty() {
            true => pattern,
            false => format!("{pattern} if {}", conditions.join(" && ")),
        };
        Code::atom(format!("matches!({expression}, {guard})"))
    }
}
