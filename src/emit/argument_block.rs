use super::fragment::{Code, Fragment};
use super::preceded_code::PrecededCode;
use super::types::RustTypes;
use crate::types::Type;

#[derive(Default)]
pub struct ArgumentBlock {
    statements: Vec<Fragment>,
}

impl ArgumentBlock {
    pub fn bind(&mut self, binding: &str, value: PrecededCode) {
        self.statements.push(Fragment::Newline);
        self.statements.extend(value.bind(binding));
    }

    pub fn ending_with(mut self, call: Code, result: Option<&Type>) -> Code {
        self.statements.push(Fragment::Newline);
        self.statements.extend(call.fragments);
        if result.is_some_and(RustTypes::is_unit) {
            self.statements.push(Fragment::Text(";".to_string()));
        }
        Code::block(Fragment::braced(self.statements))
    }
}

#[cfg(test)]
mod tests {
    use super::ArgumentBlock;
    use crate::core::PrimitiveType;
    use crate::emit::fragment::Code;
    use crate::types::Type;

    #[test]
    fn a_block_drops_the_value_of_a_unit_call_alone() {
        for (result, ending) in [
            (Some(Type::unit()), "log(3);\n}"),
            (Some(Type::Primitive(PrimitiveType::I64)), "log(3)\n}"),
            (None, "log(3)\n}"),
        ] {
            let code = ArgumentBlock::default().ending_with(Code::atom("log(3)"), result.as_ref());
            assert!(code.text().ends_with(ending), "{result:?}: {}", code.text());
        }
    }
}
