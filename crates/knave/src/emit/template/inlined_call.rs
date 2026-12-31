pub struct InlinedCall {
    position: usize,
    arguments: Vec<String>,
}

impl InlinedCall {
    pub fn new(position: usize, arguments: &[&str]) -> Self {
        Self {
            position,
            arguments: arguments.iter().map(ToString::to_string).collect(),
        }
    }

    pub fn position(&self) -> usize {
        self.position
    }

    pub fn arguments(&self) -> Vec<&str> {
        self.arguments.iter().map(String::as_str).collect()
    }
}
