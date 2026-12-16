//! Port of Newtonsoft.Json's `JToken.SelectTokens` (Linq/JsonPath: JPath, the path filters and
//! QueryExpression), which the original tool uses instead of RFC 9535 JSONPath.

use std::cmp::Ordering;

use fancy_regex::RegexBuilder;
use tools_formatters::json_formatter::Json;

use crate::regex::{MatchRequest, translate_pattern};

/// A selected token. Iterating a JObject yields its JProperty children, which filters can select.
#[derive(Debug, Clone, Copy)]
pub enum Token<'a> {
    Value(&'a Json),
    Property(&'a str, &'a Json),
}

impl<'a> Token<'a> {
    fn children(self) -> Vec<Token<'a>> {
        match self {
            Token::Value(Json::Array(items)) => items.iter().map(Token::Value).collect(),
            Token::Value(Json::Object(properties)) => properties
                .iter()
                .map(|(name, value)| Token::Property(name, value))
                .collect(),
            Token::Property(_, value) => vec![Token::Value(value)],
            Token::Value(_) => Vec::new(),
        }
    }

    fn is_container(self) -> bool {
        matches!(
            self,
            Token::Property(..) | Token::Value(Json::Array(_) | Json::Object(_))
        )
    }

    /// Document order, without the token itself.
    fn descendants(self, out: &mut Vec<Token<'a>>) {
        for child in self.children() {
            out.push(child);
            child.descendants(out);
        }
    }
}

#[derive(Debug, Clone)]
enum Filter {
    Root,
    Field(Option<String>),
    FieldMultiple(Vec<String>),
    Scan(Option<String>),
    ScanMultiple(Vec<String>),
    ArrayIndex(Option<i32>),
    ArrayMultipleIndex(Vec<i32>),
    ArraySlice {
        start: Option<i32>,
        end: Option<i32>,
        step: Option<i32>,
    },
    Query(Expression),
    QueryScan(Expression),
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Operator {
    Equals,
    NotEquals,
    Exists,
    LessThan,
    LessThanOrEquals,
    GreaterThan,
    GreaterThanOrEquals,
    RegexEquals,
    StrictEquals,
    StrictNotEquals,
}

#[derive(Debug, Clone)]
enum Expression {
    And(Vec<Expression>),
    Or(Vec<Expression>),
    Boolean {
        operator: Operator,
        left: Side,
        right: Option<Side>,
    },
}

#[derive(Debug, Clone)]
enum Side {
    Path(Vec<Filter>),
    Value(Json),
}

/// `ParseExpression` builds and/or composites while it reads; they live here until the query ends.
enum Item {
    Boolean(Expression),
    Composite(usize),
}

struct Composite {
    and: bool,
    items: Vec<Item>,
}

/// Queries, and each switch between `&&` and `||` inside one, nest through recursion; Newtonsoft has no limit and
/// would overflow the stack.
const MAX_QUERY_DEPTH: usize = 64;

pub fn select_tokens<'a>(root: &'a Json, path: &str) -> Result<Vec<Token<'a>>, String> {
    let filters = Parser::new(path).parse_main()?;
    let root = Token::Value(root);
    evaluate(&filters, root, root)
}

struct Parser {
    chars: Vec<char>,
    index: usize,
    query_depth: usize,
}

impl Parser {
    fn new(expression: &str) -> Self {
        Parser {
            chars: expression.chars().collect(),
            index: 0,
            query_depth: 0,
        }
    }

    fn current(&self) -> Result<char, String> {
        self.chars
            .get(self.index)
            .copied()
            .ok_or_else(|| "Index was outside the bounds of the array.".to_owned())
    }

    fn text(&self, start: usize, end: usize) -> String {
        self.chars[start..end].iter().collect()
    }

    fn parse_main(&mut self) -> Result<Vec<Filter>, String> {
        let mut filters = Vec::new();
        let mut part_start = self.index;
        self.eat_whitespace();
        if self.index == self.chars.len() {
            return Ok(filters);
        }
        if self.chars[self.index] == '$' {
            if self.chars.len() == 1 {
                return Ok(filters);
            }
            // Only "$." and "$[" start at the root; otherwise "$" begins a property name.
            self.index += 1;
            let c = self.current()?;
            if c == '.' || c == '[' {
                part_start = self.index;
            } else {
                self.index -= 1;
            }
        }
        if !self.parse_path(&mut filters, part_start, false)? {
            let last = self.index;
            self.eat_whitespace();
            if self.index < self.chars.len() {
                return Err(format!("Unexpected character while parsing path: {}", self.chars[last]));
            }
        }
        Ok(filters)
    }

    fn parse_path(&mut self, filters: &mut Vec<Filter>, mut part_start: usize, query: bool) -> Result<bool, String> {
        let mut scan = false;
        let mut following_indexer = false;
        let mut following_dot = false;
        let mut ended = false;
        while self.index < self.chars.len() && !ended {
            let c = self.chars[self.index];
            match c {
                '[' | '(' => {
                    if self.index > part_start {
                        filters.push(member_filter(self.text(part_start, self.index), scan));
                        scan = false;
                    }
                    filters.push(self.parse_indexer(c, scan)?);
                    scan = false;
                    self.index += 1;
                    part_start = self.index;
                    following_indexer = true;
                    following_dot = false;
                }
                ']' | ')' | ' ' => ended = true,
                '.' => {
                    if self.index > part_start {
                        filters.push(member_filter(self.text(part_start, self.index), scan));
                        scan = false;
                    }
                    if self.chars.get(self.index + 1) == Some(&'.') {
                        scan = true;
                        self.index += 1;
                    }
                    self.index += 1;
                    part_start = self.index;
                    following_indexer = false;
                    following_dot = true;
                }
                '=' | '<' | '!' | '>' | '|' | '&' if query => ended = true,
                _ => {
                    if following_indexer {
                        return Err(format!("Unexpected character following indexer: {c}"));
                    }
                    self.index += 1;
                }
            }
        }
        let at_path_end = self.index == self.chars.len();
        if self.index > part_start {
            let member = self.text(part_start, self.index).trim_end().to_owned();
            filters.push(member_filter(member, scan));
        } else if following_dot && (at_path_end || query) {
            return Err("Unexpected end while parsing path.".to_owned());
        }
        Ok(at_path_end)
    }

    fn parse_indexer(&mut self, open: char, scan: bool) -> Result<Filter, String> {
        self.index += 1;
        let close = if open == '[' { ']' } else { ')' };
        self.ensure_length("Path ended with open indexer.")?;
        self.eat_whitespace();
        match self.current()? {
            '\'' => self.parse_quoted_field(close, scan),
            '?' => self.parse_query(close, scan),
            _ => self.parse_array_indexer(close),
        }
    }

    fn parse_array_indexer(&mut self, close: char) -> Result<Filter, String> {
        let mut start = self.index;
        let mut end: Option<usize> = None;
        let mut indexes: Option<Vec<i32>> = None;
        let mut colons = 0;
        let mut slice = [None; 3];
        let number = |text: String| {
            text.parse::<i32>()
                .map_err(|_| "Input string was not in a correct format.".to_owned())
        };
        while self.index < self.chars.len() {
            let c = self.chars[self.index];
            if c == ' ' {
                end = Some(self.index);
                self.eat_whitespace();
                continue;
            }
            let length = end.unwrap_or(self.index) - start;
            if c == close {
                if let Some(mut indexes) = indexes {
                    if length == 0 {
                        return Err("Array index expected.".to_owned());
                    }
                    indexes.push(number(self.text(start, start + length))?);
                    return Ok(Filter::ArrayMultipleIndex(indexes));
                }
                if colons > 0 {
                    if length > 0 {
                        slice[if colons == 1 { 1 } else { 2 }] = Some(number(self.text(start, start + length))?);
                    }
                    let [start, end, step] = slice;
                    return Ok(Filter::ArraySlice { start, end, step });
                }
                if length == 0 {
                    return Err("Array index expected.".to_owned());
                }
                return Ok(Filter::ArrayIndex(Some(number(self.text(start, start + length))?)));
            } else if c == ',' {
                if length == 0 {
                    return Err("Array index expected.".to_owned());
                }
                let index = number(self.text(start, start + length))?;
                indexes.get_or_insert_with(Vec::new).push(index);
                self.index += 1;
                self.eat_whitespace();
                start = self.index;
                end = None;
            } else if c == '*' {
                self.index += 1;
                self.ensure_length("Path ended with open indexer.")?;
                self.eat_whitespace();
                if self.current()? != close {
                    return Err(format!("Unexpected character while parsing path indexer: {c}"));
                }
                return Ok(Filter::ArrayIndex(None));
            } else if c == ':' {
                if length > 0 {
                    slice[colons.min(2)] = Some(number(self.text(start, start + length))?);
                }
                colons += 1;
                self.index += 1;
                self.eat_whitespace();
                start = self.index;
                end = None;
            } else if !c.is_numeric() && c != '-' || end.is_some() {
                return Err(format!("Unexpected character while parsing path indexer: {c}"));
            } else {
                self.index += 1;
            }
        }
        Err("Path ended with open indexer.".to_owned())
    }

    fn eat_whitespace(&mut self) {
        while self.chars.get(self.index) == Some(&' ') {
            self.index += 1;
        }
    }

    fn parse_query(&mut self, close: char, scan: bool) -> Result<Filter, String> {
        self.query_depth += 1;
        if self.query_depth > MAX_QUERY_DEPTH {
            return Err(format!("Queries are nested deeper than {MAX_QUERY_DEPTH} levels."));
        }
        self.index += 1;
        self.ensure_length("Path ended with open indexer.")?;
        if self.current()? != '(' {
            return Err(format!(
                "Unexpected character while parsing path indexer: {}",
                self.current()?
            ));
        }
        self.index += 1;
        let expression = self.parse_expression()?;
        self.index += 1;
        self.ensure_length("Path ended with open indexer.")?;
        self.eat_whitespace();
        if self.current()? != close {
            return Err(format!(
                "Unexpected character while parsing path indexer: {}",
                self.current()?
            ));
        }
        self.query_depth -= 1;
        Ok(if scan {
            Filter::QueryScan(expression)
        } else {
            Filter::Query(expression)
        })
    }

    fn try_parse_expression(&mut self) -> Result<Option<Vec<Filter>>, String> {
        let mut path = match self.current()? {
            '$' => vec![Filter::Root],
            '@' => Vec::new(),
            _ => return Ok(None),
        };
        self.index += 1;
        if self.parse_path(&mut path, self.index, true)? {
            return Err("Path ended with open query.".to_owned());
        }
        Ok(Some(path))
    }

    fn unexpected_character(&self) -> String {
        match self.current() {
            Ok(c) => format!("Unexpected character while parsing path query: {c}"),
            Err(message) => message,
        }
    }

    fn parse_side(&mut self) -> Result<Side, String> {
        self.eat_whitespace();
        if let Some(path) = self.try_parse_expression()? {
            self.eat_whitespace();
            self.ensure_length("Path ended with open query.")?;
            return Ok(Side::Path(path));
        }
        if let Some(value) = self.try_parse_value()? {
            self.eat_whitespace();
            self.ensure_length("Path ended with open query.")?;
            return Ok(Side::Value(value));
        }
        Err(self.unexpected_character())
    }

    fn parse_expression(&mut self) -> Result<Expression, String> {
        let mut composites: Vec<Composite> = Vec::new();
        let mut root: Option<usize> = None;
        let mut parent: Option<usize> = None;
        while self.index < self.chars.len() {
            let left = self.parse_side()?;
            let (operator, right) = if matches!(self.current()?, ')' | '|' | '&') {
                (Operator::Exists, None)
            } else {
                let operator = self.parse_operator()?;
                (operator, Some(self.parse_side()?))
            };
            let boolean = Expression::Boolean { operator, left, right };

            if self.current()? == ')' {
                return Ok(match parent {
                    Some(parent) => {
                        composites[parent].items.push(Item::Boolean(boolean));
                        build(&mut composites, root.expect("a parent implies a root"))
                    }
                    None => boolean,
                });
            }
            let mut boolean = Some(boolean);
            for (symbol, and) in [("&&", true), ("||", false)] {
                if self.current()? != symbol.chars().next().expect("operator") {
                    continue;
                }
                if !self.match_text(symbol) {
                    return Err(self.unexpected_character());
                }
                if parent.is_none_or(|p| composites[p].and != and) {
                    if composites.len() == MAX_QUERY_DEPTH {
                        return Err(format!("Queries are nested deeper than {MAX_QUERY_DEPTH} levels."));
                    }
                    composites.push(Composite { and, items: Vec::new() });
                    let created = composites.len() - 1;
                    if let Some(p) = parent {
                        composites[p].items.push(Item::Composite(created));
                    }
                    parent = Some(created);
                    root.get_or_insert(created);
                }
                if let (Some(p), Some(boolean)) = (parent, boolean.take()) {
                    composites[p].items.push(Item::Boolean(boolean));
                }
            }
        }
        Err("Path ended with open query.".to_owned())
    }

    fn try_parse_value(&mut self) -> Result<Option<Json>, String> {
        let c = self.current()?;
        if c == '\'' {
            return self.read_quoted_string().map(|s| Some(Json::String(s)));
        }
        if c.is_numeric() || c == '-' {
            let start = self.index;
            self.index += 1;
            while let Some(&c) = self.chars.get(self.index) {
                if c == ' ' || c == ')' {
                    let text = self.text(start, self.index);
                    return Ok(if text.contains(['.', 'E', 'e']) {
                        text.replace(',', "").parse::<f64>().ok().map(Json::Float)
                    } else {
                        text.parse::<i64>().ok().map(|n| Json::Integer(n.to_string()))
                    });
                }
                self.index += 1;
            }
            return Ok(None);
        }
        let literal = match c {
            't' if self.match_text("true") => Json::Bool(true),
            'f' if self.match_text("false") => Json::Bool(false),
            'n' if self.match_text("null") => Json::Null,
            '/' => Json::String(self.read_regex_string()?),
            _ => return Ok(None),
        };
        Ok(Some(literal))
    }

    fn read_quoted_string(&mut self) -> Result<String, String> {
        let mut text = String::new();
        self.index += 1;
        while let Some(&c) = self.chars.get(self.index) {
            if c == '\\' && self.index + 1 < self.chars.len() {
                self.index += 1;
                let escaped = self.chars[self.index];
                text.push(match escaped {
                    'b' => '\u{8}',
                    't' => '\t',
                    'n' => '\n',
                    'f' => '\u{c}',
                    'r' => '\r',
                    '\\' | '"' | '\'' | '/' => escaped,
                    _ => return Err(format!("Unknown escape character: \\{escaped}")),
                });
                self.index += 1;
            } else if c == '\'' {
                self.index += 1;
                return Ok(text);
            } else {
                self.index += 1;
                text.push(c);
            }
        }
        Err("Path ended with an open string.".to_owned())
    }

    fn read_regex_string(&mut self) -> Result<String, String> {
        let start = self.index;
        self.index += 1;
        while let Some(&c) = self.chars.get(self.index) {
            if c == '\\' && self.index + 1 < self.chars.len() {
                self.index += 2;
            } else if c == '/' {
                self.index += 1;
                while self.chars.get(self.index).is_some_and(|c| c.is_alphabetic()) {
                    self.index += 1;
                }
                return Ok(self.text(start, self.index));
            } else {
                self.index += 1;
            }
        }
        Err("Path ended with an open regex.".to_owned())
    }

    fn match_text(&mut self, text: &str) -> bool {
        let matches = text
            .chars()
            .enumerate()
            .all(|(i, c)| self.chars.get(self.index + i) == Some(&c));
        if matches {
            self.index += text.chars().count();
        }
        matches
    }

    fn parse_operator(&mut self) -> Result<Operator, String> {
        if self.index + 1 >= self.chars.len() {
            return Err("Path ended with open query.".to_owned());
        }
        for (text, operator) in [
            ("===", Operator::StrictEquals),
            ("==", Operator::Equals),
            ("=~", Operator::RegexEquals),
            ("!==", Operator::StrictNotEquals),
            ("!=", Operator::NotEquals),
            ("<>", Operator::NotEquals),
            ("<=", Operator::LessThanOrEquals),
            ("<", Operator::LessThan),
            (">=", Operator::GreaterThanOrEquals),
            (">", Operator::GreaterThan),
        ] {
            if self.match_text(text) {
                return Ok(operator);
            }
        }
        Err("Could not read query operator.".to_owned())
    }

    fn parse_quoted_field(&mut self, close: char, scan: bool) -> Result<Filter, String> {
        let mut fields: Option<Vec<String>> = None;
        while self.index < self.chars.len() {
            let field = self.read_quoted_string()?;
            self.eat_whitespace();
            self.ensure_length("Path ended with open indexer.")?;
            match self.current()? {
                c if c == close => {
                    return Ok(match (fields, scan) {
                        (Some(mut fields), true) => {
                            fields.push(field);
                            Filter::ScanMultiple(fields)
                        }
                        (Some(mut fields), false) => {
                            fields.push(field);
                            Filter::FieldMultiple(fields)
                        }
                        (None, _) => member_filter(field, scan),
                    });
                }
                ',' => {
                    self.index += 1;
                    self.eat_whitespace();
                    fields.get_or_insert_with(Vec::new).push(field);
                }
                c => return Err(format!("Unexpected character while parsing path indexer: {c}")),
            }
        }
        Err("Path ended with open indexer.".to_owned())
    }

    fn ensure_length(&self, message: &str) -> Result<(), String> {
        if self.index >= self.chars.len() {
            return Err(message.to_owned());
        }
        Ok(())
    }
}

fn member_filter(member: String, scan: bool) -> Filter {
    let name = (member != "*").then_some(member);
    if scan { Filter::Scan(name) } else { Filter::Field(name) }
}

fn build(composites: &mut [Composite], index: usize) -> Expression {
    let items = std::mem::take(&mut composites[index].items);
    let expressions = items
        .into_iter()
        .map(|item| match item {
            Item::Boolean(expression) => expression,
            Item::Composite(child) => build(composites, child),
        })
        .collect();
    if composites[index].and {
        Expression::And(expressions)
    } else {
        Expression::Or(expressions)
    }
}

fn evaluate<'a>(filters: &[Filter], root: Token<'a>, token: Token<'a>) -> Result<Vec<Token<'a>>, String> {
    let mut current = vec![token];
    for filter in filters {
        current = execute(filter, root, &current)?;
    }
    Ok(current)
}

fn object_property<'a>(token: Token<'a>, name: &str) -> Option<&'a Json> {
    match token {
        Token::Value(Json::Object(properties)) => properties.iter().find(|(key, _)| key == name).map(|(_, v)| v),
        _ => None,
    }
}

fn token_at<'a>(token: Token<'a>, index: i32) -> Result<Option<Token<'a>>, String> {
    match token {
        Token::Value(Json::Array(_)) if index < 0 => Err(
            "Index was out of range. Must be non-negative and less than the size of the collection. (Parameter 'index')"
                .to_owned(),
        ),
        Token::Value(Json::Array(items)) => Ok(items.get(index as usize).map(Token::Value)),
        _ => Ok(None),
    }
}

fn execute<'a>(filter: &Filter, root: Token<'a>, current: &[Token<'a>]) -> Result<Vec<Token<'a>>, String> {
    let mut out = Vec::new();
    match filter {
        Filter::Root => out.push(root),
        Filter::Field(Some(name)) => out.extend(
            current
                .iter()
                .filter_map(|&t| object_property(t, name))
                .map(Token::Value),
        ),
        Filter::Field(None) => {
            for &token in current {
                if let Token::Value(Json::Object(properties)) = token {
                    out.extend(properties.iter().map(|(_, value)| Token::Value(value)));
                }
            }
        }
        Filter::FieldMultiple(names) => {
            for &token in current {
                out.extend(
                    names
                        .iter()
                        .filter_map(|name| object_property(token, name))
                        .map(Token::Value),
                );
            }
        }
        Filter::Scan(name) => {
            for &token in current {
                if name.is_none() {
                    out.push(token);
                }
                let mut descendants = Vec::new();
                token.descendants(&mut descendants);
                for descendant in descendants {
                    match (descendant, name) {
                        (Token::Property(key, value), Some(name)) if key == name => out.push(Token::Value(value)),
                        (Token::Value(_), None) => out.push(descendant),
                        _ => {}
                    }
                }
            }
        }
        Filter::ScanMultiple(names) => {
            for &token in current {
                let mut descendants = Vec::new();
                token.descendants(&mut descendants);
                for descendant in descendants {
                    if let Token::Property(key, value) = descendant {
                        out.extend(names.iter().filter(|name| *name == key).map(|_| Token::Value(value)));
                    }
                }
            }
        }
        Filter::ArrayIndex(Some(index)) => {
            for &token in current {
                out.extend(token_at(token, *index)?);
            }
        }
        Filter::ArrayIndex(None) => {
            for &token in current {
                if let Token::Value(Json::Array(items)) = token {
                    out.extend(items.iter().map(Token::Value));
                }
            }
        }
        Filter::ArrayMultipleIndex(indexes) => {
            for &token in current {
                for index in indexes {
                    out.extend(token_at(token, *index)?);
                }
            }
        }
        Filter::ArraySlice { start, end, step } => {
            if *step == Some(0) {
                return Err("Step cannot be zero.".to_owned());
            }
            for &token in current {
                if let Token::Value(Json::Array(items)) = token {
                    out.extend(slice(items.len() as i64, *start, *end, *step).map(|i| Token::Value(&items[i])));
                }
            }
        }
        Filter::Query(expression) => {
            for &token in current {
                for child in token.children() {
                    if is_match(expression, root, child)? {
                        out.push(child);
                    }
                }
            }
        }
        Filter::QueryScan(expression) => {
            for &token in current {
                let mut candidates = vec![token];
                if token.is_container() {
                    token.descendants(&mut candidates);
                }
                for candidate in candidates {
                    if is_match(expression, root, candidate)? {
                        out.push(candidate);
                    }
                }
            }
        }
    }
    Ok(out)
}

/// ArraySliceFilter's index arithmetic.
fn slice(count: i64, start: Option<i32>, end: Option<i32>, step: Option<i32>) -> impl Iterator<Item = usize> {
    let step = i64::from(step.unwrap_or(1));
    let positive = step > 0;
    let mut start_index = start.map_or(if positive { 0 } else { count - 1 }, i64::from);
    let mut stop_index = end.map_or(if positive { count } else { -1 }, i64::from);
    if start.is_some_and(|s| s < 0) {
        start_index += count;
    }
    if end.is_some_and(|e| e < 0) {
        stop_index += count;
    }
    start_index = start_index.max(if positive { 0 } else { i64::MIN });
    start_index = start_index.min(if positive { count } else { count - 1 });
    stop_index = stop_index.clamp(-1, count);
    let valid = move |i: i64| if positive { i < stop_index } else { i > stop_index };
    std::iter::successors(Some(start_index), move |i| Some(i + step))
        .take_while(move |&i| valid(i))
        .map(|i| i as usize)
}

fn is_match<'a>(expression: &'a Expression, root: Token<'a>, token: Token<'a>) -> Result<bool, String> {
    match expression {
        Expression::And(expressions) => {
            for expression in expressions {
                if !is_match(expression, root, token)? {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        Expression::Or(expressions) => {
            for expression in expressions {
                if is_match(expression, root, token)? {
                    return Ok(true);
                }
            }
            Ok(false)
        }
        Expression::Boolean { operator, left, right } => {
            let results = |side: Option<&'a Side>| -> Result<Vec<Scalar<'a>>, String> {
                Ok(match side {
                    Some(Side::Path(filters)) => evaluate(filters, root, token)?.into_iter().map(Scalar::of).collect(),
                    Some(Side::Value(value)) => vec![Scalar::of(Token::Value(value))],
                    None => Vec::new(),
                })
            };
            let left = results(Some(left))?;
            if *operator == Operator::Exists {
                return Ok(!left.is_empty());
            }
            if left.is_empty() {
                return Ok(false);
            }
            let right = results(right.as_ref())?;
            for l in &left {
                for r in &right {
                    if match_tokens(*operator, l, r)? {
                        return Ok(true);
                    }
                }
            }
            Ok(false)
        }
    }
}

/// A JValue, or `None` for objects, arrays and properties.
#[derive(Debug, Clone, Copy)]
enum Scalar<'a> {
    Value(&'a Json),
    None,
}

impl<'a> Scalar<'a> {
    fn of(token: Token<'a>) -> Self {
        match token {
            Token::Value(Json::Array(_) | Json::Object(_)) | Token::Property(..) => Scalar::None,
            Token::Value(value) => Scalar::Value(value),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum ValueType {
    Null,
    Undefined,
    Boolean,
    Integer,
    Float,
    String,
}

fn value_type(value: &Json) -> ValueType {
    match value {
        Json::Null => ValueType::Null,
        Json::Undefined => ValueType::Undefined,
        Json::Bool(_) => ValueType::Boolean,
        Json::Integer(_) => ValueType::Integer,
        Json::Float(_) => ValueType::Float,
        Json::String(_) => ValueType::String,
        Json::Array(_) | Json::Object(_) => unreachable!("containers are not JValues"),
    }
}

fn match_tokens(operator: Operator, left: &Scalar, right: &Scalar) -> Result<bool, String> {
    let (Scalar::Value(left), Scalar::Value(right)) = (left, right) else {
        // Only primitive values can be compared; not-equals always holds.
        return Ok(matches!(operator, Operator::Exists | Operator::NotEquals));
    };
    Ok(match operator {
        Operator::RegexEquals => regex_equals(left, right)?,
        Operator::Equals => equals_with_string_coercion(left, right)?,
        Operator::StrictEquals => equals_strict(left, right)?,
        Operator::NotEquals => !equals_with_string_coercion(left, right)?,
        Operator::StrictNotEquals => !equals_strict(left, right)?,
        Operator::GreaterThan => compare_to(left, right)? == Ordering::Greater,
        Operator::GreaterThanOrEquals => compare_to(left, right)? != Ordering::Less,
        Operator::LessThan => compare_to(left, right)? == Ordering::Less,
        Operator::LessThanOrEquals => compare_to(left, right)? != Ordering::Greater,
        Operator::Exists => true,
    })
}

fn regex_equals(input: &Json, pattern: &Json) -> Result<bool, String> {
    let (Json::String(input), Json::String(pattern)) = (input, pattern) else {
        return Ok(false);
    };
    let delimiter = pattern
        .rfind('/')
        .filter(|&i| i > 0)
        .ok_or_else(|| "Length cannot be less than zero. (Parameter 'length')".to_owned())?;
    let options = &pattern[delimiter + 1..];
    let request = MatchRequest {
        ignore_case: options.contains('i'),
        multiline: options.contains('m'),
        singleline: options.contains('s'),
        ..MatchRequest::default()
    };
    let regex = RegexBuilder::new(&translate_pattern(&pattern[1..delimiter], &request))
        .case_insensitive(request.ignore_case)
        .multi_line(request.multiline)
        .dot_matches_new_line(request.singleline)
        .build()
        .map_err(|e| e.to_string())?;
    regex.is_match(input).map_err(|e| e.to_string())
}

fn is_number_mix(a: &Json, b: &Json) -> bool {
    matches!(
        (value_type(a), value_type(b)),
        (ValueType::Integer, ValueType::Float) | (ValueType::Float, ValueType::Integer)
    )
}

/// JValue.Equals: same type and Compare == 0.
fn values_equal(a: &Json, b: &Json) -> Result<bool, String> {
    Ok(value_type(a) == value_type(b) && compare(value_type(a), a, b)? == Ordering::Equal)
}

fn equals_with_string_coercion(value: &Json, query: &Json) -> Result<bool, String> {
    if values_equal(value, query)? {
        return Ok(true);
    }
    if is_number_mix(value, query) {
        return Ok(compare(value_type(value), value, query)? == Ordering::Equal);
    }
    // The remaining coercions apply to dates, GUIDs, URIs and the like, which JSON text never produces.
    Ok(false)
}

fn equals_strict(value: &Json, query: &Json) -> Result<bool, String> {
    if is_number_mix(value, query) {
        return Ok(compare(value_type(value), value, query)? == Ordering::Equal);
    }
    if value_type(value) != value_type(query) {
        return Ok(false);
    }
    values_equal(value, query)
}

/// JValue.CompareTo: a string compares as the other value's type.
fn compare_to(left: &Json, right: &Json) -> Result<Ordering, String> {
    let left_type = value_type(left);
    let comparison = if left_type == ValueType::String && left_type != value_type(right) {
        value_type(right)
    } else {
        left_type
    };
    compare(comparison, left, right)
}

fn is_null(value: &Json) -> bool {
    matches!(value, Json::Null | Json::Undefined)
}

/// JValue.Compare.
fn compare(value_type: ValueType, a: &Json, b: &Json) -> Result<Ordering, String> {
    match (is_null(a), is_null(b)) {
        (true, true) => return Ok(Ordering::Equal),
        (false, true) => return Ok(Ordering::Greater),
        (true, false) => return Ok(Ordering::Less),
        (false, false) => {}
    }
    match value_type {
        ValueType::Integer => {
            if matches!(a, Json::Float(_)) || matches!(b, Json::Float(_)) {
                return Ok(compare_float(to_f64(a)?, to_f64(b)?));
            }
            match (to_i64(a), to_i64(b)) {
                (Ok(x), Ok(y)) => Ok(x.cmp(&y)),
                // A BigInteger on either side.
                _ => Ok(compare_float(to_f64(a)?, to_f64(b)?)),
            }
        }
        ValueType::Float => Ok(compare_float(to_f64(a)?, to_f64(b)?)),
        ValueType::String => {
            let (Json::String(x), Json::String(y)) = (a, b) else {
                return Err("Object must be of type String.".to_owned());
            };
            Ok(x.encode_utf16().cmp(y.encode_utf16()))
        }
        ValueType::Boolean => Ok(to_bool(a)?.cmp(&to_bool(b)?)),
        ValueType::Null | ValueType::Undefined => Ok(Ordering::Equal),
    }
}

fn format_error() -> String {
    "The input string was not in a correct format.".to_owned()
}

fn to_i64(value: &Json) -> Result<i64, String> {
    match value {
        Json::Integer(digits) => digits
            .parse()
            .map_err(|_| "Value was either too large or too small for an Int64.".to_owned()),
        Json::Bool(b) => Ok(i64::from(*b)),
        Json::String(s) => s.trim().parse().map_err(|_| format_error()),
        Json::Float(f) => Ok(f.round_ties_even() as i64),
        _ => Err(format_error()),
    }
}

fn to_f64(value: &Json) -> Result<f64, String> {
    match value {
        Json::Integer(digits) => digits.parse().map_err(|_| format_error()),
        Json::Float(f) => Ok(*f),
        Json::Bool(b) => Ok(f64::from(u8::from(*b))),
        Json::String(s) => s.trim().parse().map_err(|_| format_error()),
        _ => Err(format_error()),
    }
}

fn to_bool(value: &Json) -> Result<bool, String> {
    match value {
        Json::Bool(b) => Ok(*b),
        Json::Integer(digits) => Ok(!digits.trim_start_matches(['-', '0']).is_empty()),
        Json::Float(f) => Ok(*f != 0.0),
        Json::String(s) if s.trim().eq_ignore_ascii_case("true") => Ok(true),
        Json::String(s) if s.trim().eq_ignore_ascii_case("false") => Ok(false),
        Json::String(s) => Err(format!("String '{s}' was not recognized as a valid Boolean.")),
        _ => Err(format_error()),
    }
}

/// JValue.CompareFloat: equal within MathUtils.ApproxEquals' tolerance, otherwise Double.CompareTo.
fn compare_float(a: f64, b: f64) -> Ordering {
    let tolerance = (a.abs() + b.abs() + 10.0) * f64::EPSILON;
    let difference = a - b;
    if a == b || (-tolerance < difference && tolerance > difference) {
        return Ordering::Equal;
    }
    match (a.is_nan(), b.is_nan()) {
        (true, true) => Ordering::Equal,
        (true, false) => Ordering::Less,
        (false, true) => Ordering::Greater,
        (false, false) => a.partial_cmp(&b).expect("not NaN"),
    }
}
