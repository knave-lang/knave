use expansion_prototype::{BodyItem, Diagnostic, Expander, Expr, Form, MacroCode, SourceMap};

struct Program;

impl Program {
    fn call(name: &str) -> Form {
        Form::list(vec![Form::symbol(name)])
    }

    fn def(name: &str, value: Form) -> Form {
        Form::list(vec![Form::symbol("def"), Form::symbol(name), value])
    }

    fn sources(modules: Vec<(&str, Vec<Form>)>) -> SourceMap {
        let mut sources = SourceMap::default();
        for (module, forms) in modules {
            sources.add(module, forms);
        }
        sources
    }

    fn expand(
        sources: &mut SourceMap,
        macros: Vec<(&str, MacroCode)>,
    ) -> Result<Vec<(String, Expr)>, Vec<Diagnostic>> {
        let expander = macros
            .into_iter()
            .fold(Expander::new(sources), |expander, (name, code)| {
                expander.with_macro(name, code)
            });
        expander.expand("main").map(|program| program.definitions)
    }
}

#[test]
fn a_macro_expands_a_call_to_another_macro_through_the_host() {
    let mut sources = Program::sources(vec![(
        "main",
        vec![Program::def("x", Program::call("twice"))],
    )]);
    let macros = vec![
        ("twice", MacroCode::ExpandCall(Program::call("once"))),
        ("once", MacroCode::Return(Form::Number(42))),
    ];
    let definitions = Program::expand(&mut sources, macros).unwrap();
    assert_eq!(definitions, vec![("x".to_string(), Expr::Number(42))]);
}

#[test]
fn a_global_read_runs_the_interpreter_again() {
    let mut sources = Program::sources(vec![(
        "main",
        vec![Program::def("y", Program::call("reads"))],
    )]);
    let macros = vec![
        ("reads", MacroCode::GlobalValue("seven".to_string())),
        ("seven", MacroCode::Return(Form::Number(7))),
    ];
    let definitions = Program::expand(&mut sources, macros).unwrap();
    assert_eq!(definitions, vec![("y".to_string(), Expr::Number(7))]);
}

#[test]
fn a_macro_requires_a_module_whose_body_lowers_expressions() {
    let library = Program::def(
        "z",
        Form::list(vec![
            Form::symbol("if"),
            Form::Number(1),
            Form::Number(2),
            Form::Number(3),
        ]),
    );
    let mut sources = Program::sources(vec![
        ("main", vec![Program::def("w", Program::call("needs"))]),
        ("library", vec![library]),
    ]);
    let macros = vec![(
        "needs",
        MacroCode::RequireModule("library".to_string(), Form::Number(1)),
    )];
    let definitions = Program::expand(&mut sources, macros).unwrap();
    let names: Vec<&str> = definitions.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, vec!["z", "w"]);
}

#[test]
fn a_temporary_handler_reaches_an_unmoved_method_that_recurses_into_moved_forms() {
    let written_type = Form::list(vec![Form::symbol("where"), Program::call("twice")]);
    let value = Form::list(vec![Form::symbol("the"), written_type]);
    let mut sources = Program::sources(vec![("main", vec![Program::def("t", value)])]);
    let macros = vec![
        ("twice", MacroCode::ExpandCall(Program::call("once"))),
        ("once", MacroCode::Return(Form::Number(5))),
    ];
    let definitions = Program::expand(&mut sources, macros).unwrap();
    assert_eq!(definitions, vec![("t".to_string(), Expr::Number(5))]);
}

#[test]
fn a_do_form_places_its_locals_in_a_body() {
    let local = Form::list(vec![
        Form::symbol("local"),
        Form::symbol("a"),
        Form::Number(1),
    ]);
    let block = Form::list(vec![Form::symbol("do"), local, Form::symbol("a")]);
    let mut sources = Program::sources(vec![("main", vec![Program::def("v", block)])]);
    let definitions = Program::expand(&mut sources, vec![]).unwrap();
    let items = vec![
        BodyItem::Let("a".to_string(), Expr::Number(1)),
        BodyItem::Expr(Expr::Global("a".to_string())),
    ];
    assert_eq!(definitions, vec![("v".to_string(), Expr::Block(items))]);
}

#[test]
fn a_local_outside_a_body_is_misplaced() {
    let local = Form::list(vec![
        Form::symbol("local"),
        Form::symbol("a"),
        Form::Number(1),
    ]);
    let mut sources = Program::sources(vec![("main", vec![Program::def("u", local)])]);
    let problems = Program::expand(&mut sources, vec![]).unwrap_err();
    assert_eq!(problems.len(), 1);
}

#[test]
fn an_expression_at_the_top_level_is_not_a_definition() {
    let form = Form::list(vec![
        Form::symbol("if"),
        Form::Number(1),
        Form::Number(2),
        Form::Number(3),
    ]);
    let mut sources = Program::sources(vec![("main", vec![form])]);
    let problems = Program::expand(&mut sources, vec![]).unwrap_err();
    assert!(problems[0].0.contains("is not a definition"));
}

#[test]
fn a_warning_from_macro_code_reaches_the_report_and_the_depth_is_restored() {
    let mut sources = Program::sources(vec![(
        "main",
        vec![Program::def("s", Program::call("warns"))],
    )]);
    let macros = vec![
        (
            "warns",
            MacroCode::Warn("careful".to_string(), Program::call("deep")),
        ),
        ("deep", MacroCode::ExpandCall(Program::call("deep"))),
    ];
    let problems = Program::expand(&mut sources, macros).unwrap_err();
    let texts: Vec<&str> = problems.iter().map(|problem| problem.0.as_str()).collect();
    assert_eq!(texts, vec!["careful", "deep expands too deeply"]);
}

#[test]
fn a_top_level_do_splices_its_definitions_into_the_module() {
    let spliced = Form::list(vec![
        Form::symbol("do"),
        Program::def("first", Form::Number(1)),
        Program::def("second", Form::Number(2)),
    ]);
    let mut sources = Program::sources(vec![("main", vec![spliced])]);
    let definitions = Program::expand(&mut sources, vec![]).unwrap();
    let names: Vec<&str> = definitions.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, vec!["first", "second"]);
}

#[test]
fn a_name_defined_twice_is_reported_by_the_definer_inside_its_handler() {
    let first = Program::def("twice", Form::Number(1));
    let second = Program::def("twice", Form::Number(2));
    let mut sources = Program::sources(vec![("main", vec![first, second])]);
    let problems = Program::expand(&mut sources, vec![]).unwrap_err();
    assert_eq!(problems[0].0, "twice is defined twice");
}
