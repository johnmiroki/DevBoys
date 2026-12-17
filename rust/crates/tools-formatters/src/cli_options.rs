use devtoys_api::Indentation;

/// Parses an `--indentation` value the way the original CLI parses enums: by variant name,
/// case-insensitively (`TwoSpaces`, `fourspaces`), also accepting the kebab-case spelling.
pub fn parse_indentation(value: &str) -> Result<Indentation, String> {
    let name: String = value
        .chars()
        .filter(|c| *c != '-' && *c != '_')
        .flat_map(char::to_lowercase)
        .collect();
    match name.as_str() {
        "twospaces" => Ok(Indentation::TwoSpaces),
        "fourspaces" => Ok(Indentation::FourSpaces),
        "onetab" => Ok(Indentation::OneTab),
        "minified" => Ok(Indentation::Minified),
        _ => Err(format!(
            "'{value}' is not one of TwoSpaces, FourSpaces, OneTab, Minified"
        )),
    }
}

/// The indentation names as a closed list, so `--help` and the MCP schema show them as choices.
pub fn indentation_choices() -> impl clap::builder::TypedValueParser<Value = Indentation> {
    use clap::builder::TypedValueParser;

    clap::builder::PossibleValuesParser::new(["TwoSpaces", "FourSpaces", "OneTab", "Minified"])
        .map(|value: String| parse_indentation(&value).expect("the parser only lets listed names through"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_dotnet_and_kebab_names() {
        assert_eq!(parse_indentation("TwoSpaces"), Ok(Indentation::TwoSpaces));
        assert_eq!(parse_indentation("fourspaces"), Ok(Indentation::FourSpaces));
        assert_eq!(parse_indentation("one-tab"), Ok(Indentation::OneTab));
        assert_eq!(parse_indentation("Minified"), Ok(Indentation::Minified));
        assert!(parse_indentation("three").is_err());
    }
}
