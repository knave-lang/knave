use super::fragment::{Code, Fragment};
use super::locals::LocalNames;
use super::preceded_code::PrecededCode;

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

    pub fn bind(&mut self, temporary: &str, value: PrecededCode) {
        self.statements.push(Fragment::Newline);
        self.statements.extend(value.bind(temporary));
    }

    pub fn ending_with(mut self, call: Code) -> Code {
        self.statements.push(Fragment::Newline);
        self.statements.extend(call.fragments);
        Code::block(Fragment::braced(self.statements))
    }
}

#[cfg(test)]
mod tests {
    use super::ArgumentBlock;
    use crate::emit::locals::LocalNames;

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
}
