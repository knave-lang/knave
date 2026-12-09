use super::lexeme::Lexeme;
use super::lexeme_generics::LexemeGenerics;
use super::operator_operand::OperatorOperand;
use super::template_symbols::TemplateSymbols;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Callee<'t> {
    Group,
    Function(&'t str),
    Macro(Option<&'t str>),
    Cast,
    Method,
    Value,
    Unnamed,
}

impl Callee<'_> {
    const PROMOTED_FUNCTIONS: [(&'static str, OperatorOperand); 6] = [
        ("align_of", OperatorOperand::Builtin),
        ("max_value", OperatorOperand::Builtin),
        ("min_value", OperatorOperand::Builtin),
        ("null", OperatorOperand::Other),
        ("null_mut", OperatorOperand::Other),
        ("size_of", OperatorOperand::Builtin),
    ];
    const LITERAL_MACROS: [(&'static str, OperatorOperand); 9] = [
        ("cfg", OperatorOperand::Builtin),
        ("column", OperatorOperand::Builtin),
        ("concat", OperatorOperand::Other),
        ("env", OperatorOperand::Other),
        ("file", OperatorOperand::Other),
        ("line", OperatorOperand::Builtin),
        ("module_path", OperatorOperand::Other),
        ("option_env", OperatorOperand::Other),
        ("stringify", OperatorOperand::Other),
    ];

    pub fn is_a_call(self) -> bool {
        match self {
            Callee::Function(name) => {
                !name.starts_with(char::is_uppercase) && Self::promoted_value(name).is_none()
            }
            Callee::Value => true,
            _ => false,
        }
    }

    pub fn value(self) -> Option<OperatorOperand> {
        match self {
            Callee::Group => None,
            Callee::Function(name) => {
                Some(Self::promoted_value(name).unwrap_or(OperatorOperand::Other))
            }
            Callee::Macro(Some(name)) => Some(
                Self::listed_value(&Self::LITERAL_MACROS, name).unwrap_or(OperatorOperand::Other),
            ),
            _ => Some(OperatorOperand::Other),
        }
    }

    pub fn is_literal_macro(name: &str) -> bool {
        Self::listed_value(&Self::LITERAL_MACROS, name).is_some()
    }

    fn promoted_value(name: &str) -> Option<OperatorOperand> {
        Self::listed_value(&Self::PROMOTED_FUNCTIONS, name)
    }

    fn listed_value(list: &[(&str, OperatorOperand)], name: &str) -> Option<OperatorOperand> {
        list.iter()
            .find(|(listed, _)| *listed == name)
            .map(|(_, value)| *value)
    }
}

#[derive(Clone, Copy)]
pub(super) struct TemplateCallee<'l, 't> {
    lexemes: &'l [Lexeme<'t>],
    generics: LexemeGenerics<'l, 't>,
}

impl<'l, 't> TemplateCallee<'l, 't> {
    pub fn new(lexemes: &'l [Lexeme<'t>]) -> Self {
        Self {
            lexemes,
            generics: LexemeGenerics::new(lexemes),
        }
    }

    pub fn of_group(&self, open: usize) -> Callee<'t> {
        let Some(before) = open.checked_sub(1) else {
            return Callee::Group;
        };
        match self.lexemes[before] {
            Lexeme::Word(TemplateSymbols::CAST) => Callee::Cast,
            Lexeme::Word(name) => Callee::Function(name),
            Lexeme::Argument(_) if self.follows_a_member(before) => Callee::Method,
            Lexeme::Argument(_) => Callee::Value,
            Lexeme::Symbol(symbol) => self.after_symbol(before, symbol),
            _ => Callee::Group,
        }
    }

    fn after_symbol(&self, position: usize, symbol: char) -> Callee<'t> {
        match symbol {
            TemplateSymbols::MACRO => Callee::Macro(self.word_before(position)),
            TemplateSymbols::GROUP_END | TemplateSymbols::INDEX_END => Callee::Value,
            _ if self.generics.closes(position) => self.turbofish(position),
            _ => Callee::Group,
        }
    }

    fn follows_a_member(&self, position: usize) -> bool {
        position
            .checked_sub(1)
            .is_some_and(|member| self.lexemes[member] == Lexeme::Symbol(TemplateSymbols::MEMBER))
    }

    fn word_before(&self, position: usize) -> Option<&'t str> {
        match self.lexemes[position.checked_sub(1)?] {
            Lexeme::Word(name) => Some(name),
            _ => None,
        }
    }

    fn turbofish(&self, generics_end: usize) -> Callee<'t> {
        let name = self
            .generics
            .start(generics_end)
            .and_then(|start| start.checked_sub(3))
            .map(|at| self.lexemes[at]);
        match name {
            Some(Lexeme::Word(name)) => Callee::Function(name),
            _ => Callee::Unnamed,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Callee, TemplateCallee};
    use crate::core::lexeme::Lexeme;
    use crate::core::template_lexer::TemplateLexer;

    struct CalleeFixture;

    impl CalleeFixture {
        fn of_last_group(text: &str) -> Callee<'_> {
            let lexemes = TemplateLexer::default().lex(text);
            let open = lexemes
                .iter()
                .rposition(|lexeme| *lexeme == Lexeme::Symbol('('))
                .expect("a group");
            TemplateCallee::new(&lexemes).of_group(open)
        }
    }

    #[test]
    fn names_what_comes_before_a_group() {
        for (text, callee) in [
            ("(1)", Callee::Group),
            ("1 + (2)", Callee::Group),
            ("f(1)", Callee::Function("f")),
            ("x.len()", Callee::Function("len")),
            ("size_of::<i64>()", Callee::Function("size_of")),
            ("::<i64>()", Callee::Unnamed),
            ("line!()", Callee::Macro(Some("line"))),
            ("1 as (i64)", Callee::Cast),
            ("f(1)(2)", Callee::Value),
            ("x[0](1)", Callee::Value),
        ] {
            assert_eq!(CalleeFixture::of_last_group(text), callee, "{text}");
        }
    }

    #[test]
    fn names_an_argument_after_a_member_a_method() {
        let lexemes = [
            Lexeme::Argument(0),
            Lexeme::Symbol('.'),
            Lexeme::Argument(1),
            Lexeme::Symbol('('),
            Lexeme::Symbol(')'),
        ];
        let callee = TemplateCallee::new(&lexemes);
        assert_eq!(callee.of_group(3), Callee::Method);
        assert_eq!(
            TemplateCallee::new(&lexemes[2..]).of_group(1),
            Callee::Value
        );
    }

    #[test]
    fn calls_only_a_function_or_a_value() {
        assert!(Callee::Function("f").is_a_call());
        assert!(Callee::Value.is_a_call());
        for callee in [
            Callee::Function("size_of"),
            Callee::Function("Some"),
            Callee::Method,
            Callee::Macro(Some("line")),
            Callee::Cast,
            Callee::Group,
            Callee::Unnamed,
        ] {
            assert!(!callee.is_a_call(), "{callee:?}");
        }
    }

    #[test]
    fn gives_a_builtin_value_only_for_a_listed_function_or_macro() {
        use crate::core::OperatorOperand;
        for (callee, value) in [
            (Callee::Function("size_of"), Some(OperatorOperand::Builtin)),
            (Callee::Function("null"), Some(OperatorOperand::Other)),
            (Callee::Function("f"), Some(OperatorOperand::Other)),
            (Callee::Macro(Some("cfg")), Some(OperatorOperand::Builtin)),
            (Callee::Macro(Some("env")), Some(OperatorOperand::Other)),
            (Callee::Macro(None), Some(OperatorOperand::Other)),
            (Callee::Method, Some(OperatorOperand::Other)),
            (Callee::Group, None),
        ] {
            assert_eq!(callee.value(), value, "{callee:?}");
        }
        assert!(Callee::is_literal_macro("stringify"));
        assert!(!Callee::is_literal_macro("vec"));
    }
}
