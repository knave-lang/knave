use super::plan::{CalleeDefinitions, EmitPlan};
use super::short_form::ShortForm;
use crate::ownership::OwnershipChecker;
use crate::typed_fixtures::TypedProgramFixture;
use crate::types::{
    DefinitionTable, InstantiationReport, TypedArgument, TypedDefinition, TypedExpr, TypedExprKind,
    TypedProgram,
};

pub struct TestProgram {
    source: &'static str,
    fixture: TypedProgramFixture,
}

impl TestProgram {
    pub fn new(source: &'static str) -> Self {
        let mut fixture = TypedProgramFixture::new(source);
        OwnershipChecker::record_regions(fixture.program_mut());
        Self { source, fixture }
    }

    pub fn checked(source: &'static str) -> Self {
        let mut fixture = TypedProgramFixture::new(source);
        OwnershipChecker::waived(fixture.program_mut(), &InstantiationReport::default());
        Self { source, fixture }
    }

    pub fn program(&self) -> &TypedProgram {
        self.fixture.program()
    }

    pub fn plan(&self) -> EmitPlan<'_> {
        let program = self.fixture.program();
        EmitPlan::build(
            program,
            &program.ownership.reach,
            DefinitionTable::of(program),
        )
        .unwrap_or_else(|_| panic!("the source defines main"))
    }

    pub fn short_form<'p>(plan: &'p EmitPlan<'p>) -> ShortForm<'p> {
        ShortForm::new(CalleeDefinitions::new(plan))
    }

    pub fn last_let_value(&self, function: &str) -> &TypedExpr {
        self.fixture.last_let_value(function)
    }

    pub fn definition(&self, name: &str) -> &TypedDefinition {
        self.fixture.definition(name)
    }

    pub fn definition_value(&self, name: &str) -> &TypedExpr {
        self.fixture.definition_value(name)
    }

    pub fn arguments(call: &TypedExpr) -> &[TypedArgument] {
        match &call.kind {
            TypedExprKind::Call(_, arguments) => arguments,
            _ => panic!("the expression is a call"),
        }
    }

    pub fn callee(call: &TypedExpr) -> &TypedExpr {
        match &call.kind {
            TypedExprKind::Call(callee, _) => callee,
            _ => panic!("the expression is a call"),
        }
    }

    pub fn text(&self, expr: &TypedExpr) -> &'static str {
        &self.source[expr.span.range()]
    }
}
