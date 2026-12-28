use crate::emit::argument_list::ArgumentList;
use crate::emit::fragment::{Code, Fragment};
use crate::emit::given_local::GivenLocal;

pub(super) enum EarlyStep {
    Block(Vec<Fragment>),
    Match(Vec<(Code, Code)>),
}

impl EarlyStep {
    pub(super) fn in_its_own_block(statements: Vec<Fragment>) -> Self {
        if statements.is_empty() {
            return Self::Block(statements);
        }
        let mut block = vec![Fragment::Newline];
        block.extend(Fragment::braced(statements));
        Self::Block(block)
    }

    pub(super) fn giving(mut statements: Vec<Fragment>, locals: Vec<GivenLocal>) -> Self {
        if statements.is_empty() {
            return Self::Match(Vec::new());
        }
        let (bindings, values): (Vec<Code>, Vec<Code>) = (locals.into_iter())
            .map(|local| (local.binding, local.value))
            .unzip();
        if !values.is_empty() {
            statements.push(Fragment::Newline);
            statements.extend(Self::tuple(values).fragments);
        }
        let block = Code::block(Fragment::braced(statements));
        Self::Match(vec![(Self::tuple(bindings), block)])
    }

    pub(super) fn binds_nothing(&self) -> bool {
        matches!(self, Self::Match(bound) if bound.is_empty())
    }

    pub(super) fn joined(self, next: Self) -> Result<Self, (Self, Self)> {
        match (self, next) {
            (Self::Block(mut statements), Self::Block(later)) => {
                statements.extend(later);
                Ok(Self::Block(statements))
            }
            (Self::Match(mut bound), Self::Match(later)) => {
                bound.extend(later);
                Ok(Self::Match(bound))
            }
            apart => Err(apart),
        }
    }

    pub(super) fn before(self, call: Code) -> Code {
        match self {
            Self::Block(statements) => Self::in_a_block(statements, call),
            Self::Match(bound) => Self::in_a_match(bound, call),
        }
    }

    fn in_a_block(mut statements: Vec<Fragment>, call: Code) -> Code {
        statements.push(Fragment::Newline);
        statements.extend(call.fragments);
        Code::block(Fragment::braced(statements))
    }

    fn in_a_match(bound: Vec<(Code, Code)>, call: Code) -> Code {
        let (names, values): (Vec<Code>, Vec<Code>) = bound.into_iter().unzip();
        let mut arm = Self::tuple(names).fragments;
        arm.push(Fragment::Text(" => ".to_string()));
        arm.extend(call.fragments);
        let mut fragments = vec![Fragment::Text("match ".to_string())];
        fragments.extend(Self::tuple(values).fragments);
        fragments.push(Fragment::Text(" ".to_string()));
        fragments.extend(Fragment::braced_statement(arm));
        Code::block(fragments)
    }

    fn tuple(mut parts: Vec<Code>) -> Code {
        if parts.len() == 1 {
            return parts.remove(0).into_head();
        }
        ArgumentList::of(parts).after(Code::atom(""))
    }
}

#[cfg(test)]
mod tests {
    use super::EarlyStep;
    use crate::emit::fragment::{Code, Fragment};
    use crate::emit::given_local::GivenLocal;

    struct StepFixture;

    impl StepFixture {
        fn statement() -> Vec<Fragment> {
            vec![Fragment::Text("open();".to_string())]
        }

        fn local(name: &str) -> GivenLocal {
            GivenLocal {
                binding: Code::atom(name),
                value: Code::atom(name),
            }
        }

        fn scrutinee_and_name(locals: Vec<GivenLocal>) -> (String, String) {
            match EarlyStep::giving(Self::statement(), locals) {
                EarlyStep::Match(mut bound) => {
                    let (name, value) = bound.remove(0);
                    let words: Vec<_> = value.text().split_whitespace().map(String::from).collect();
                    (words.join(" "), name.text())
                }
                EarlyStep::Block(_) => panic!("a `match` gives the locals"),
            }
        }
    }

    #[test]
    fn no_statements_bind_nothing() {
        assert!(EarlyStep::giving(Vec::new(), Vec::new()).binds_nothing());
        assert!(!EarlyStep::giving(StepFixture::statement(), Vec::new()).binds_nothing());
    }

    #[test]
    fn statements_give_each_local_that_the_function_uses() {
        let one = StepFixture::scrutinee_and_name(vec![StepFixture::local("r")]);
        assert_eq!(one, ("{open(); r }".to_string(), "r".to_string()));
        let none = StepFixture::scrutinee_and_name(Vec::new());
        assert_eq!(none, ("{open(); }".to_string(), "()".to_string()));
    }
}
