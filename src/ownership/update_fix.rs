use std::rc::Rc;

pub enum UpdateFix {
    ChangeValueInPlace,
    ChangeFieldInPlace { read: String },
    CloneField { read: String },
    SetFields { fields: Vec<Rc<str>>, owner: String },
}
