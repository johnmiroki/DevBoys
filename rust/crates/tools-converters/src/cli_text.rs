use crate::message::Message;

/// Prints a command result: the text on standard output, or the English error on standard error with exit code -1.
pub fn print(result: Result<String, Message>, strings: &[(&str, &str)]) -> anyhow::Result<i32> {
    match result {
        Ok(text) => {
            println!("{text}");
            Ok(0)
        }
        Err(error) => {
            eprintln!("{}", error.to_english(strings));
            Ok(-1)
        }
    }
}
