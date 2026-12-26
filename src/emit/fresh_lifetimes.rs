use std::cell::RefCell;

pub struct FreshLifetimes {
    reserved: Vec<String>,
    issued: RefCell<Vec<String>>,
    upcoming: RefCell<Vec<String>>,
}

impl FreshLifetimes {
    const LETTERS: usize = 26;

    pub fn new(reserved: Vec<String>) -> Self {
        Self {
            reserved,
            issued: RefCell::default(),
            upcoming: RefCell::default(),
        }
    }

    pub fn issue(&self) -> String {
        let name = Self::unused_name(&[self.reserved.clone(), self.issued()].concat());
        self.issued.borrow_mut().push(name.clone());
        name
    }

    pub fn taken(&self) -> Vec<String> {
        [
            self.reserved.as_slice(),
            &self.issued.borrow(),
            &self.upcoming.borrow(),
        ]
        .concat()
    }

    pub fn foreseeing(&self, show: impl Fn() -> Vec<String>) -> Vec<String> {
        let already_issued = self.issued.borrow().len();
        let shown = show();
        let upcoming = self.issued.borrow_mut().split_off(already_issued);
        if upcoming.is_empty() {
            return shown;
        }
        self.upcoming.replace(upcoming);
        show()
    }

    pub fn issued(&self) -> Vec<String> {
        self.issued.borrow().clone()
    }

    pub fn unused_name(used: &[String]) -> String {
        let mut position = 0;
        loop {
            let name = if position < Self::LETTERS {
                format!(
                    "'{}",
                    char::from(b'a' + u8::try_from(position).expect("fewer than 26"))
                )
            } else {
                format!("'a{position}")
            };
            if !used.contains(&name) {
                return name;
            }
            position += 1;
        }
    }
}
