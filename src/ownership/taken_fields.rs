use std::rc::Rc;

pub struct TakenFields<'n> {
    names: Vec<Rc<str>>,
    owner: &'n str,
}

impl<'n> TakenFields<'n> {
    pub fn new(names: &[Rc<str>], owner: &'n str) -> Self {
        Self {
            names: names.to_vec(),
            owner,
        }
    }

    pub fn names(&self) -> &[Rc<str>] {
        &self.names
    }

    pub fn owner(&self) -> &'n str {
        self.owner
    }

    pub fn add(&mut self, names: &[Rc<str>]) {
        for name in names {
            if !self.names.contains(name) {
                self.names.push(Rc::clone(name));
            }
        }
    }
}
