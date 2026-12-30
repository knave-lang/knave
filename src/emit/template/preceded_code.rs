use super::let_statement::LetStatement;
use crate::emit::fragment::{Code, Fragment};

pub(in crate::emit) struct PrecededCode {
    statements: Vec<Fragment>,
    code: Code,
}

impl PrecededCode {
    pub fn new(statements: Vec<Fragment>, code: Code) -> Self {
        Self { statements, code }
    }

    pub fn plain(code: Code) -> Self {
        Self::new(Vec::new(), code)
    }

    pub fn has_statements(&self) -> bool {
        !self.statements.is_empty()
    }

    pub fn needs_binding(&self) -> bool {
        self.has_statements() || !self.code.is_plain_name()
    }

    pub fn bind(self, binding: &str) -> Vec<Fragment> {
        let mut fragments = self.statements;
        fragments.extend(LetStatement::new(binding, self.code).fragments());
        fragments
    }

    pub fn into_statement(self) -> Code {
        let mut fragments = self.statements;
        fragments.extend(self.code.fragments);
        Code::block(fragments)
    }

    pub fn into_body(self) -> Code {
        if self.statements.is_empty() {
            return self.code;
        }
        let mut contents = vec![Fragment::Newline];
        contents.extend(self.statements);
        contents.push(Fragment::Newline);
        contents.extend(self.code.fragments);
        Code::block(Fragment::braced(contents))
    }
}

#[cfg(test)]
mod tests {
    use super::PrecededCode;
    use crate::emit::fragment::{Code, Fragment};

    struct PrecededFixture;

    impl PrecededFixture {
        fn with_statement(code: &str) -> PrecededCode {
            let statement = Fragment::Text("let owner = make();".to_string());
            PrecededCode::new(vec![statement], Code::atom(code))
        }
    }

    #[test]
    fn a_plain_name_needs_no_binding() {
        assert!(!PrecededCode::plain(Code::atom("total")).needs_binding());
    }

    #[test]
    fn an_expression_needs_a_binding() {
        assert!(PrecededCode::plain(Code::atom("next()")).needs_binding());
    }

    #[test]
    fn a_name_with_statements_needs_a_binding() {
        assert!(PrecededFixture::with_statement("owner").needs_binding());
    }

    #[test]
    fn tells_whether_statements_precede_the_code() {
        assert!(PrecededFixture::with_statement("owner").has_statements());
        assert!(!PrecededCode::plain(Code::atom("next()")).has_statements());
    }

    #[test]
    fn binds_after_its_statements() {
        let fragments = PrecededFixture::with_statement("owner.get()").bind("value");
        assert_eq!(
            Code::text_of(&fragments),
            "let owner = make();let value = owner.get();"
        );
    }

    #[test]
    fn gives_back_its_plain_code() {
        let code = PrecededCode::plain(Code::atom("total")).into_body();
        assert_eq!(code.text(), "total");
    }
}
