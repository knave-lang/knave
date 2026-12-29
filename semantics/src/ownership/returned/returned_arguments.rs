use super::returned_argument::ReturnedArgument;
use super::returned_callback::ReturnedCallback;

pub struct ReturnedArguments<'p> {
    pub arguments: Vec<ReturnedArgument<'p>>,
    pub callbacks: Vec<ReturnedCallback<'p>>,
}
