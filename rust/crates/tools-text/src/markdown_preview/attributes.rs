//! Markdig's generic attributes, `{#id .class name=value}`.

#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Attributes {
    pub id: Option<String>,
    pub classes: Vec<String>,
    pub properties: Vec<(String, Option<String>)>,
}

pub(super) fn escape_html(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            c => escaped.push(c),
        }
    }
    escaped
}

impl Attributes {
    /// Markdig's `HtmlAttributes.CopyTo`: the id and properties of `other` win, classes add up.
    pub fn merge(&mut self, other: Attributes) {
        if other.id.is_some() {
            self.id = other.id;
        }
        for class in other.classes {
            if !self.classes.contains(&class) {
                self.classes.push(class);
            }
        }
        for (name, value) in other.properties {
            match self.properties.iter_mut().find(|(existing, _)| *existing == name) {
                Some(property) => property.1 = value,
                None => self.properties.push((name, value)),
            }
        }
    }

    /// The attributes as HTML, each with a leading space, in Markdig's order: id, class, the rest.
    pub fn to_html(&self) -> String {
        let mut html = String::new();
        if let Some(id) = &self.id {
            html.push_str(&format!(" id=\"{}\"", escape_html(id)));
        }
        if !self.classes.is_empty() {
            html.push_str(&format!(" class=\"{}\"", escape_html(&self.classes.join(" "))));
        }
        for (name, value) in &self.properties {
            match value {
                Some(value) => html.push_str(&format!(" {}=\"{}\"", name, escape_html(value))),
                None => html.push_str(&format!(" {name}=\"\"")),
            }
        }
        html
    }
}

impl Attributes {
    /// The attributes in Markdig's `{...}` syntax.
    pub fn to_markdown(&self) -> String {
        let mut parts = Vec::new();
        if let Some(id) = &self.id {
            parts.push(format!("#{id}"));
        }
        parts.extend(self.classes.iter().map(|class| format!(".{class}")));
        for (name, value) in &self.properties {
            match value {
                Some(value) if !value.contains('"') => parts.push(format!("{name}=\"{value}\"")),
                Some(value) => parts.push(format!("{name}='{value}'")),
                None => parts.push(name.clone()),
            }
        }
        format!("{{{}}}", parts.join(" "))
    }
}

fn is_name_start(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_' || c == ':'
}

fn is_name_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | ':' | '.' | '-')
}

/// Parses attributes at the start of `text`, returning them and the length they take.
pub(super) fn parse_attributes(text: &str) -> Option<(Attributes, usize)> {
    let mut chars = text.char_indices().peekable();
    if chars.next()?.1 != '{' {
        return None;
    }
    let mut attributes = Attributes::default();
    let mut any = false;
    loop {
        while chars.next_if(|(_, c)| c.is_whitespace()).is_some() {}
        let (i, c) = chars.next()?;
        match c {
            '}' => return any.then_some((attributes, i + 1)),
            '#' | '.' => {
                let mut value = String::new();
                while let Some((_, c)) = chars.next_if(|(_, c)| !c.is_whitespace() && *c != '}') {
                    value.push(c);
                }
                if value.is_empty() {
                    return None;
                }
                if c == '#' {
                    attributes.id = Some(value);
                } else {
                    attributes.classes.push(value);
                }
            }
            c if is_name_start(c) => {
                let mut name = c.to_string();
                while let Some((_, c)) = chars.next_if(|(_, c)| is_name_char(*c)) {
                    name.push(c);
                }
                while chars.next_if(|(_, c)| c.is_whitespace()).is_some() {}
                let value = if chars.next_if(|(_, c)| *c == '=').is_some() {
                    while chars.next_if(|(_, c)| c.is_whitespace()).is_some() {}
                    let mut value = String::new();
                    match chars.peek()?.1 {
                        quote @ ('"' | '\'') => {
                            chars.next();
                            loop {
                                let (_, c) = chars.next()?;
                                if c == quote {
                                    break;
                                }
                                value.push(c);
                            }
                        }
                        _ => {
                            while let Some((_, c)) = chars.next_if(|(_, c)| {
                                !c.is_whitespace() && !matches!(c, '"' | '\'' | '=' | '<' | '>' | '`' | '}')
                            }) {
                                value.push(c);
                            }
                            if value.is_empty() {
                                return None;
                            }
                        }
                    }
                    Some(value)
                } else {
                    None
                };
                attributes.properties.push((name, value));
            }
            _ => return None,
        }
        any = true;
    }
}

/// Splits attributes off the end of `text`, as Markdig does for fence info strings.
pub(super) fn parse_trailing_attributes(text: &str) -> (&str, Option<Attributes>) {
    if text.ends_with('}')
        && let Some(start) = text.rfind('{')
        && let Some((attributes, len)) = parse_attributes(&text[start..])
        && start + len == text.len()
    {
        return (text[..start].trim_end(), Some(attributes));
    }
    (text, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ids_classes_and_properties() {
        let (attributes, len) = parse_attributes("{#my-id .a .b data=1 title=\"x y\" flag} rest").unwrap();
        assert_eq!(len, 38);
        assert_eq!(
            attributes.to_html(),
            " id=\"my-id\" class=\"a b\" data=\"1\" title=\"x y\" flag=\"\""
        );
    }

    #[test]
    fn round_trips_through_markdown_syntax() {
        let (attributes, _) = parse_attributes("{#i .c k=\"a b\" q='say \"hi\"' flag}").unwrap();
        assert_eq!(parse_attributes(&attributes.to_markdown()).unwrap().0, attributes);
    }

    #[test]
    fn rejects_text_that_is_not_attributes() {
        assert_eq!(parse_attributes("{}"), None);
        assert_eq!(parse_attributes("{ not valid!}"), None);
        assert_eq!(parse_trailing_attributes("spoiler {#x}").0, "spoiler");
        assert_eq!(parse_trailing_attributes("a {b").1, None);
    }
}
