use super::*;

/// Inputs with the output of `pandoc 3.14 -f gfm -t mediawiki --wrap=none`, less the `<span id>` heading anchors
/// pandoc adds (MediaWiki makes its own).
#[test]
fn markdown_to_wikitext_matches_pandoc() {
    for (markdown, expected) in [
        (
            "# Title\n\nSome *emphasis*, **strong**, ~~gone~~ and `code`.",
            "= Title =\n\nSome ''emphasis'', '''strong''', <s>gone</s> and <code>code</code>.",
        ),
        (
            "- one\n- two\n  - nested\n\n1. first\n2. second",
            "* one\n* two\n** nested\n\n# first\n# second",
        ),
        ("- [ ] todo\n- [x] done", "* ☐ todo\n* ☒ done"),
        (
            "> quoted\n> text\n\n```rust\nfn main() {}\n```\n\n    a < b\n\n---\n\nend",
            "<blockquote>quoted text\n</blockquote>\n<syntaxhighlight lang=\"rust\">fn main() {}</syntaxhighlight>\n<pre>a &lt; b</pre>\n\n-----\n\nend",
        ),
        (
            "| a | b |\n|---|:-:|\n| 1 | **2** |",
            "{| class=\"wikitable\"\n|-\n! a\n! style=\"text-align: center;\"| b\n|-\n| 1\n| style=\"text-align: center;\"| '''2'''\n|}",
        ),
        (
            "Text[^1] and 5 < 6 & more.\n\n[^1]: The note.",
            "Text<ref>The note.</ref> and 5 &lt; 6 &amp; more.\n\n<references />",
        ),
        (
            "[rel](Page_Name) [same](https://x.org) <me@x.org> <https://auto.example> ![alt text](img.png)",
            "[[Page_Name|rel]] [https://x.org same] [mailto:me@x.org me@x.org] https://auto.example [[File:img.png|alt text]]",
        ),
        ("Line one  \nline two", "Line one<br />\nline two"),
        ("- a\n  1. b\n  2. c", "* a\n*# b\n*# c"),
    ] {
        assert_eq!(markdown_to_wikitext(markdown), expected, "{markdown}");
    }
}

/// pandoc leaves `''x''`, `[[x]]` and `{{x}}` in text as they are, so MediaWiki would render them as italics, a
/// link and a template. They are kept literal here.
#[test]
fn wiki_markup_in_text_stays_literal() {
    assert_eq!(
        markdown_to_wikitext("a ''b'' [[c]] {{d}}"),
        "<nowiki>a ''b'' [[c]] {{d}}</nowiki>"
    );
    assert_eq!(markdown_to_wikitext("\\* not a list"), "<nowiki>*</nowiki> not a list");
    assert_eq!(
        markdown_to_wikitext("| a\\|b |\n|-|\n| c |"),
        "{| class=\"wikitable\"\n|-\n! a&#124;b\n|-\n| c\n|}"
    );
    assert_eq!(markdown_to_wikitext("`''x''`"), "<code><nowiki>''x''</nowiki></code>");
}

/// Expected HTML from the CommonMark 0.31.2 specification examples 1 (tabs in indented code), 62 (ATX headings),
/// 301 (lists) and GFM specification example 198 (tables), ignoring line breaks between tags, where
/// pulldown-cmark's writer differs from the specification's reference renderer.
#[test]
fn markdown_to_html_follows_commonmark() {
    for (markdown, expected) in [
        ("\tfoo\tbaz\t\tbim\n", "<pre><code>foo\tbaz\t\tbim\n</code></pre>\n"),
        (
            "# foo\n## foo\n### foo\n#### foo\n##### foo\n###### foo\n",
            "<h1>foo</h1>\n<h2>foo</h2>\n<h3>foo</h3>\n<h4>foo</h4>\n<h5>foo</h5>\n<h6>foo</h6>\n",
        ),
        (
            "- foo\n- bar\n+ baz\n",
            "<ul>\n<li>foo</li>\n<li>bar</li>\n</ul>\n<ul>\n<li>baz</li>\n</ul>\n",
        ),
        (
            "| foo | bar |\n| --- | --- |\n| baz | bim |\n",
            "<table>\n<thead>\n<tr>\n<th>foo</th>\n<th>bar</th>\n</tr>\n</thead>\n<tbody>\n<tr>\n<td>baz</td>\n<td>bim</td>\n</tr>\n</tbody>\n</table>\n",
        ),
    ] {
        let between_tags = |html: &str| html.replace(">\n<", "><");
        assert_eq!(
            between_tags(&markdown_to_html(markdown)),
            between_tags(expected),
            "{markdown}"
        );
    }
}

/// The exact Markdown depends on the converter's style, so the check is that the Markdown renders back to the
/// HTML it came from (as CommonMark writes it).
#[test]
fn html_to_markdown_renders_back_to_the_same_html() {
    let html = "<h2>Title</h2>\n<p>Some <em>emphasis</em>, <strong>strong</strong> and <code>code</code> with a <a href=\"https://example.com\">link</a>.</p>\n<ul>\n<li>one</li>\n<li>two</li>\n</ul>\n<ol>\n<li>first</li>\n<li>second</li>\n</ol>\n<blockquote>\n<p>quoted</p>\n</blockquote>\n<pre><code class=\"language-rust\">fn main() {}\n</code></pre>\n<hr />\n<p><img src=\"img.png\" alt=\"alt text\" /></p>\n";
    let markdown = html_to_markdown(html).unwrap();
    assert_eq!(markdown_to_html(&markdown), html, "{markdown}");
}

#[test]
fn html_to_wikitext_goes_through_markdown() {
    assert_eq!(
        convert(
            "<h1>T</h1><p>a <b>b</b></p><ul><li>x</li></ul>",
            SourceFormat::Html,
            TargetFormat::Wikitext
        )
        .unwrap(),
        "= T =\n\na '''b'''\n\n* x"
    );
}

#[test]
fn invoke_converts() {
    let response = invoke(
        "convert",
        serde_json::json!({"input": "*a*", "from": "markdown", "to": "html"}),
    )
    .unwrap();
    assert_eq!(response, serde_json::json!({"output": "<p><em>a</em></p>\n"}));
    let response = invoke(
        "convert",
        serde_json::json!({"input": "x", "from": "html", "to": "html"}),
    )
    .unwrap();
    assert_eq!(response, serde_json::json!({"output": "x"}));
}
