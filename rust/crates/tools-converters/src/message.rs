use serde::Serialize;

/// A user-facing message. `Key` names a string of the tool's i18n namespace, formatted with `args`
/// (each translated the same way); `Text` is passed through as is, for example a parser error.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Message {
    Key {
        key: &'static str,
        #[serde(skip_serializing_if = "Vec::is_empty")]
        args: Vec<Message>,
    },
    Text {
        text: String,
    },
}

impl Message {
    pub fn key(key: &'static str) -> Self {
        Message::Key { key, args: Vec::new() }
    }

    pub fn key_with(key: &'static str, args: Vec<Message>) -> Self {
        Message::Key { key, args }
    }

    pub fn text(text: impl Into<String>) -> Self {
        Message::Text { text: text.into() }
    }

    /// Renders the message for the command line, which has no UI to translate keys.
    pub fn to_english(&self, strings: &[(&str, &str)]) -> String {
        match self {
            Message::Text { text } => text.clone(),
            Message::Key { key, args } => {
                let template = strings
                    .iter()
                    .find(|(k, _)| k == key)
                    .map_or(*key, |(_, english)| *english);
                args.iter().enumerate().fold(template.to_owned(), |text, (i, arg)| {
                    text.replace(&format!("{{{i}}}"), &arg.to_english(strings))
                })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_english_with_nested_keys() {
        let strings = [
            ("ValueInvalid", "The current {0} value isn't valid"),
            ("Octal", "Octal"),
        ];
        let message = Message::key_with("ValueInvalid", vec![Message::key("Octal")]);
        assert_eq!(message.to_english(&strings), "The current Octal value isn't valid");
        assert_eq!(
            serde_json::to_value(&message).unwrap(),
            serde_json::json!({"kind": "key", "key": "ValueInvalid", "args": [{"kind": "key", "key": "Octal"}]})
        );
    }
}
