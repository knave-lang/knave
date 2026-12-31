use super::lending_arguments::LendingArguments;

pub(super) enum InputBorrow {
    OfTheCall,
    Of(LendingArguments),
}
