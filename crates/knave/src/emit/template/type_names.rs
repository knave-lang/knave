use crate::core::PrimitiveType;
use crate::emit::fragment::{Code, Precedence};
use crate::types::{Type, TypeDisplay};

#[derive(Clone, Copy)]
pub struct TypeNames<'p> {
    display: TypeDisplay<'p>,
}

impl<'p> TypeNames<'p> {
    pub fn new(display: TypeDisplay<'p>) -> Self {
        Self {
            display: display.outside_messages(),
        }
    }

    pub fn shown(&self, ty: &Type, rust: &Code) -> Code {
        match ty {
            Type::Generic(_) => Self::name_at_run_time(&rust.text()),
            _ => self.written_name(ty),
        }
    }

    fn written_name(&self, ty: &Type) -> Code {
        Code::atom(format!("{:?}", self.display.show(ty)))
    }

    fn name_at_run_time(rust: &str) -> Code {
        let renamed: String = PrimitiveType::writable()
            .filter(|primitive| primitive.is_integer() || primitive.is_float())
            .map(PrimitiveType::names)
            .filter(|names| names.rust() != names.shown())
            .map(|names| format!("{:?} => {:?}, ", names.rust(), names.shown()))
            .collect();
        let named = format!("match std::any::type_name::<{rust}>() {{ {renamed}name => name }}");
        Code::joined(vec![Code::atom(named)], Precedence::Operator)
    }
}
