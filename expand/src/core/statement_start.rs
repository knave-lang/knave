use super::lexeme::Lexeme;
use super::lexeme_trail::LexemeTrail;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum StatementStart {
    Fresh,
    Prefix,
    Qualifier,
    MacroPath,
    MacroMark,
    Block,
    Item,
    Other,
}

impl StatementStart {
    const PREFIXES: [Lexeme<'static>; 2] = [Lexeme::Symbol('#'), Lexeme::Word("pub")];
    const PREFIX_MARKS: &'static str = "!([";
    const PREFIX_ENDS: [Lexeme<'static>; 2] = [Lexeme::Symbol(')'), Lexeme::Symbol(']')];
    const QUALIFIERS: [Lexeme<'static>; 5] = [
        Lexeme::Word("async"),
        Lexeme::Word("const"),
        Lexeme::Word("extern"),
        Lexeme::Word("move"),
        Lexeme::Word("unsafe"),
    ];
    const ITEMS: [Lexeme<'static>; 6] = [
        Lexeme::Word("enum"),
        Lexeme::Word("fn"),
        Lexeme::Word("impl"),
        Lexeme::Word("mod"),
        Lexeme::Word("struct"),
        Lexeme::Word("trait"),
    ];
    const UNION: Lexeme<'static> = Lexeme::Word("union");
    const MACRO_MARK: Lexeme<'static> = Lexeme::Symbol('!');
    const BLOCK_START: Lexeme<'static> = Lexeme::Symbol('{');
    const PATH_MARKS: [Lexeme<'static>; 2] = [Lexeme::Symbol(':'), Lexeme::Symbol('#')];

    pub fn before(self, lexeme: Lexeme<'_>, trail: &LexemeTrail<'_>) -> Self {
        match self {
            Self::Fresh => Self::beginning_with(lexeme),
            Self::Prefix => Self::after_a_prefix(lexeme, trail),
            Self::Qualifier => Self::after_a_qualifier(lexeme),
            Self::MacroPath => Self::along_a_path(lexeme, trail),
            Self::MacroMark => Self::after_a_macro_mark(lexeme),
            Self::Block | Self::Item | Self::Other => self,
        }
    }

    fn after_a_prefix(lexeme: Lexeme<'_>, trail: &LexemeTrail<'_>) -> Self {
        let has_ended = Self::PREFIX_ENDS.iter().any(|end| trail.follows(*end));
        match lexeme {
            Lexeme::Symbol(symbol) if !has_ended && Self::PREFIX_MARKS.contains(symbol) => {
                Self::Prefix
            }
            _ => Self::beginning_with(lexeme),
        }
    }

    fn after_a_qualifier(lexeme: Lexeme<'_>) -> Self {
        match lexeme {
            Lexeme::Text => Self::Qualifier,
            _ => Self::beginning_with(lexeme),
        }
    }

    fn beginning_with(lexeme: Lexeme<'_>) -> Self {
        if Self::PREFIXES.contains(&lexeme) {
            Self::Prefix
        } else if Self::QUALIFIERS.contains(&lexeme) {
            Self::Qualifier
        } else if Self::ITEMS.contains(&lexeme) {
            Self::Item
        } else if lexeme.starts_a_block_expression() {
            Self::Block
        } else {
            Self::in_a_path(lexeme)
        }
    }

    fn along_a_path(lexeme: Lexeme<'_>, trail: &LexemeTrail<'_>) -> Self {
        match lexeme {
            Self::MACRO_MARK => Self::MacroMark,
            _ if trail.follows(Self::UNION) && lexeme.is_a_name() => Self::Item,
            _ => Self::in_a_path(lexeme),
        }
    }

    fn in_a_path(lexeme: Lexeme<'_>) -> Self {
        if lexeme.is_a_name() || Self::PATH_MARKS.contains(&lexeme) {
            Self::MacroPath
        } else {
            Self::Other
        }
    }

    fn after_a_macro_mark(lexeme: Lexeme<'_>) -> Self {
        match lexeme {
            Self::BLOCK_START => Self::Block,
            _ if lexeme.is_a_name() => Self::MacroMark,
            _ => Self::Other,
        }
    }

    pub fn has_a_block(self) -> bool {
        matches!(self, Self::Block | Self::Item)
    }
}

#[cfg(test)]
mod tests {
    use crate::core::owners_fixture::OwnersFixture;

    struct StatementFixture;

    impl StatementFixture {
        const ENDING_IN_A_BLOCK: [&'static str; 44] = [
            "if a { }",
            "if a { } else { }",
            "if a { } else if b { } else { }",
            "if let Row { step } = a { }",
            "if { a } { }",
            "match a { _ => { } }",
            "match { a } { _ => b, }",
            "loop { break; }",
            "while a { }",
            "while { a } { }",
            "while let Some(b) = a { }",
            "for b in a { }",
            "for Row { step } in a { }",
            "{ }",
            "unsafe { }",
            "const { }",
            "'a: { }",
            "'a: loop { break 'a; }",
            "#[allow(unused)] { }",
            "#[allow(unused)] #[cold] fn b() { }",
            "#![allow(unused)] if a { }",
            "line! { }",
            "std::line! { }",
            "r#line! { }",
            "macro_rules! b { () => { }; }",
            "fn b() { }",
            "fn b<C: Into<[u8; { 3 }]>, D>() -> E<{ 3 }> { }",
            "const fn b() { }",
            "async fn b() { }",
            "unsafe extern \"C\" fn b() { }",
            "pub fn b() { }",
            "pub(crate) fn b() { }",
            "struct B { c: u8 }",
            "struct B<const C: usize = { 3 }> { }",
            "enum B { C }",
            "union B { c: u8 }",
            "trait B { }",
            "impl B { }",
            "impl A<{ 3 }> for B<{ 3 }> { }",
            "impl A for B { }",
            "unsafe impl A for B { }",
            "mod b { }",
            "extern \"C\" { }",
            "a = 1; if b { }",
        ];

        const ENDING_AN_OPERAND: [&'static str; 27] = [
            "let y = match i { _ => a }",
            "let y = if a { true } else { false }",
            "let y = unsafe { a }",
            "const Y: u8 = { 1 }",
            "static Y: u8 = { 1 }",
            "t += { i }",
            "t = Row { a }",
            "Row { a }",
            "Row { a: if b { c } else { d } }",
            "return { i }",
            "(if a { true } else { false })",
            "f(if a { true } else { false }",
            "[a; if b { 1 } else { 2 }",
            "f({ a }",
            "vec![{ a }",
            "vec! { match i { _ => a }",
            "vec! { a; if b { 1 } else { 2 }",
            "let y = vec! { a }",
            "if a { b }.c()",
            "if a { b } else { c }.d",
            "match a { _ => b }? + { c }",
            "line! { }.max(a)",
            "a = { b }; c = { d }",
            "if { a }",
            "match { a }",
            "union.a + { b }",
            "a != { b }",
        ];

        fn literal(text: &str) -> String {
            text.replace('{', "{{").replace('}', "}}")
        }

        fn with_owner_in_the_closure(statements: &str, closure: &str) {
            let statements = Self::literal(statements);
            for (body, owned) in [
                ("n + {0}", "{{ let owner; n + {0} }}"),
                ("{{ n + {0} }}", "{{ let owner; n + {0} }}"),
            ] {
                assert_eq!(
                    OwnersFixture::with_owner(&format!(
                        "loop {{{{ {statements} {closure} {body}}}}}"
                    )),
                    format!("loop {{{{ {statements} {closure} {owned}}}}}")
                );
            }
        }
    }

    #[test]
    fn a_bar_after_a_statement_that_ends_in_a_block_begins_a_closure() {
        for statement in StatementFixture::ENDING_IN_A_BLOCK {
            for closure in ["|n|", "||", "move |n|", "|n: A<u8, u8>|"] {
                StatementFixture::with_owner_in_the_closure(statement, closure);
            }
        }
    }

    #[test]
    fn a_bar_after_several_statements_begins_a_closure() {
        for statement in StatementFixture::ENDING_IN_A_BLOCK {
            StatementFixture::with_owner_in_the_closure(&format!("{statement} {statement}"), "|n|");
            StatementFixture::with_owner_in_the_closure(&format!("{statement} fn z() {{ }}"), "||");
        }
    }

    #[test]
    fn a_bar_after_a_block_that_ends_an_operand_joins_operands() {
        for operand in StatementFixture::ENDING_AN_OPERAND {
            let operand = StatementFixture::literal(operand);
            for bar in ["|", "||"] {
                let text = |owner: &str| format!("loop {{{{{owner} {operand} {bar} b {bar} {{0}}");
                assert_eq!(OwnersFixture::with_owner(&text("")), text(" let owner;"));
            }
        }
    }

    #[test]
    fn a_qualified_path_after_a_statement_keeps_a_closure_open() {
        assert_eq!(
            OwnersFixture::with_owner("loop {{ if a {{ }} <A as B<|n| n, u8>>::c(|n| n + {0}) }}"),
            "loop {{ if a {{ }} <A as B<|n| n, u8>>::c(|n| {{ let owner; n + {0} }}) }}"
        );
    }

    #[test]
    fn a_placeholder_can_name_an_item() {
        for item in ["struct {!name}", "union {!name}", "macro_rules! {!name}"] {
            assert_eq!(
                OwnersFixture::with_owner(&format!("loop {{{{ {item} {{{{ }}}} |n| n + {{0}}}}}}")),
                format!("loop {{{{ {item} {{{{ }}}} |n| {{{{ let owner; n + {{0}} }}}}}}}}")
            );
        }
    }
}
