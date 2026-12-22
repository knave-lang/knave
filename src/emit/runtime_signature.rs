use super::identifier::Identifier;

pub(super) struct RuntimeSignature<'s> {
    type_parameters: Vec<&'s str>,
    result: &'s str,
}

impl<'s> RuntimeSignature<'s> {
    const LIFETIME_MARK: char = '\'';
    const BODY_STARTS: [char; 2] = ['{', ';'];
    const IMPLEMENTING_TYPE: &'static str = "Self";

    pub(super) fn of(function: &str, source: &'s str) -> Option<Self> {
        let declaration = Self::after_name(function, source)?;
        let (generics, parameters) = declaration.split_at(Self::parameters_start(declaration)?);
        let (result, _) = Self::after_parameters(parameters)?.split_once(Self::BODY_STARTS)?;
        Some(Self {
            type_parameters: Self::type_parameters_in(generics),
            result,
        })
    }

    fn after_name(function: &str, source: &'s str) -> Option<&'s str> {
        let declared = format!("fn {function}");
        source
            .match_indices(&declared)
            .map(|(start, name)| &source[start + name.len()..])
            .find(|rest| rest.starts_with(['(', '<']))
    }

    fn parameters_start(declaration: &str) -> Option<usize> {
        if declaration.starts_with('(') {
            return Some(0);
        }
        declaration.find(">(").map(|end| end + 1)
    }

    fn after_parameters(parameters: &'s str) -> Option<&'s str> {
        let mut depth = 0_usize;
        let end = parameters.find(|character| {
            match character {
                '(' => depth += 1,
                ')' => depth -= 1,
                _ => {}
            }
            depth == 0
        })?;
        Some(&parameters[end + 1..])
    }

    fn type_parameters_in(generics: &'s str) -> Vec<&'s str> {
        generics
            .trim_start_matches('<')
            .split(',')
            .map(str::trim_start)
            .filter(|parameter| !parameter.starts_with(Self::LIFETIME_MARK))
            .map(|parameter| &parameter[..Identifier::leading_length(parameter.as_bytes())])
            .collect()
    }

    pub(super) fn is_result_fixed_by(&self, type_arguments: &[&str]) -> bool {
        !self.result_names(Self::IMPLEMENTING_TYPE)
            && self
                .type_parameters
                .iter()
                .enumerate()
                .filter(|(_, parameter)| self.result_names(parameter))
                .all(|(position, _)| self.is_written(position, type_arguments))
    }

    fn result_names(&self, name: &str) -> bool {
        Identifier::all_in(self.result).any(|identifier| identifier == name)
    }

    fn is_written(&self, position: usize, type_arguments: &[&str]) -> bool {
        type_arguments.len() == self.type_parameters.len()
            && Identifier::all_in(type_arguments[position]).all(|identifier| identifier != "_")
    }
}

#[cfg(test)]
mod tests {
    use super::RuntimeSignature;

    struct SignatureFixture;

    impl SignatureFixture {
        const SOURCE: &'static str = "\
fn call_all(run: impl Fn(&str) -> bool) {}
pub fn call<To: Integer, From>(value: From) -> To {}
pub fn check<A>(left: A, equal: impl Fn(&A) -> bool) -> bool {}
pub fn list<'a, T>(items: &'a [T]) -> Vec<T> {}
trait Opened {
    fn open(&self) -> Self;
    fn read(&self) -> Result<String>;
}
";

        fn is_fixed(function: &str, type_arguments: &[&str]) -> bool {
            RuntimeSignature::of(function, Self::SOURCE)
                .expect("the source declares the function")
                .is_result_fixed_by(type_arguments)
        }
    }

    #[test]
    fn a_result_without_a_type_parameter_is_fixed() {
        assert!(SignatureFixture::is_fixed("read", &[]));
        assert!(SignatureFixture::is_fixed("check", &[]));
        assert!(SignatureFixture::is_fixed("call_all", &[]));
    }

    #[test]
    fn a_result_that_names_a_type_parameter_is_not_fixed() {
        assert!(!SignatureFixture::is_fixed("call", &[]));
        assert!(!SignatureFixture::is_fixed("list", &[]));
    }

    #[test]
    fn a_result_that_names_the_implementing_type_is_not_fixed() {
        assert!(!SignatureFixture::is_fixed("open", &[]));
    }

    #[test]
    fn a_written_type_argument_fixes_the_result_that_names_it() {
        assert!(SignatureFixture::is_fixed("call", &["i64", "_"]));
        assert!(SignatureFixture::is_fixed("list", &["i64"]));
    }

    #[test]
    fn an_inferred_type_argument_does_not_fix_the_result() {
        assert!(!SignatureFixture::is_fixed("call", &["_", "usize"]));
        assert!(!SignatureFixture::is_fixed("call", &["Vec<_>", "usize"]));
    }

    #[test]
    fn type_arguments_of_another_count_do_not_fix_the_result() {
        assert!(!SignatureFixture::is_fixed(
            "call",
            &["Map<u8", " u8>", "_"]
        ));
    }

    #[test]
    fn a_function_that_the_source_does_not_declare_has_no_signature() {
        assert!(RuntimeSignature::of("cal", SignatureFixture::SOURCE).is_none());
    }
}
