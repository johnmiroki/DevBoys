use devtoys_api::{Icon, ToolEntry, ToolInfo, ToolResult, call, unknown_operation};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::message::Message;

pub const ENTRY: ToolEntry = ToolEntry {
    info: ToolInfo {
        id: "ChmodCalculator",
        group: crate::GROUP.id,
        icon: Icon::fluent('\u{F6C5}'),
        strings: "ChmodCalculator",
        accepted_data_types: &[],
    },
    invoke,
};

const ENGLISH: &[(&str, &str)] = &[
    (
        "InvalidMode",
        "Enter an octal mode such as 755, a permission string such as rwxr-xr-x, or a symbolic mode such as u=rwx,g=rx,o=",
    ),
    ("InvalidBaseMode", "The starting mode must be an octal mode such as 644"),
];

const SETUID: u32 = 0o4000;
const SETGID: u32 = 0o2000;
const STICKY: u32 = 0o1000;
const ALL_BITS: u32 = 0o7777;
const CLASSES: [(char, u32); 3] = [('u', SETUID | 0o700), ('g', SETGID | 0o070), ('o', STICKY | 0o007)];

fn invoke(op: &str, payload: Value) -> ToolResult<Value> {
    match op {
        "convert" => call(payload, |r: ConvertRequest| Ok(convert(&r.input, &r.base))),
        _ => unknown_operation(op),
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ConvertRequest {
    input: String,
    #[serde(default)]
    base: String,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Permissions {
    pub mode: u32,
    pub octal: String,
    pub permissions: String,
    pub listing: String,
    pub symbolic: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ConvertResponse {
    permissions: Option<Permissions>,
    error: Option<Message>,
}

fn convert(input: &str, base: &str) -> ConvertResponse {
    match calculate(input, base) {
        Ok(permissions) => ConvertResponse {
            permissions: Some(permissions),
            error: None,
        },
        Err(error) => ConvertResponse {
            permissions: None,
            error: Some(error),
        },
    }
}

/// Reads `input` as an octal mode, a permission string or a symbolic mode applied to the octal `base` mode.
pub fn calculate(input: &str, base: &str) -> Result<Permissions, Message> {
    let base = if base.trim().is_empty() {
        0
    } else {
        parse_octal(base.trim()).ok_or_else(|| Message::key("InvalidBaseMode"))?
    };
    let text = input.trim();
    parse_octal(text)
        .or_else(|| parse_permission_string(text))
        .or_else(|| apply_symbolic(text, base))
        .map(describe)
        .ok_or_else(|| Message::key("InvalidMode"))
}

pub fn describe(mode: u32) -> Permissions {
    let permissions = permission_string(mode);
    Permissions {
        mode,
        octal: format!("{mode:04o}"),
        listing: format!("-{permissions}"),
        permissions,
        symbolic: symbolic(mode),
    }
}

fn parse_octal(text: &str) -> Option<u32> {
    let digits = text.strip_prefix("0o").unwrap_or(text);
    if digits.is_empty() || !digits.bytes().all(|b| (b'0'..=b'7').contains(&b)) {
        return None;
    }
    u32::from_str_radix(digits, 8).ok().filter(|mode| *mode <= ALL_BITS)
}

fn parse_permission_string(text: &str) -> Option<u32> {
    let chars: Vec<char> = text.chars().collect();
    let triplets = match chars.len() {
        9 => &chars[..],
        10 if "-dlcbps".contains(chars[0]) => &chars[1..],
        _ => return None,
    };
    let mut mode = 0;
    for (index, triplet) in triplets.chunks(3).enumerate() {
        let shift = 6 - 3 * index as u32;
        let special = CLASSES[index].1 & !ALL_PERMISSIONS;
        let special_letter = if index == 2 { 't' } else { 's' };
        mode |= match triplet[0] {
            'r' => 0o4 << shift,
            '-' => 0,
            _ => return None,
        };
        mode |= match triplet[1] {
            'w' => 0o2 << shift,
            '-' => 0,
            _ => return None,
        };
        mode |= match triplet[2] {
            'x' => 0o1 << shift,
            '-' => 0,
            c if c == special_letter => (0o1 << shift) | special,
            c if c == special_letter.to_ascii_uppercase() => special,
            _ => return None,
        };
    }
    Some(mode)
}

const ALL_PERMISSIONS: u32 = 0o777;

/// Applies symbolic modes with GNU coreutils' documented rules, for a regular file with a umask of 0.
fn apply_symbolic(text: &str, base: u32) -> Option<u32> {
    let mut mode = base;
    for clause in text.split(',') {
        let bytes = clause.as_bytes();
        let mut i = 0;
        let mut affected = 0;
        while let Some(&who) = bytes.get(i) {
            affected |= match who {
                b'u' => CLASSES[0].1,
                b'g' => CLASSES[1].1,
                b'o' => CLASSES[2].1,
                b'a' => ALL_BITS,
                _ => break,
            };
            i += 1;
        }
        if i == bytes.len() {
            return None;
        }
        while let Some(&op) = bytes.get(i) {
            if !matches!(op, b'+' | b'-' | b'=') {
                return None;
            }
            i += 1;
            let mut value = 0;
            let mut copy = false;
            let mut execute_if_any = false;
            if let Some(source) = bytes.get(i).and_then(|b| CLASSES.iter().find(|(c, _)| *c as u8 == *b)) {
                value = source.1 & ALL_PERMISSIONS;
                copy = true;
                i += 1;
            } else {
                while let Some(&permission) = bytes.get(i) {
                    match permission {
                        b'r' => value |= 0o444,
                        b'w' => value |= 0o222,
                        b'x' => value |= 0o111,
                        b'X' => execute_if_any = true,
                        b's' => value |= SETUID | SETGID,
                        b't' => value |= STICKY,
                        _ => break,
                    }
                    i += 1;
                }
            }
            if copy {
                value &= mode;
                for bit in [0o444, 0o222, 0o111] {
                    if value & bit != 0 {
                        value |= bit;
                    }
                }
            }
            if execute_if_any && mode & 0o111 != 0 {
                value |= 0o111;
            }
            let affected = if affected == 0 { ALL_BITS } else { affected };
            value &= affected;
            mode = match op {
                b'=' => (mode & !affected) | value,
                b'+' => mode | value,
                _ => mode & !value,
            };
        }
    }
    Some(mode & ALL_BITS)
}

fn permission_string(mode: u32) -> String {
    let mut text = String::with_capacity(9);
    for (index, (_, class_bits)) in CLASSES.iter().enumerate() {
        let shift = 6 - 3 * index as u32;
        let special = mode & class_bits & !ALL_PERMISSIONS != 0;
        let execute = mode & (0o1 << shift) != 0;
        let special_letter = if index == 2 { 't' } else { 's' };
        text.push(if mode & (0o4 << shift) != 0 { 'r' } else { '-' });
        text.push(if mode & (0o2 << shift) != 0 { 'w' } else { '-' });
        text.push(match (special, execute) {
            (true, true) => special_letter,
            (true, false) => special_letter.to_ascii_uppercase(),
            (false, true) => 'x',
            (false, false) => '-',
        });
    }
    text
}

fn symbolic(mode: u32) -> String {
    CLASSES
        .iter()
        .enumerate()
        .map(|(index, (who, class_bits))| {
            let shift = 6 - 3 * index as u32;
            let mut clause = format!("{who}=");
            for (bit, letter) in [(0o4, 'r'), (0o2, 'w'), (0o1, 'x')] {
                if mode & (bit << shift) != 0 {
                    clause.push(letter);
                }
            }
            if mode & class_bits & !ALL_PERMISSIONS != 0 {
                clause.push(if index == 2 { 't' } else { 's' });
            }
            clause
        })
        .collect::<Vec<_>>()
        .join(",")
}

/// Convert a Unix file mode between octal, permission string and symbolic forms.
#[derive(Debug, Clone, clap::Args)]
pub struct Args {
    /// Mode to convert: octal (755), permission string (rwxr-xr-x) or symbolic (u=rwx,g=rx,o=).
    #[arg(short, long, allow_hyphen_values = true)]
    input: String,
    /// Octal mode that a symbolic mode with + or - starts from.
    #[arg(short, long, default_value = "")]
    base: String,
}

fn render(args: &Args) -> Result<String, Message> {
    let permissions = calculate(&args.input, &args.base)?;
    Ok(format!(
        "{}\n{}\n{}",
        permissions.octal, permissions.listing, permissions.symbolic
    ))
}

pub fn run(args: Args) -> anyhow::Result<i32> {
    crate::cli_text::print(render(&args), ENGLISH)
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::*;

    fn mode(input: &str) -> u32 {
        calculate(input, "").unwrap().mode
    }

    /// Expected strings from Python 3.13 `stat.filemode(stat.S_IFREG | mode)`.
    #[test]
    fn permission_strings_match_python_filemode() {
        for (mode, expected) in [
            (0o755, "-rwxr-xr-x"),
            (0o644, "-rw-r--r--"),
            (0o000, "----------"),
            (0o4755, "-rwsr-xr-x"),
            (0o4644, "-rwSr--r--"),
            (0o2755, "-rwxr-sr-x"),
            (0o2745, "-rwxr-Sr-x"),
            (0o1777, "-rwxrwxrwt"),
            (0o1776, "-rwxrwxrwT"),
            (0o7777, "-rwsrwsrwt"),
            (0o7000, "---S--S--T"),
        ] {
            let permissions = describe(mode);
            assert_eq!(permissions.listing, expected, "{mode:o}");
            assert_eq!(parse_permission_string(expected), Some(mode), "{expected}");
            assert_eq!(parse_permission_string(&expected[1..]), Some(mode), "{expected}");
        }
    }

    /// Expected modes from macOS `chmod <symbolic> f && stat -f %Mp%Lp f` on a regular file set to the base mode first.
    #[test]
    fn symbolic_modes_match_chmod() {
        for (symbolic, base, expected) in [
            ("u=rwx,g=rx,o=", 0, 0o750),
            ("u=rwx,g=rx,o=rx", 0, 0o755),
            ("a=r", 0, 0o444),
            ("ugo=rw", 0, 0o666),
            ("u=rw,go=r", 0, 0o644),
            ("u=rwx,g=u,o=", 0, 0o770),
            ("u=rwx,g=u-w,o=g", 0, 0o755),
            ("u=rw,a+X", 0, 0o600),
            ("a=rwx,u+t", 0, 0o777),
            ("a=rx,o+s", 0, 0o555),
            ("go-w", 0o777, 0o755),
            ("o-rwx", 0o755, 0o750),
            ("u+x,g-r", 0o644, 0o704),
            ("g=", 0o2775, 0o705),
            ("u-s", 0o4755, 0o755),
            ("a+rw,o-w+x", 0o0, 0o665),
        ] {
            assert_eq!(
                calculate(symbolic, &format!("{base:o}")).map(|p| p.mode),
                Ok(expected),
                "{symbolic} from {base:o}"
            );
        }
    }

    /// Cases where BSD chmod differs from GNU coreutils: GNU's `mode_adjust` (gnulib lib/modechange.c) tests `X`
    /// against the mode built so far and lets `o` select the sticky bit, which BSD ignores for `o+t`; macOS also
    /// silently drops setgid for a group the caller is not in.
    #[test]
    fn symbolic_modes_follow_gnu_coreutils() {
        for (symbolic, base, expected) in [
            ("u=rwx,go+X", 0, 0o711),
            ("u=rwxs,g=rxs,o=rx", 0, 0o6755),
            ("a=rwx,o+t", 0, 0o1777),
            ("u=u", 0o4755, 0o755),
            ("g=u", 0o4755, 0o4775),
        ] {
            assert_eq!(
                calculate(symbolic, &format!("{base:o}")).map(|p| p.mode),
                Ok(expected),
                "{symbolic} from {base:o}"
            );
        }
    }

    #[test]
    fn symbolic_output_round_trips_through_chmod_grammar() {
        for mode in 0..=ALL_BITS {
            assert_eq!(apply_symbolic(&symbolic(mode), 0), Some(mode), "{mode:o}");
        }
        assert_eq!(symbolic(0o6755), "u=rwxs,g=rxs,o=rx");
        assert_eq!(symbolic(0o1750), "u=rwx,g=rx,o=t");
    }

    #[test]
    fn reads_octal_modes_like_chmod() {
        assert_eq!(mode("755"), 0o755);
        assert_eq!(mode("0755"), 0o755);
        assert_eq!(mode("4755"), 0o4755);
        assert_eq!(mode("7"), 0o007);
        assert_eq!(describe(0o7).octal, "0007");
        assert!(calculate("17777", "").is_err());
        assert!(calculate("758", "").is_err());
    }

    #[test]
    fn rejects_invalid_modes() {
        for text in ["", "u", "u=rwx,", "u=rwxq", "u=gx", "rwxr-xr-", "z=r", "rwxr-xr-q"] {
            assert_eq!(calculate(text, ""), Err(Message::key("InvalidMode")), "{text}");
        }
        assert_eq!(calculate("u+x", "9"), Err(Message::key("InvalidBaseMode")));
    }

    #[derive(Parser)]
    struct Cli {
        #[command(flatten)]
        args: Args,
    }

    #[test]
    fn cli_prints_every_form() {
        let args = Cli::try_parse_from(["chmod", "-i", "go-w", "--base", "777"])
            .unwrap()
            .args;
        assert_eq!(render(&args).unwrap(), "0755\n-rwxr-xr-x\nu=rwx,g=rx,o=rx");
    }
}
