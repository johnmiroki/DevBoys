use std::sync::LazyLock;

use super::tokenizer::{Tokenizer, TokenizerConfig};
use super::{SqlLanguage, keywords};

macro_rules! config {
    ($module:ident, strings: $strings:expr, open: $open:expr, close: $close:expr, indexed: $indexed:expr, named: $named:expr, line_comments: $comments:expr, word_chars: $chars:expr $(,)?) => {
        TokenizerConfig {
            reserved: keywords::$module::RESERVED,
            reserved_top_level: keywords::$module::TOP_LEVEL,
            reserved_newline: keywords::$module::NEWLINE,
            reserved_top_level_no_indent: keywords::$module::TOP_LEVEL_NO_INDENT,
            string_types: $strings,
            open_parens: $open,
            close_parens: $close,
            indexed_placeholder_types: $indexed,
            named_placeholder_types: $named,
            line_comment_types: $comments,
            special_word_chars: $chars,
            operators: keywords::$module::OPERATORS,
        }
    };
}

const PARENS_CASE: (&[&str], &[&str]) = (&["(", "CASE"], &[")", "END"]);
const PARENS: (&[&str], &[&str]) = (&["("], &[")"]);

impl SqlLanguage {
    fn config(self) -> TokenizerConfig {
        match self {
            SqlLanguage::Sql => config!(standard,
                strings: &["\"\"", "N''", "''", "``", "[]"], open: PARENS_CASE.0, close: PARENS_CASE.1,
                indexed: &['?'], named: &['@'], line_comments: &["--"], word_chars: &["#", "@", "$"]),
            SqlLanguage::Tsql => config!(tsql,
                strings: &["\"\"", "N''", "''", "``", "[]"], open: PARENS_CASE.0, close: PARENS_CASE.1,
                indexed: &[], named: &['@'], line_comments: &["--"], word_chars: &["#", "@", "$"]),
            SqlLanguage::Spark => config!(spark,
                strings: &["\"\"", "''", "``", "{}"], open: PARENS_CASE.0, close: PARENS_CASE.1,
                indexed: &['?'], named: &['$'], line_comments: &["--"], word_chars: &[]),
            SqlLanguage::RedShift => config!(redshift,
                strings: &["\"\"", "''", "``"], open: PARENS.0, close: PARENS.1,
                indexed: &['?'], named: &['@', '#', '$'], line_comments: &["--"], word_chars: &[]),
            SqlLanguage::PostgreSql => config!(postgresql,
                strings: &["\"\"", "''", "U&''", "U&\"\"", "$$"], open: PARENS_CASE.0, close: PARENS_CASE.1,
                indexed: &['$'], named: &[':', '@'], line_comments: &["--"], word_chars: &["@", "$"]),
            SqlLanguage::PlSql => config!(plsql,
                strings: &["\"\"", "N''", "''", "``"], open: PARENS_CASE.0, close: PARENS_CASE.1,
                indexed: &['?'], named: &[':'], line_comments: &["--"], word_chars: &["_", "$", "#", ".", "@"]),
            SqlLanguage::N1ql => config!(n1ql,
                strings: &["\"\"", "''", "``"], open: &["(", "[", "{"], close: &[")", "]", "}"],
                indexed: &[], named: &['$'], line_comments: &["#", "--"], word_chars: &[]),
            SqlLanguage::MySql => config!(mysql,
                strings: &["\"\"", "''", "``"], open: PARENS_CASE.0, close: PARENS_CASE.1,
                indexed: &['?'], named: &[], line_comments: &["#", "--"], word_chars: &["#", "@", "$"]),
            SqlLanguage::MariaDb => config!(mariadb,
                strings: &["\"\"", "''", "``"], open: PARENS_CASE.0, close: PARENS_CASE.1,
                indexed: &['?'], named: &[], line_comments: &["#", "--"], word_chars: &["#", "@", "$"]),
            SqlLanguage::Db2 => config!(db2,
                strings: &["\"\"", "''", "``", "[]"], open: PARENS.0, close: PARENS.1,
                indexed: &['?'], named: &[':'], line_comments: &["--"], word_chars: &["#", "@"]),
        }
    }

    /// Tokenizers are built once per dialect because their keyword regexes are large.
    pub(super) fn tokenizer(self) -> &'static Tokenizer {
        static TOKENIZERS: [LazyLock<Tokenizer>; 10] = [
            LazyLock::new(|| Tokenizer::new(&SqlLanguage::Sql.config())),
            LazyLock::new(|| Tokenizer::new(&SqlLanguage::Tsql.config())),
            LazyLock::new(|| Tokenizer::new(&SqlLanguage::Spark.config())),
            LazyLock::new(|| Tokenizer::new(&SqlLanguage::RedShift.config())),
            LazyLock::new(|| Tokenizer::new(&SqlLanguage::PostgreSql.config())),
            LazyLock::new(|| Tokenizer::new(&SqlLanguage::PlSql.config())),
            LazyLock::new(|| Tokenizer::new(&SqlLanguage::N1ql.config())),
            LazyLock::new(|| Tokenizer::new(&SqlLanguage::MySql.config())),
            LazyLock::new(|| Tokenizer::new(&SqlLanguage::MariaDb.config())),
            LazyLock::new(|| Tokenizer::new(&SqlLanguage::Db2.config())),
        ];
        &TOKENIZERS[self as usize]
    }
}
