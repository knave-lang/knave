use knave_expand::mangle::NameMangler;

use crate::emit::emitted_code::EmittedCode;

pub struct ModuleName;

impl ModuleName {
    pub fn of(segment: &str) -> String {
        let name = NameMangler::value(segment);
        if name == EmittedCode::RUNTIME_MODULE {
            format!("{name}_")
        } else {
            name
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ModuleName;

    #[test]
    fn a_module_keeps_its_name_unless_the_runtime_has_it() {
        assert_eq!(ModuleName::of("first-shapes"), "first_shapes");
        assert_eq!(ModuleName::of("rt"), "rt_");
    }
}
