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
