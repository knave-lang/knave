use super::fragment::{Code, Fragment};
use super::locals::LocalNames;
use super::preceded_code::PrecededCode;
use super::types::RustTypes;
use crate::types::Type;

#[derive(Default)]
pub struct ArgumentBlock {
    names_of_the_text: Vec<String>,
    statements: Vec<Fragment>,
}

impl ArgumentBlock {
    const TEMPORARY_PREFIX: &str = "call_argument_";

    pub fn before_the_text(text: &str) -> Self {
        let words = text.split(|character: char| !character.is_alphanumeric() && character != '_');
        let names = words.filter(|word| word.starts_with(Self::TEMPORARY_PREFIX));
        Self {
            names_of_the_text: names.map(str::to_string).collect(),
            ..Self::default()
        }
    }

    pub fn temporary(&self, locals: &mut LocalNames, position: usize) -> String {
        let base = format!("{}{position}", Self::TEMPORARY_PREFIX);
        loop {
            let temporary = locals.temporary(&base);
            if !self.names_of_the_text.contains(&temporary) {
                return temporary;
            }
        }
    }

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
    use crate::emit::locals::LocalNames;
    use crate::types::Type;

    #[test]
    fn a_temporary_takes_no_name_of_the_text() {
        for (text, name) in [
            ("{0}.push({1})", "call_argument_1"),
            ("call_argument_2 + my_call_argument_1", "call_argument_1"),
            ("{{ let call_argument_1 = 2; }}", "call_argument_1_2"),
            ("call_argument_1+call_argument_1_2", "call_argument_1_3"),
        ] {
            let block = ArgumentBlock::before_the_text(text);
            assert_eq!(block.temporary(&mut LocalNames::new([]), 1), name, "{text}");
        }
    }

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
