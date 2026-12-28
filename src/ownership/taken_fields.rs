use std::rc::Rc;

pub struct TakenFields {
    names: Vec<Rc<str>>,
    owner: String,
}

impl TakenFields {
    pub fn new(names: &[Rc<str>], owner: String) -> Self {
        Self {
            names: names.to_vec(),
            owner,
        }
    }

    pub fn names(&self) -> &[Rc<str>] {
        &self.names
    }

    pub fn owner(&self) -> &str {
        &self.owner
    }

    pub fn add(&mut self, names: &[Rc<str>]) {
        for name in names {
            if !self.names.contains(name) {
                self.names.push(Rc::clone(name));
            }
        }
    }
}
