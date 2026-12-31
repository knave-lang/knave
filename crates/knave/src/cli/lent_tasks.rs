#[derive(Clone, Debug)]
pub struct LentTasks {
    names: Vec<String>,
}

impl LentTasks {
    pub fn new(names: Vec<String>) -> Self {
        Self { names }
    }

    pub fn is_empty(&self) -> bool {
        self.names.is_empty()
    }

    pub fn includes(&self, task: &str) -> bool {
        self.names.iter().any(|name| name == task)
    }

    pub fn names(&self) -> &[String] {
        &self.names
    }
}
