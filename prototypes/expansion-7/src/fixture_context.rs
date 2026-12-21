use crate::expression::IfForm;
use crate::requests::KernelFormKind;
use crate::requests::{ExpressionLowering, Handled};
use crate::syntax::{Diagnostic, Expr, Form};

struct NumberContext {
    lowered: usize,
}

impl Handled<NumberContext> for ExpressionLowering<'_> {
    fn handle(self, context: &mut NumberContext) -> Result<Expr, Diagnostic> {
        context.lowered += 1;
        match self.0 {
            Form::Number(number) => Ok(Expr::Number(*number)),
            other => Err(Diagnostic(format!("{other:?} is not a number"))),
        }
    }
}

#[test]
fn an_if_form_asks_only_for_its_three_branches() {
    let mut context = NumberContext { lowered: 0 };
    let form = Form::list(vec![
        Form::symbol("if"),
        Form::Number(1),
        Form::Number(2),
        Form::Number(3),
    ]);
    let lowered = IfForm::in_expression(&form, &mut context).unwrap();
    assert_eq!(
        lowered,
        Expr::If(
            Box::new(Expr::Number(1)),
            Box::new(Expr::Number(2)),
            Box::new(Expr::Number(3))
        )
    );
    assert_eq!(context.lowered, 3);
}
