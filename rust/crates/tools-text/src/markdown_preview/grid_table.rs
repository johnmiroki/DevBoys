//! Markdig's grid tables:
//!
//! ```text
//! +---------+---------+
//! | Header  | Header  |
//! +=========+=========+
//! | spans both columns|
//! +---------+---------+
//! ```

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Alignment {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Cell {
    pub row: usize,
    pub column: usize,
    pub column_span: usize,
    pub row_span: usize,
    pub lines: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct GridTable {
    pub widths: Vec<f64>,
    pub alignments: Vec<Option<Alignment>>,
    pub header_rows: usize,
    pub row_count: usize,
    pub cells: Vec<Cell>,
}

struct Columns {
    boundaries: Vec<usize>,
    widths: Vec<f64>,
    alignments: Vec<Option<Alignment>>,
}

/// Reads the first line's column boundaries, widths and alignments.
fn parse_first_line(line: &[char]) -> Option<Columns> {
    let end = line.iter().rposition(|c| !c.is_whitespace())? + 1;
    let line = &line[..end];
    if line.first() != Some(&'+') || line.last() != Some(&'+') || line.len() < 3 {
        return None;
    }
    let boundaries: Vec<usize> = (0..line.len()).filter(|&i| line[i] == '+').collect();
    let mut alignments = Vec::new();
    let mut lengths = Vec::new();
    for pair in boundaries.windows(2) {
        let segment: String = line[pair[0] + 1..pair[1]].iter().collect();
        let trimmed = segment.trim();
        let left = trimmed.starts_with(':');
        let right = trimmed.len() > 1 && trimmed.ends_with(':');
        let dashes = trimmed.trim_start_matches(':').trim_end_matches(':').trim();
        if dashes.is_empty() || !dashes.chars().all(|c| c == '-') {
            return None;
        }
        alignments.push(match (left, right) {
            (true, true) => Some(Alignment::Center),
            (true, false) => Some(Alignment::Left),
            (false, true) => Some(Alignment::Right),
            (false, false) => None,
        });
        lengths.push((pair[1] - pair[0] - 1) as f64);
    }
    let total: f64 = lengths.iter().sum();
    let widths = lengths.iter().map(|length| length * 100.0 / total).collect();
    Some(Columns {
        boundaries,
        widths,
        alignments,
    })
}

fn segment(line: &[char], from: usize, to: usize) -> String {
    let from = (from + 1).min(line.len());
    let to = to.min(line.len()).max(from);
    line[from..to].iter().collect()
}

fn is_border(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| matches!(c, '-' | '=' | ':'))
}

struct Builder {
    boundaries: Vec<usize>,
    cells: Vec<Cell>,
    open: Vec<Option<usize>>,
    row: usize,
    previous_layout: Option<Vec<usize>>,
}

impl Builder {
    fn close(&mut self, column: usize) {
        if let Some(id) = self.open[column] {
            let cell = &mut self.cells[id];
            cell.row_span = self.row - cell.row + 1;
            for open in &mut self.open[cell.column..cell.column + cell.column_span] {
                *open = None;
            }
        }
    }

    fn close_all(&mut self) {
        for column in 0..self.open.len() {
            self.close(column);
        }
    }

    fn separator(&mut self, line: &[char]) -> Option<()> {
        let columns = self.open.len();
        let segments: Vec<String> = (0..columns)
            .map(|c| segment(line, self.boundaries[c], self.boundaries[c + 1]))
            .collect();
        for c in 0..columns {
            if let Some(id) = self.open[c] {
                let cell = &self.cells[id];
                let span = cell.column..cell.column + cell.column_span;
                let borders = span.clone().filter(|&k| is_border(&segments[k])).count();
                if borders != 0 && borders != cell.column_span {
                    return None;
                }
            } else if !is_border(&segments[c]) {
                return None;
            }
        }
        let mut c = 0;
        while c < columns {
            match self.open[c] {
                Some(id) if !is_border(&segments[c]) => {
                    let cell = &self.cells[id];
                    let text = segment(
                        line,
                        self.boundaries[cell.column],
                        self.boundaries[cell.column + cell.column_span],
                    );
                    let next = cell.column + cell.column_span;
                    self.cells[id].lines.push(text);
                    c = next;
                }
                Some(_) => {
                    self.close(c);
                    c += 1;
                }
                None => c += 1,
            }
        }
        self.row += 1;
        self.previous_layout = None;
        Some(())
    }

    fn content(&mut self, line: &[char]) -> Option<()> {
        let columns = self.open.len();
        let mut layout = vec![0];
        for (k, boundary) in self.boundaries.iter().enumerate().skip(1) {
            if k == columns || line.get(*boundary) == Some(&'|') {
                layout.push(k);
            }
        }
        if self
            .previous_layout
            .as_ref()
            .is_some_and(|previous| *previous != layout)
        {
            self.close_all();
            self.row += 1;
        }
        for span in layout.windows(2) {
            let (start, end) = (span[0], span[1]);
            let to = match end == columns && line.get(self.boundaries[end]) != Some(&'|') {
                true => line.len(),
                false => self.boundaries[end],
            };
            let text = segment(line, self.boundaries[start], to);
            let open: Vec<Option<usize>> = self.open[start..end].to_vec();
            match open[0] {
                Some(id) if self.cells[id].column == start && self.cells[id].column_span == end - start => {
                    self.cells[id].lines.push(text);
                }
                None if open.iter().all(Option::is_none) => {
                    let id = self.cells.len();
                    self.cells.push(Cell {
                        row: self.row,
                        column: start,
                        column_span: end - start,
                        row_span: 1,
                        lines: vec![text],
                    });
                    for open in &mut self.open[start..end] {
                        *open = Some(id);
                    }
                }
                _ => return None,
            }
        }
        self.previous_layout = Some(layout);
        Some(())
    }
}

/// How many lines from the start of `lines` begin with `+` or `|` in the same column as the first.
fn table_lines(lines: &[&str], indent: usize) -> usize {
    1 + lines[1..]
        .iter()
        .take_while(|line| {
            let line = line.as_bytes();
            line.len() > indent && line[..indent].iter().all(|&c| c == b' ') && matches!(line[indent], b'+' | b'|')
        })
        .count()
}

pub(super) enum Parsed {
    Table(GridTable, usize),
    /// Lines that start like a grid table but do not make one; Markdig keeps them as a paragraph.
    Invalid(usize),
    NotATable,
}

/// Parses a grid table from the start of `lines`, which hold no line endings.
pub(super) fn parse(lines: &[&str]) -> Parsed {
    let Some(first) = lines.first() else {
        return Parsed::NotATable;
    };
    let first: Vec<char> = first.chars().collect();
    let indent = first.iter().take_while(|&&c| c == ' ').count();
    if indent > 3 {
        return Parsed::NotATable;
    }
    let Some(columns) = parse_first_line(&first[indent..]) else {
        return Parsed::NotATable;
    };
    match parse_rows(lines, indent, columns) {
        Some((table, used)) => Parsed::Table(table, used),
        None => Parsed::Invalid(table_lines(lines, indent)),
    }
}

fn parse_rows(lines: &[&str], indent: usize, columns: Columns) -> Option<(GridTable, usize)> {
    let Columns {
        boundaries,
        widths,
        alignments,
    } = columns;
    let columns = widths.len();
    let mut builder = Builder {
        boundaries,
        cells: Vec::new(),
        open: vec![None; columns],
        row: 0,
        previous_layout: None,
    };
    let mut header_rows = 0;
    let mut used = 1;
    for line in &lines[1..] {
        let chars: Vec<char> = line.chars().collect();
        if chars.len() <= indent || chars[..indent].iter().any(|&c| c != ' ') {
            break;
        }
        let chars = &chars[indent..];
        match chars[0] {
            '+' => {
                let is_header = header_rows == 0
                    && (0..columns)
                        .any(|c| segment(chars, builder.boundaries[c], builder.boundaries[c + 1]).contains('='));
                builder.separator(chars)?;
                if is_header {
                    header_rows = builder.row;
                }
            }
            '|' => builder.content(chars)?,
            _ => break,
        }
        used += 1;
    }
    if used == 1 {
        return None;
    }
    let ends_with_separator = lines[used - 1].trim_start().starts_with('+');
    if !ends_with_separator {
        builder.close_all();
        builder.row += 1;
    }
    let row_count = builder.row;
    let mut cells = builder.cells;
    cells.sort_by_key(|cell| (cell.row, cell.column));
    Some((
        GridTable {
            widths,
            alignments,
            header_rows,
            row_count,
            cells,
        },
        used,
    ))
}

impl Cell {
    /// The cell's markdown, without the indentation its lines share.
    pub fn markdown(&self) -> String {
        let indent = self
            .lines
            .iter()
            .filter(|line| !line.trim().is_empty())
            .map(|line| line.chars().take_while(|&c| c == ' ').count())
            .min()
            .unwrap_or(0);
        self.lines
            .iter()
            .map(|line| line.chars().skip(indent).collect::<String>().trim_end().to_string())
            .collect::<Vec<_>>()
            .join("\n")
    }
}

fn format_width(width: f64) -> String {
    let rounded = (width * 100.0).round() / 100.0;
    let text = format!("{rounded:.2}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

impl GridTable {
    /// The table's HTML, as Markdig's `HtmlTableRenderer` writes it. `render_cell` renders a
    /// cell's markdown.
    pub fn to_html(&self, render_cell: impl Fn(&str) -> String) -> String {
        let mut html = String::from("<table>\n");
        if self.widths.iter().any(|&width| width != 0.0 && width != 1.0) {
            for &width in &self.widths {
                html.push_str(&format!("<col style=\"width:{}%\" />\n", format_width(width)));
            }
        }
        for row in 0..self.row_count {
            let header = row < self.header_rows;
            if row == 0 && header {
                html.push_str("<thead>\n");
            }
            if row == self.header_rows {
                if self.header_rows > 0 {
                    html.push_str("</thead>\n");
                }
                html.push_str("<tbody>\n");
            }
            html.push_str("<tr>\n");
            for cell in self.cells.iter().filter(|cell| cell.row == row) {
                let tag = if header { "th" } else { "td" };
                html.push('<');
                html.push_str(tag);
                if cell.column_span != 1 {
                    html.push_str(&format!(" colspan=\"{}\"", cell.column_span));
                }
                if cell.row_span != 1 {
                    html.push_str(&format!(" rowspan=\"{}\"", cell.row_span));
                }
                match self.alignments[cell.column] {
                    Some(Alignment::Center) => html.push_str(" style=\"text-align: center;\""),
                    Some(Alignment::Right) => html.push_str(" style=\"text-align: right;\""),
                    Some(Alignment::Left) => html.push_str(" style=\"text-align: left;\""),
                    None => {}
                }
                html.push('>');
                html.push_str(&render_cell(&cell.markdown()));
                html.push_str(&format!("</{tag}>\n"));
            }
            html.push_str("</tr>\n");
        }
        if self.row_count > self.header_rows {
            html.push_str("</tbody>\n");
        } else if self.header_rows > 0 {
            html.push_str("</thead>\n");
        }
        html.push_str("</table>\n");
        html
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn html(markdown: &str) -> Option<String> {
        let lines: Vec<&str> = markdown.lines().collect();
        match parse(&lines) {
            Parsed::Table(table, _) => Some(table.to_html(|cell| cell.replace('\n', "|"))),
            _ => None,
        }
    }

    #[test]
    fn formats_widths_like_dotnet() {
        assert_eq!(format_width(50.0), "50");
        assert_eq!(format_width(100.0 / 3.0), "33.33");
        assert_eq!(format_width(25.0), "25");
        assert_eq!(format_width(12.5), "12.5");
    }

    #[test]
    fn rejects_lines_that_are_not_a_grid_table() {
        assert_eq!(html("|-----xxx----+---------+\n| This is    | not a table"), None);
        assert_eq!(html("+"), None);
        assert_eq!(
            html(
                "+---+---+---+\n| AAAAA | B |\n+ A +---+ B +\n| A | C | B |\n+---+---+---+\n| DDDDD | E |\n+---+---+---+"
            ),
            None
        );
    }

    #[test]
    fn spans_rows_and_columns() {
        let table = html(
            "+---+---+---+\n| AAAAA | B |\n+---+---+ B +\n| D | E | B |\n+ D +---+---+\n| D | CCCCC |\n+---+---+---+",
        )
        .unwrap();
        assert_eq!(
            table,
            "<table>\n<col style=\"width:33.33%\" />\n<col style=\"width:33.33%\" />\n<col style=\"width:33.33%\" />\n<tbody>\n\
             <tr>\n<td colspan=\"2\">AAAAA</td>\n<td rowspan=\"2\">B|B|B</td>\n</tr>\n\
             <tr>\n<td rowspan=\"2\">D|D|D</td>\n<td>E</td>\n</tr>\n\
             <tr>\n<td colspan=\"2\">CCCCC</td>\n</tr>\n</tbody>\n</table>\n"
        );
    }
}
