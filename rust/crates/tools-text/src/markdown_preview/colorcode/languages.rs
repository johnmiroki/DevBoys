//! The rules, aliases and style dictionaries of ColorCode 2.0.15, extracted from its C# sources.

use super::{Language, Rule, Style};

pub(super) static LANGUAGES: &[Language] = &[
    Language {
        id: "javascript",
        aliases: &["js"],
        rules: &[
            Rule {
                pattern: r#"/\*([^*]|[\r\n]|(\*+([^*/]|[\r\n])))*\*+/"#,
                captures: &[(0, "Comment")],
            },
            Rule {
                pattern: r#"(//.*?)\r?$"#,
                captures: &[(1, "Comment")],
            },
            Rule {
                pattern: r#"'[^\n]*?'"#,
                captures: &[(0, "String")],
            },
            Rule {
                pattern: r#""[^\n]*?""#,
                captures: &[(0, "String")],
            },
            Rule {
                pattern: r#"\b(abstract|boolean|break|byte|case|catch|char|class|const|continue|debugger|default|delete|do|double|else|enum|export|extends|false|final|finally|float|for|function|goto|if|implements|import|in|instanceof|int|interface|long|native|new|null|package|private|protected|public|return|short|static|super|switch|synchronized|this|throw|throws|transient|true|try|typeof|var|void|volatile|while|with)\b"#,
                captures: &[(1, "Keyword")],
            },
        ],
    },
    Language {
        id: "html",
        aliases: &["htm"],
        rules: &[
            Rule {
                pattern: r#"\<![ \r\n\t]*(--([^\-]|[\r\n]|-[^\-])*--[ \r\n\t]*)\>"#,
                captures: &[(0, "HTML Comment")],
            },
            Rule {
                pattern: r#"(?i)(<!)(DOCTYPE)(?:\s+([a-zA-Z0-9]+))*(?:\s+("[^"]*?"))*(>)"#,
                captures: &[
                    (1, "Html Tag Delimiter"),
                    (2, "HTML Element ScopeName"),
                    (3, "HTML Attribute ScopeName"),
                    (4, "HTML Attribute Value"),
                    (5, "Html Tag Delimiter"),
                ],
            },
            Rule {
                pattern: r#"(?xis)(<)
                                          (script)
                                          (?:
                                             [\s\n]+([a-z0-9-_]+)[\s\n]*(=)[\s\n]*([^\s\n"']+?)
                                            |[\s\n]+([a-z0-9-_]+)[\s\n]*(=)[\s\n]*("[^\n]+?")
                                            |[\s\n]+([a-z0-9-_]+)[\s\n]*(=)[\s\n]*('[^\n]+?')
                                            |[\s\n]+([a-z0-9-_]+) )*
                                          [\s\n]*
                                          (>)
                                          (.*?)
                                          (</)(script)(>)"#,
                captures: &[
                    (1, "Html Tag Delimiter"),
                    (2, "HTML Element ScopeName"),
                    (3, "HTML Attribute ScopeName"),
                    (4, "HTML Operator"),
                    (5, "HTML Attribute Value"),
                    (6, "HTML Attribute ScopeName"),
                    (7, "HTML Operator"),
                    (8, "HTML Attribute Value"),
                    (9, "HTML Attribute ScopeName"),
                    (10, "HTML Operator"),
                    (11, "HTML Attribute Value"),
                    (12, "HTML Attribute ScopeName"),
                    (13, "Html Tag Delimiter"),
                    (14, "&javascript"),
                    (15, "Html Tag Delimiter"),
                    (16, "HTML Element ScopeName"),
                    (17, "Html Tag Delimiter"),
                ],
            },
            Rule {
                pattern: r#"(?xis)(</?)
                                          (?: ([a-z][a-z0-9-]*)(:) )*
                                          ([a-z][a-z0-9-_]*)
                                          (?:
                                             [\s\n]+([a-z0-9-_]+)[\s\n]*(=)[\s\n]*([^\s\n"']+?)
                                            |[\s\n]+([a-z0-9-_]+)[\s\n]*(=)[\s\n]*("[^\n]+?")
                                            |[\s\n]+([a-z0-9-_]+)[\s\n]*(=)[\s\n]*('[^\n]+?')
                                            |[\s\n]+([a-z0-9-_]+) )*
                                          [\s\n]*
                                          (/?>)"#,
                captures: &[
                    (1, "Html Tag Delimiter"),
                    (2, "HTML Element ScopeName"),
                    (3, "Html Tag Delimiter"),
                    (4, "HTML Element ScopeName"),
                    (5, "HTML Attribute ScopeName"),
                    (6, "HTML Operator"),
                    (7, "HTML Attribute Value"),
                    (8, "HTML Attribute ScopeName"),
                    (9, "HTML Operator"),
                    (10, "HTML Attribute Value"),
                    (11, "HTML Attribute ScopeName"),
                    (12, "HTML Operator"),
                    (13, "HTML Attribute Value"),
                    (14, "HTML Attribute ScopeName"),
                    (15, "Html Tag Delimiter"),
                ],
            },
            Rule {
                pattern: r#"(?i)&\#?[a-z0-9]+?;"#,
                captures: &[(0, "HTML Entity")],
            },
        ],
    },
    Language {
        id: "c#",
        aliases: &["cs", "c#", "csharp", "cake"],
        rules: &[
            Rule {
                pattern: r#"/\*([^*]|[\r\n]|(\*+([^*/]|[\r\n])))*\*+/"#,
                captures: &[(0, "Comment")],
            },
            Rule {
                pattern: r#"(///)(?:\s*?(<[/a-zA-Z0-9\s"=]+>))*([^\r\n]*)"#,
                captures: &[(1, "XML Doc Tag"), (2, "XML Doc Tag"), (3, "XML Doc Comment")],
            },
            Rule {
                pattern: r#"(//.*?)\r?$"#,
                captures: &[(1, "Comment")],
            },
            Rule {
                pattern: r#"'[^\n]*?(?<!\\)'"#,
                captures: &[(0, "String")],
            },
            Rule {
                pattern: r#"(?s)@"(?:""|.)*?"(?!")"#,
                captures: &[(0, "String (C# @ Verbatim)")],
            },
            Rule {
                pattern: r#"(?s)("[^\n]*?(?<!\\)")"#,
                captures: &[(0, "String")],
            },
            Rule {
                pattern: r#"\[(assembly|module|type|return|param|method|field|property|event):[^\]"]*("[^\n]*?(?<!\\)")?[^\]]*\]"#,
                captures: &[(1, "Keyword"), (2, "String")],
            },
            Rule {
                pattern: r#"^\s*(\#define|\#elif|\#else|\#endif|\#endregion|\#error|\#if|\#line|\#pragma|\#region|\#undef|\#warning).*?$"#,
                captures: &[(1, "Preprocessor Keyword")],
            },
            Rule {
                pattern: r#"\b(abstract|as|ascending|base|bool|break|by|byte|case|catch|char|checked|class|const|continue|decimal|default|delegate|descending|do|double|dynamic|else|enum|equals|event|explicit|extern|false|finally|fixed|float|for|foreach|from|get|goto|group|if|implicit|in|int|into|interface|internal|is|join|let|lock|long|namespace|new|null|object|on|operator|orderby|out|override|params|partial|private|protected|public|readonly|ref|return|sbyte|sealed|select|set|short|sizeof|stackalloc|static|string|struct|switch|this|throw|true|try|typeof|uint|ulong|unchecked|unsafe|ushort|using|var|virtual|void|volatile|where|while|yield|async|await|warning|disable)\b"#,
                captures: &[(1, "Keyword")],
            },
            Rule {
                pattern: r#"\b[0-9]{1,}\b"#,
                captures: &[(0, "Number")],
            },
        ],
    },
    Language {
        id: "vb.net",
        aliases: &["vb.net", "vbnet", "vb", "visualbasic", "visual basic"],
        rules: &[
            Rule {
                pattern: r#"('''[^\n]*?)\r?$"#,
                captures: &[(1, "Comment")],
            },
            Rule {
                pattern: r#"((?:'|REM\s+).*?)\r?$"#,
                captures: &[(1, "Comment")],
            },
            Rule {
                pattern: r#""(?:""|[^"\n])*""#,
                captures: &[(0, "String")],
            },
            Rule {
                pattern: r#"(?:\s|^)(\#End\sRegion|\#Region|\#Const|\#End\sExternalSource|\#ExternalSource|\#If|\#Else|\#End\sIf)(?:\s|\(|\r?$)"#,
                captures: &[(1, "Preprocessor Keyword")],
            },
            Rule {
                pattern: r#"(?i)\b(AddHandler|AddressOf|Aggregate|Alias|All|And|AndAlso|Ansi|Any|As|Ascending|(?<!<)Assembly|Auto|Average|Boolean|By|ByRef|Byte|ByVal|Call|Case|Catch|CBool|CByte|CChar|CDate|CDec|CDbl|Char|CInt|Class|CLng|CObj|Const|Continue|Count|CShort|CSng|CStr|CType|Date|Decimal|Declare|Default|DefaultStyleSheet|Delegate|Descending|Dim|DirectCast|Distinct|Do|Double|Each|Else|ElseIf|End|Enum|Equals|Erase|Error|Event|Exit|Explicit|False|Finally|For|Friend|From|Function|Get|GetType|GoSub|GoTo|Group|Group|Handles|If|Implements|Imports|In|Inherits|Integer|Interface|Into|Is|IsNot|Join|Let|Lib|Like|Long|LongCount|Loop|Max|Me|Min|Mod|Module|MustInherit|MustOverride|My|MyBase|MyClass|Namespace|New|Next|Not|Nothing|NotInheritable|NotOverridable|(?<!\.)Object|Off|On|Option|Optional|Or|Order|OrElse|Overloads|Overridable|Overrides|ParamArray|Partial|Preserve|Private|Property|Protected|Public|RaiseEvent|ReadOnly|ReDim|RemoveHandler|Resume|Return|Select|Set|Shadows|Shared|Short|Single|Skip|Static|Step|Stop|String|Structure|Sub|Sum|SyncLock|Take|Then|Throw|To|True|Try|TypeOf|Unicode|Until|Variant|When|Where|While|With|WithEvents|WriteOnly|Xor|SByte|UInteger|ULong|UShort|Using|CSByte|CUInt|CULng|CUShort|Async|Await)\b"#,
                captures: &[(1, "Keyword")],
            },
        ],
    },
    Language {
        id: "ashx",
        aliases: &[],
        rules: &[
            Rule {
                pattern: "(<%)(--.*?--)(%>)",
                captures: &[
                    (1, "HTML Server-Side Script"),
                    (2, "HTML Comment"),
                    (3, "HTML Server-Side Script"),
                ],
            },
            Rule {
                pattern: r#"(?is)(?<=<%@.+?language="c\#".*?%>)(.*)"#,
                captures: &[(1, "&c#")],
            },
            Rule {
                pattern: r#"(?is)(?<=<%@.+?language="vb".*?%>)(.*)"#,
                captures: &[(1, "&vb.net")],
            },
            Rule {
                pattern: r#"(<%)(@)(?:\s+([a-zA-Z0-9]+))*(?:\s+([a-zA-Z0-9]+)(=)("[^\n]*?"))*\s*?(%>)"#,
                captures: &[
                    (1, "HTML Server-Side Script"),
                    (2, "Html Tag Delimiter"),
                    (3, "HTML Element ScopeName"),
                    (4, "HTML Attribute ScopeName"),
                    (5, "HTML Operator"),
                    (6, "HTML Attribute Value"),
                    (7, "HTML Server-Side Script"),
                ],
            },
        ],
    },
    Language {
        id: "asax",
        aliases: &[],
        rules: &[
            Rule {
                pattern: "(<%)(--.*?--)(%>)",
                captures: &[
                    (1, "HTML Server-Side Script"),
                    (2, "HTML Comment"),
                    (3, "HTML Server-Side Script"),
                ],
            },
            Rule {
                pattern: r#"(?is)(?<=<%@.+?language="c\#".*?%>.*?<script.*?runat="server">)(.*)(?=</script>)"#,
                captures: &[(1, "&c#")],
            },
            Rule {
                pattern: r#"(?is)(?<=<%@.+?language="vb".*?%>.*?<script.*?runat="server">)(.*)(?=</script>)"#,
                captures: &[(1, "&vb.net")],
            },
            Rule {
                pattern: r#"(?xi)(</?)
                                         (?: ([a-z][a-z0-9-]*)(:) )*
                                         ([a-z][a-z0-9-_]*)
                                         (?:
                                            [\s\n]+([a-z0-9-_]+)[\s\n]*(=)[\s\n]*([^\s\n"']+?)
                                           |[\s\n]+([a-z0-9-_]+)[\s\n]*(=)[\s\n]*("[^\n]+?")
                                           |[\s\n]+([a-z0-9-_]+)[\s\n]*(=)[\s\n]*('[^\n]+?')
                                           |[\s\n]+([a-z0-9-_]+) )*
                                         [\s\n]*
                                         (/?>)"#,
                captures: &[
                    (1, "Html Tag Delimiter"),
                    (2, "HTML Element ScopeName"),
                    (3, "Html Tag Delimiter"),
                    (4, "HTML Element ScopeName"),
                    (5, "HTML Attribute ScopeName"),
                    (6, "HTML Operator"),
                    (7, "HTML Attribute Value"),
                    (8, "HTML Attribute ScopeName"),
                    (9, "HTML Operator"),
                    (10, "HTML Attribute Value"),
                    (11, "HTML Attribute ScopeName"),
                    (12, "HTML Operator"),
                    (13, "HTML Attribute Value"),
                    (14, "HTML Attribute ScopeName"),
                    (15, "Html Tag Delimiter"),
                ],
            },
            Rule {
                pattern: r#"(<%)(@)(?:\s+([a-zA-Z0-9]+))*(?:\s+([a-zA-Z0-9]+)(=)("[^\n]*?"))*\s*?(%>)"#,
                captures: &[
                    (1, "HTML Server-Side Script"),
                    (2, "Html Tag Delimiter"),
                    (3, "HTML Element ScopeName"),
                    (4, "HTML Attribute ScopeName"),
                    (5, "HTML Operator"),
                    (6, "HTML Attribute Value"),
                    (7, "HTML Server-Side Script"),
                ],
            },
        ],
    },
    Language {
        id: "aspx",
        aliases: &[],
        rules: &[
            Rule {
                pattern: "(?s)(<%)(--.*?--)(%>)",
                captures: &[
                    (1, "HTML Server-Side Script"),
                    (2, "HTML Comment"),
                    (3, "HTML Server-Side Script"),
                ],
            },
            Rule {
                pattern: "(?s)<!--.*?-->",
                captures: &[(0, "HTML Comment")],
            },
            Rule {
                pattern: r#"(?i)(<%)(@)(?:\s+([a-z0-9]+))*(?:\s+([a-z0-9]+)(=)("[^\n]*?"))*\s*?(%>)"#,
                captures: &[
                    (1, "HTML Server-Side Script"),
                    (2, "Html Tag Delimiter"),
                    (3, "HTML Element ScopeName"),
                    (4, "HTML Attribute ScopeName"),
                    (5, "HTML Operator"),
                    (6, "HTML Attribute Value"),
                    (7, "HTML Server-Side Script"),
                ],
            },
            Rule {
                pattern: "(?s)(?:(<%=|<%)(?!=|@|--))(?:.*?)(%>)",
                captures: &[(1, "HTML Server-Side Script"), (2, "HTML Server-Side Script")],
            },
            Rule {
                pattern: r#"(?is)(<!)(DOCTYPE)(?:\s+([a-z0-9]+))*(?:\s+("[^"]*?"))*(>)"#,
                captures: &[
                    (1, "Html Tag Delimiter"),
                    (2, "HTML Element ScopeName"),
                    (3, "HTML Attribute ScopeName"),
                    (4, "HTML Attribute Value"),
                    (5, "Html Tag Delimiter"),
                ],
            },
            Rule {
                pattern: r#"(?xs)(<)(script)
                                        (?:[\s\n]+([a-z0-9-_]+)[\s\n]*(=)[\s\n]*([^\s\n"']+?)
                                           |[\s\n]+([a-z0-9-_]+)[\s\n]*(=)[\s\n]*("[^\n]+?")
                                           |[\s\n]+([a-z0-9-_]+)[\s\n]*(=)[\s\n]*('[^\n]+?')
                                           |[\s\n]+([a-z0-9-_]+) )*[\s\n]+(type|language)[\s\n]*(=)[\s\n]*("[^
]*javascript")(?:[\s\n]+([a-z0-9-_]+)[\s\n]*(=)[\s\n]*([^\s\n"']+?)
                                           |[\s\n]+([a-z0-9-_]+)[\s\n]*(=)[\s\n]*("[^\n]+?")
                                           |[\s\n]+([a-z0-9-_]+)[\s\n]*(=)[\s\n]*('[^\n]+?')
                                           |[\s\n]+([a-z0-9-_]+) )*[\s\n]*(>)
                                        (.*?)
                                        (</)(script)(>)"#,
                captures: &[
                    (1, "Html Tag Delimiter"),
                    (2, "HTML Element ScopeName"),
                    (3, "HTML Attribute ScopeName"),
                    (4, "HTML Operator"),
                    (5, "HTML Attribute Value"),
                    (6, "HTML Attribute ScopeName"),
                    (7, "HTML Operator"),
                    (8, "HTML Attribute Value"),
                    (9, "HTML Attribute ScopeName"),
                    (10, "HTML Operator"),
                    (11, "HTML Attribute Value"),
                    (12, "HTML Attribute ScopeName"),
                    (13, "HTML Attribute ScopeName"),
                    (14, "HTML Operator"),
                    (15, "HTML Attribute Value"),
                    (16, "HTML Attribute ScopeName"),
                    (17, "HTML Operator"),
                    (18, "HTML Attribute Value"),
                    (19, "HTML Attribute ScopeName"),
                    (20, "HTML Operator"),
                    (21, "HTML Attribute Value"),
                    (22, "HTML Attribute ScopeName"),
                    (23, "HTML Operator"),
                    (24, "HTML Attribute Value"),
                    (25, "HTML Attribute ScopeName"),
                    (26, "Html Tag Delimiter"),
                    (27, "&javascript"),
                    (28, "Html Tag Delimiter"),
                    (29, "HTML Element ScopeName"),
                    (30, "Html Tag Delimiter"),
                ],
            },
            Rule {
                pattern: r#"(?xi)(</?)
                                         (?: ([a-z][a-z0-9-]*)(:) )*
                                         ([a-z][a-z0-9-_]*)
                                         (?:
                                            [\s\n]+([a-z0-9-_]+)[\s\n]*(=)[\s\n]*([^\s\n"']+?)
                                           |[\s\n]+([a-z0-9-_]+)[\s\n]*(=)[\s\n]*("[^\n]+?")
                                           |[\s\n]+([a-z0-9-_]+)[\s\n]*(=)[\s\n]*('[^\n]+?')
                                           |[\s\n]+([a-z0-9-_]+) )*
                                         [\s\n]*
                                         (/?>)"#,
                captures: &[
                    (1, "Html Tag Delimiter"),
                    (2, "HTML Element ScopeName"),
                    (3, "Html Tag Delimiter"),
                    (4, "HTML Element ScopeName"),
                    (5, "HTML Attribute ScopeName"),
                    (6, "HTML Operator"),
                    (7, "HTML Attribute Value"),
                    (8, "HTML Attribute ScopeName"),
                    (9, "HTML Operator"),
                    (10, "HTML Attribute Value"),
                    (11, "HTML Attribute ScopeName"),
                    (12, "HTML Operator"),
                    (13, "HTML Attribute Value"),
                    (14, "HTML Attribute ScopeName"),
                    (15, "Html Tag Delimiter"),
                ],
            },
            Rule {
                pattern: "(?i)&[a-z0-9]+?;",
                captures: &[(0, "HTML Entity")],
            },
        ],
    },
    Language {
        id: "aspx(c#)",
        aliases: &["aspx-cs", "aspx (cs)", "aspx(cs)"],
        rules: &[
            Rule {
                pattern: "(?s)(<%)(--.*?--)(%>)",
                captures: &[
                    (1, "HTML Server-Side Script"),
                    (2, "HTML Comment"),
                    (3, "HTML Server-Side Script"),
                ],
            },
            Rule {
                pattern: "(?s)<!--.*-->",
                captures: &[(0, "HTML Comment")],
            },
            Rule {
                pattern: r#"(?i)(<%)(@)(?:\s+([a-z0-9]+))*(?:\s+([a-z0-9]+)\s*(=)\s*("[^\n]*?"))*\s*?(%>)"#,
                captures: &[
                    (1, "HTML Server-Side Script"),
                    (2, "Html Tag Delimiter"),
                    (3, "HTML Element ScopeName"),
                    (4, "HTML Attribute ScopeName"),
                    (5, "HTML Operator"),
                    (6, "HTML Attribute Value"),
                    (7, "HTML Server-Side Script"),
                ],
            },
            Rule {
                pattern: "(?s)(?:(<%=|<%)(?!=|@|--))(.*?)(%>)",
                captures: &[
                    (1, "HTML Server-Side Script"),
                    (2, "&c#"),
                    (3, "HTML Server-Side Script"),
                ],
            },
            Rule {
                pattern: r#"(?xs)(<)(script)
                                        (?:[\s\n]+([a-z0-9-_]+)[\s\n]*(=)[\s\n]*([^\s\n"']+?)
                                           |[\s\n]+([a-z0-9-_]+)[\s\n]*(=)[\s\n]*("[^\n]+?")
                                           |[\s\n]+([a-z0-9-_]+)[\s\n]*(=)[\s\n]*('[^\n]+?')
                                           |[\s\n]+([a-z0-9-_]+) )*[\s\n]+(runat)[\s\n]*(=)[\s\n]*("server")(?:[\s\n]+([a-z0-9-_]+)[\s\n]*(=)[\s\n]*([^\s\n"']+?)
                                           |[\s\n]+([a-z0-9-_]+)[\s\n]*(=)[\s\n]*("[^\n]+?")
                                           |[\s\n]+([a-z0-9-_]+)[\s\n]*(=)[\s\n]*('[^\n]+?')
                                           |[\s\n]+([a-z0-9-_]+) )*[\s\n]*(>)
                                        (.*?)
                                        (</)(script)(>)"#,
                captures: &[
                    (1, "Html Tag Delimiter"),
                    (2, "HTML Element ScopeName"),
                    (3, "HTML Attribute ScopeName"),
                    (4, "HTML Operator"),
                    (5, "HTML Attribute Value"),
                    (6, "HTML Attribute ScopeName"),
                    (7, "HTML Operator"),
                    (8, "HTML Attribute Value"),
                    (9, "HTML Attribute ScopeName"),
                    (10, "HTML Operator"),
                    (11, "HTML Attribute Value"),
                    (12, "HTML Attribute ScopeName"),
                    (13, "HTML Attribute ScopeName"),
                    (14, "HTML Operator"),
                    (15, "HTML Attribute Value"),
                    (16, "HTML Attribute ScopeName"),
                    (17, "HTML Operator"),
                    (18, "HTML Attribute Value"),
                    (19, "HTML Attribute ScopeName"),
                    (20, "HTML Operator"),
                    (21, "HTML Attribute Value"),
                    (22, "HTML Attribute ScopeName"),
                    (23, "HTML Operator"),
                    (24, "HTML Attribute Value"),
                    (25, "HTML Attribute ScopeName"),
                    (26, "Html Tag Delimiter"),
                    (27, "&c#"),
                    (28, "Html Tag Delimiter"),
                    (29, "HTML Element ScopeName"),
                    (30, "Html Tag Delimiter"),
                ],
            },
            Rule {
                pattern: r#"(?i)(<!)(DOCTYPE)(?:\s+([a-zA-Z0-9]+))*(?:\s+("[^"]*?"))*(>)"#,
                captures: &[
                    (1, "Html Tag Delimiter"),
                    (2, "HTML Element ScopeName"),
                    (3, "HTML Attribute ScopeName"),
                    (4, "HTML Attribute Value"),
                    (5, "Html Tag Delimiter"),
                ],
            },
            Rule {
                pattern: r#"(?xs)(<)(script)
                                        (?:[\s\n]+([a-z0-9-_]+)[\s\n]*(=)[\s\n]*([^\s\n"']+?)
                                           |[\s\n]+([a-z0-9-_]+)[\s\n]*(=)[\s\n]*("[^\n]+?")
                                           |[\s\n]+([a-z0-9-_]+)[\s\n]*(=)[\s\n]*('[^\n]+?')
                                           |[\s\n]+([a-z0-9-_]+) )*[\s\n]+(type|language)[\s\n]*(=)[\s\n]*("[^
]*javascript")(?:[\s\n]+([a-z0-9-_]+)[\s\n]*(=)[\s\n]*([^\s\n"']+?)
                                           |[\s\n]+([a-z0-9-_]+)[\s\n]*(=)[\s\n]*("[^\n]+?")
                                           |[\s\n]+([a-z0-9-_]+)[\s\n]*(=)[\s\n]*('[^\n]+?')
                                           |[\s\n]+([a-z0-9-_]+) )*[\s\n]*(>)
                                        (.*?)
                                        (</)(script)(>)"#,
                captures: &[
                    (1, "Html Tag Delimiter"),
                    (2, "HTML Element ScopeName"),
                    (3, "HTML Attribute ScopeName"),
                    (4, "HTML Operator"),
                    (5, "HTML Attribute Value"),
                    (6, "HTML Attribute ScopeName"),
                    (7, "HTML Operator"),
                    (8, "HTML Attribute Value"),
                    (9, "HTML Attribute ScopeName"),
                    (10, "HTML Operator"),
                    (11, "HTML Attribute Value"),
                    (12, "HTML Attribute ScopeName"),
                    (13, "HTML Attribute ScopeName"),
                    (14, "HTML Operator"),
                    (15, "HTML Attribute Value"),
                    (16, "HTML Attribute ScopeName"),
                    (17, "HTML Operator"),
                    (18, "HTML Attribute Value"),
                    (19, "HTML Attribute ScopeName"),
                    (20, "HTML Operator"),
                    (21, "HTML Attribute Value"),
                    (22, "HTML Attribute ScopeName"),
                    (23, "HTML Operator"),
                    (24, "HTML Attribute Value"),
                    (25, "HTML Attribute ScopeName"),
                    (26, "Html Tag Delimiter"),
                    (27, "&javascript"),
                    (28, "Html Tag Delimiter"),
                    (29, "HTML Element ScopeName"),
                    (30, "Html Tag Delimiter"),
                ],
            },
            Rule {
                pattern: r#"(?xis)(</?)
                                          (?: ([a-z][a-z0-9-]*)(:) )*
                                          ([a-z][a-z0-9-_]*)
                                          (?:
                                             [\s\n]+([a-z0-9-_]+)[\s\n]*(=)[\s\n]*([^\s\n"']+?)
                                            |[\s\n]+([a-z0-9-_]+)[\s\n]*(=)[\s\n]*("[^\n]+?")
                                            |[\s\n]+([a-z0-9-_]+)[\s\n]*(=)[\s\n]*('[^\n]+?')
                                            |[\s\n]+([a-z0-9-_]+) )*
                                          [\s\n]*
                                          (/?>)"#,
                captures: &[
                    (1, "Html Tag Delimiter"),
                    (2, "HTML Element ScopeName"),
                    (3, "Html Tag Delimiter"),
                    (4, "HTML Element ScopeName"),
                    (5, "HTML Attribute ScopeName"),
                    (6, "HTML Operator"),
                    (7, "HTML Attribute Value"),
                    (8, "HTML Attribute ScopeName"),
                    (9, "HTML Operator"),
                    (10, "HTML Attribute Value"),
                    (11, "HTML Attribute ScopeName"),
                    (12, "HTML Operator"),
                    (13, "HTML Attribute Value"),
                    (14, "HTML Attribute ScopeName"),
                    (15, "Html Tag Delimiter"),
                ],
            },
            Rule {
                pattern: r#"(?i)&\#?[a-z0-9]+?;"#,
                captures: &[(0, "HTML Entity")],
            },
        ],
    },
    Language {
        id: "aspx(vb.net)",
        aliases: &["aspx-vb", "aspx (vb.net)", "aspx(vb.net)"],
        rules: &[
            Rule {
                pattern: "(?s)(<%)(--.*?--)(%>)",
                captures: &[
                    (1, "HTML Server-Side Script"),
                    (2, "HTML Comment"),
                    (3, "HTML Server-Side Script"),
                ],
            },
            Rule {
                pattern: "(?s)<!--.*-->",
                captures: &[(0, "HTML Comment")],
            },
            Rule {
                pattern: r#"(?i)(<%)(@)(?:\s+([a-z0-9]+))*(?:\s+([a-z0-9]+)\s*(=)\s*("[^\n]*?"))*\s*?(%>)"#,
                captures: &[
                    (1, "HTML Server-Side Script"),
                    (2, "Html Tag Delimiter"),
                    (3, "HTML Element ScopeName"),
                    (4, "HTML Attribute ScopeName"),
                    (5, "HTML Operator"),
                    (6, "HTML Attribute Value"),
                    (7, "HTML Server-Side Script"),
                ],
            },
            Rule {
                pattern: "(?s)(?:(<%=|<%)(?!=|@|--))(.*?)(%>)",
                captures: &[
                    (1, "HTML Server-Side Script"),
                    (2, "&vb.net"),
                    (3, "HTML Server-Side Script"),
                ],
            },
            Rule {
                pattern: r#"(?xs)(<)(script)
                                        (?:[\s\n]+([a-z0-9-_]+)[\s\n]*(=)[\s\n]*([^\s\n"']+?)
                                           |[\s\n]+([a-z0-9-_]+)[\s\n]*(=)[\s\n]*("[^\n]+?")
                                           |[\s\n]+([a-z0-9-_]+)[\s\n]*(=)[\s\n]*('[^\n]+?')
                                           |[\s\n]+([a-z0-9-_]+) )*[\s\n]+(runat)[\s\n]*(=)[\s\n]*("server")(?:[\s\n]+([a-z0-9-_]+)[\s\n]*(=)[\s\n]*([^\s\n"']+?)
                                           |[\s\n]+([a-z0-9-_]+)[\s\n]*(=)[\s\n]*("[^\n]+?")
                                           |[\s\n]+([a-z0-9-_]+)[\s\n]*(=)[\s\n]*('[^\n]+?')
                                           |[\s\n]+([a-z0-9-_]+) )*[\s\n]*(>)
                                        (.*?)
                                        (</)(script)(>)"#,
                captures: &[
                    (1, "Html Tag Delimiter"),
                    (2, "HTML Element ScopeName"),
                    (3, "HTML Attribute ScopeName"),
                    (4, "HTML Operator"),
                    (5, "HTML Attribute Value"),
                    (6, "HTML Attribute ScopeName"),
                    (7, "HTML Operator"),
                    (8, "HTML Attribute Value"),
                    (9, "HTML Attribute ScopeName"),
                    (10, "HTML Operator"),
                    (11, "HTML Attribute Value"),
                    (12, "HTML Attribute ScopeName"),
                    (13, "HTML Attribute ScopeName"),
                    (14, "HTML Operator"),
                    (15, "HTML Attribute Value"),
                    (16, "HTML Attribute ScopeName"),
                    (17, "HTML Operator"),
                    (18, "HTML Attribute Value"),
                    (19, "HTML Attribute ScopeName"),
                    (20, "HTML Operator"),
                    (21, "HTML Attribute Value"),
                    (22, "HTML Attribute ScopeName"),
                    (23, "HTML Operator"),
                    (24, "HTML Attribute Value"),
                    (25, "HTML Attribute ScopeName"),
                    (26, "Html Tag Delimiter"),
                    (27, "&vb.net"),
                    (28, "Html Tag Delimiter"),
                    (29, "HTML Element ScopeName"),
                    (30, "Html Tag Delimiter"),
                ],
            },
            Rule {
                pattern: r#"(?i)(<!)(DOCTYPE)(?:\s+([a-zA-Z0-9]+))*(?:\s+("[^"]*?"))*(>)"#,
                captures: &[
                    (1, "Html Tag Delimiter"),
                    (2, "HTML Element ScopeName"),
                    (3, "HTML Attribute ScopeName"),
                    (4, "HTML Attribute Value"),
                    (5, "Html Tag Delimiter"),
                ],
            },
            Rule {
                pattern: r#"(?xs)(<)(script)
                                        (?:[\s\n]+([a-z0-9-_]+)[\s\n]*(=)[\s\n]*([^\s\n"']+?)
                                           |[\s\n]+([a-z0-9-_]+)[\s\n]*(=)[\s\n]*("[^\n]+?")
                                           |[\s\n]+([a-z0-9-_]+)[\s\n]*(=)[\s\n]*('[^\n]+?')
                                           |[\s\n]+([a-z0-9-_]+) )*[\s\n]+(type|language)[\s\n]*(=)[\s\n]*("[^
]*javascript")(?:[\s\n]+([a-z0-9-_]+)[\s\n]*(=)[\s\n]*([^\s\n"']+?)
                                           |[\s\n]+([a-z0-9-_]+)[\s\n]*(=)[\s\n]*("[^\n]+?")
                                           |[\s\n]+([a-z0-9-_]+)[\s\n]*(=)[\s\n]*('[^\n]+?')
                                           |[\s\n]+([a-z0-9-_]+) )*[\s\n]*(>)
                                        (.*?)
                                        (</)(script)(>)"#,
                captures: &[
                    (1, "Html Tag Delimiter"),
                    (2, "HTML Element ScopeName"),
                    (3, "HTML Attribute ScopeName"),
                    (4, "HTML Operator"),
                    (5, "HTML Attribute Value"),
                    (6, "HTML Attribute ScopeName"),
                    (7, "HTML Operator"),
                    (8, "HTML Attribute Value"),
                    (9, "HTML Attribute ScopeName"),
                    (10, "HTML Operator"),
                    (11, "HTML Attribute Value"),
                    (12, "HTML Attribute ScopeName"),
                    (13, "HTML Attribute ScopeName"),
                    (14, "HTML Operator"),
                    (15, "HTML Attribute Value"),
                    (16, "HTML Attribute ScopeName"),
                    (17, "HTML Operator"),
                    (18, "HTML Attribute Value"),
                    (19, "HTML Attribute ScopeName"),
                    (20, "HTML Operator"),
                    (21, "HTML Attribute Value"),
                    (22, "HTML Attribute ScopeName"),
                    (23, "HTML Operator"),
                    (24, "HTML Attribute Value"),
                    (25, "HTML Attribute ScopeName"),
                    (26, "Html Tag Delimiter"),
                    (27, "&javascript"),
                    (28, "Html Tag Delimiter"),
                    (29, "HTML Element ScopeName"),
                    (30, "Html Tag Delimiter"),
                ],
            },
            Rule {
                pattern: r#"(?xis)(</?)
                                          (?: ([a-z][a-z0-9-]*)(:) )*
                                          ([a-z][a-z0-9-_]*)
                                          (?:
                                             [\s\n]+([a-z0-9-_]+)[\s\n]*(=)[\s\n]*(?:'(<%\#)(.+?)(%>)')
                                            |[\s\n]+([a-z0-9-_]+)[\s\n]*(=)[\s\n]*(?:"(<%\#)(.+?)(%>)")
                                            |[\s\n]+([a-z0-9-_]+)[\s\n]*(=)[\s\n]*([^\s\n"']+?)
                                            |[\s\n]+([a-z0-9-_]+)[\s\n]*(=)[\s\n]*("[^\n]+?")
                                            |[\s\n]+([a-z0-9-_]+)[\s\n]*(=)[\s\n]*('[^\n]+?')
                                            |[\s\n]+([a-z0-9-_]+) )*
                                          [\s\n]*
                                          (/?>)"#,
                captures: &[
                    (1, "Html Tag Delimiter"),
                    (2, "HTML Element ScopeName"),
                    (3, "Html Tag Delimiter"),
                    (4, "HTML Element ScopeName"),
                    (5, "HTML Attribute ScopeName"),
                    (6, "HTML Operator"),
                    (7, "HTML Server-Side Script"),
                    (8, "&vb.net"),
                    (9, "HTML Server-Side Script"),
                    (10, "HTML Attribute ScopeName"),
                    (11, "HTML Operator"),
                    (12, "HTML Server-Side Script"),
                    (13, "&vb.net"),
                    (14, "HTML Server-Side Script"),
                    (15, "HTML Attribute ScopeName"),
                    (16, "HTML Operator"),
                    (17, "HTML Attribute Value"),
                    (18, "HTML Attribute ScopeName"),
                    (19, "HTML Operator"),
                    (20, "HTML Attribute Value"),
                    (21, "HTML Attribute ScopeName"),
                    (22, "HTML Operator"),
                    (23, "HTML Attribute Value"),
                    (24, "HTML Attribute ScopeName"),
                    (25, "Html Tag Delimiter"),
                ],
            },
            Rule {
                pattern: r#"(?i)&\#?[a-z0-9]+?;"#,
                captures: &[(0, "HTML Entity")],
            },
        ],
    },
    Language {
        id: "sql",
        aliases: &[],
        rules: &[
            Rule {
                pattern: r#"(?s)/\*.*?\*/"#,
                captures: &[(0, "Comment")],
            },
            Rule {
                pattern: r#"(--.*?)\r?$"#,
                captures: &[(1, "Comment")],
            },
            Rule {
                pattern: r#"'(?>[^\']*)'"#,
                captures: &[(0, "String")],
            },
            Rule {
                pattern: r#""(?>[^\"]*)""#,
                captures: &[(0, "String")],
            },
            Rule {
                pattern: r#"\[(?>[^\]]*)]"#,
                captures: &[],
            },
            Rule {
                pattern: r#"(?i)\b(?<![.@"])(ADA|ADD|AFTER|ALL|ALTER|AND|ANY|AS|ASC|AT|AUTHORIZATION|AUTO|BACKUP|BEGIN|BETWEEN|BINARY|BIT|BIT_LENGTH|BREAK|BROWSE|BULK|BY|CASCADE|CASE|CHAR|CHARACTER|CHARACTER_LENGTH|CHAR_LENGTH|CHECK|CHECKPOINT|CHECKSUM_AGG|CLOSE|CLUSTERED|COLLATE|COL_LENGTH|COL_NAME|COLUMN|COLUMNPROPERTY|COMMIT|COMPUTE|CONNECT|CONNECTION|CONSTRAINT|CONTAINS|CONTAINSTABLE|CONTINUE|CREATE|CROSS|CUBE|CURRENT|CURRENT_DATE|CURRENT_TIME|CURSOR|DATABASE|DATABASEPROPERTY|DATE|DATETIME|DBCC|DEALLOCATE|DEC|DECIMAL|DECLARE|DEFAULT|DEFERRED|DELETE|DENY|DESC|DISK|DISTINCT|DISTRIBUTED|DOUBLE|DROP|DUMMY|DUMP|ELSE|ENCRYPTION|END-EXEC|END|ERRLVL|ESCAPE|EXCEPT|EXEC|EXECUTE|EXISTS|EXIT|EXTERNAL|EXTRACT|FALSE|FETCH|FILE|FILE_ID|FILE_NAME|FILEGROUP_ID|FILEGROUP_NAME|FILEGROUPPROPERTY|FILEPROPERTY|FILLFACTOR|FIRST|FLOAT|FOR|FOREIGN|FORTRAN|FREE|FREETEXT|FREETEXTTABLE|FROM|FULL|FULLTEXTCATALOGPROPERTY|FULLTEXTSERVICEPROPERTY|FUNCTION|GLOBAL|GOTO|GRANT|GROUP|HAVING|HOLDLOCK|HOUR|IDENTITY|IDENTITYCOL|IDENTITY_INSERT|IF|IGNORE|IMAGE|IMMEDIATE|IN|INCLUDE|INDEX|INDEX_COL|INDEXKEY_PROPERTY|INDEXPROPERTY|INNER|INSENSITIVE|INSERT|INSTEAD|INT|INTEGER|INTERSECT|INTO|IS|ISOLATION|JOIN|KEY|KILL|LANGUAGE|LAST|LEFT|LEVEL|LIKE|LINENO|LOAD|LOCAL|MINUTE|MODIFY|MONEY|NAME|NATIONAL|NCHAR|NEXT|NOCHECK|NONCLUSTERED|NOCOUNT|NONE|NOT|NULL|NUMERIC|NVARCHAR|OBJECT_ID|OBJECT_NAME|OBJECTPROPERTY|OCTET_LENGTH|OF|OFF|OFFSETS|ON|ONLY|OPEN|OPENDATASOURCE|OPENQUERY|OPENROWSET|OPENXML|OPTION|OR|ORDER|OUTER|OUTPUT|OVER|OVERLAPS|PARTIAL|PASCAL|PERCENT|PLAN|POSITION|PRECISION|PREPARE|PRIMARY|PRINT|PRIOR|PRIVILEGES|PROC|PROCEDURE|PUBLIC|RAISERROR|READ|READTEXT|REAL|RECONFIGURE|REFERENCES|REPLICATION|RESTORE|RESTRICT|RETURN|RETURNS|REVERT|REVOKE|RIGHT|ROLLBACK|ROLLUP|ROWCOUNT|ROWGUIDCOL|ROWS|RULE|SAVE|SCHEMA|SCROLL|SECOND|SECTION|SELECT|SEQUENCE|SET|SETUSER|SHUTDOWN|SIZE|SMALLINT|SMALLMONEY|SOME|SQLCA|SQLERROR|SQUARE|STATISTICS|TABLE|TEMPORARY|TEXT|TEXTPTR|TEXTSIZE|TEXTVALID|THEN|TIME|TIMESTAMP|TO|TOP|TRAN|TRANSACTION|TRANSLATION|TRIGGER|TRUE|TRUNCATE|TSEQUAL|TYPEPROPERTY|UNION|UNIQUE|UPDATE|UPDATETEXT|USE|VALUES|VARCHAR|VARYING|VIEW|WAITFOR|WHEN|WHERE|WHILE|WITH|WORK|WRITETEXT|IS_MEMBER|IS_SRVROLEMEMBER|PERMISSIONS|SUSER_SID|SUSER_SNAME|SYSNAME|UNIQUEIDENTIFIER|USER_ID|VARBINARY|ABSOLUTE|DATEPART|DATEDIFF|WEEK|WEEKDAY|MILLISECOND|GETUTCDATE|DATENAME|DATEADD|BIGINT|TINYINT|SMALLDATETIME|NTEXT|XML|ASSEMBLY|AGGREGATE|TYPE)\b"#,
                captures: &[(1, "Keyword")],
            },
            Rule {
                pattern: r#"(?i)\b(?<![.@"])(ABS|ACOS|APP_NAME|ASCII|ASIN|ATAN|ATN2|AVG|BINARY_CHECKSUM|CAST|CEILING|CHARINDEX|CHECKSUM|CONVERT|COALESCE|COLLATIONPROPERTY|COLUMNS_UPDATED|COUNT|COS|COT|COUNT_BIG|CURRENT_TIMESTAMP|CURRENT_USER|CURSOR_STATUS|DATALENGTH|DAY|DB_ID|DB_NAME|DEGREES|DIFFERENCE|ERROR_LINE|ERROR_MESSAGE|ERROR_NUMBER|ERROR_PROCEDURE|ERROR_SEVERITY|ERROR_STATE|EXP|FLOOR|FORMATMESSAGE|GETANSINULL|GETDATE|GROUPING|HOST_ID|HOST_NAME|IDENT_CURRENT|IDENT_INCR|IDENT_SEED|ISDATE|ISNULL|ISNUMERIC|LEN|LOG|LOG10|LOWER|LTRIM|MAX|MIN|MONTH|NEWID|NULLIF|PARSENAME|PATINDEX|PI|POWER|ORIGINAL_LOGIN|QUOTENAME|UNICODE|ROW_NUMBER|RADIANS|RAND|ROUND|RTRIM|REPLACE|REPLICATE|REVERSE|SCOPE_IDENTITY|SOUNDEX|STR|STUFF|SERVERPROPERTY|SESSIONPROPERTY|SESSION_USER|SIGN|SIN|SPACE|STATS_DATE|STDEV|STDEVP|SQRT|SUBSTRING|SUM|SUSER_NAME|SQL_VARIANT|SQL_VARIANT_PROPERTY|SYSTEM_USER|TAN|UPPER|USER|USER_NAME|VAR|VARP|XACT_STATE|YEAR)\b"#,
                captures: &[(1, "SQL System Function")],
            },
            Rule {
                pattern: r#"(?i)\B(@@(?:ERROR|IDENTITY|ROWCOUNT|TRANCOUNT|FETCH_STATUS))\b"#,
                captures: &[(1, "SQL System Function")],
            },
        ],
    },
    Language {
        id: "xml",
        aliases: &["xaml", "axml"],
        rules: &[
            Rule {
                pattern: r#"\<![ \r\n\t]*(--([^\-]|[\r\n]|-[^\-])*--[ \r\n\t]*)\>"#,
                captures: &[(0, "HTML Comment")],
            },
            Rule {
                pattern: r#"(?i)(<!)(doctype)(?:\s+([a-z0-9]+))*(?:\s+(")([^\n]*?)("))*(>)"#,
                captures: &[
                    (1, "XML Delimiter"),
                    (2, "XML Name"),
                    (3, "XML Attribute"),
                    (4, "XML Attribute Quotes"),
                    (5, "XML Attribute Value"),
                    (6, "XML Attribute Quotes"),
                    (7, "XML Delimiter"),
                ],
            },
            Rule {
                pattern: r#"(?i)(<\?)(xml-stylesheet)((?:\s+[a-z0-9]+="[^\n"]*")*(?:\s+[a-z0-9]+=\'[^\n\']*\')*\s*?)(\?>)"#,
                captures: &[
                    (1, "XML Delimiter"),
                    (2, "XML Name"),
                    (3, "XML Doc Tag"),
                    (4, "XML Delimiter"),
                ],
            },
            Rule {
                pattern: r#"(?i)(<\?)([a-z][a-z0-9-]*)(?:\s+([a-z0-9]+)(=)(")([^\n]*?)("))*(?:\s+([a-z0-9]+)(=)(\')([^\n]*?)(\'))*\s*?(\?>)"#,
                captures: &[
                    (1, "XML Delimiter"),
                    (2, "XML Name"),
                    (3, "XML Attribute"),
                    (4, "XML Delimiter"),
                    (5, "XML Attribute Quotes"),
                    (6, "XML Attribute Value"),
                    (7, "XML Attribute Quotes"),
                    (8, "XML Attribute"),
                    (9, "XML Delimiter"),
                    (10, "XML Attribute Quotes"),
                    (11, "XML Attribute Value"),
                    (12, "XML Attribute Quotes"),
                    (13, "XML Delimiter"),
                ],
            },
            Rule {
                pattern: r#"(?xi)(</?)
                                          (?: ([a-z][a-z0-9-]*)(:) )*
                                          ([a-z][a-z0-9-_\.]*)
                                          (?:
                                            |[\s\n]+([a-z0-9-_\.:]+)[\s\n]*(=)[\s\n]*(")([^\n]+?)(")
                                            |[\s\n]+([a-z0-9-_\.:]+)[\s\n]*(=)[\s\n]*(')([^\n]+?)(')
                                            |[\s\n]+([a-z0-9-_\.:]+) )*
                                          [\s\n]*
                                          (/?>)"#,
                captures: &[
                    (1, "XML Delimiter"),
                    (2, "XML Name"),
                    (3, "XML Delimiter"),
                    (4, "XML Name"),
                    (5, "XML Attribute"),
                    (6, "XML Delimiter"),
                    (7, "XML Attribute Quotes"),
                    (8, "XML Attribute Value"),
                    (9, "XML Attribute Quotes"),
                    (10, "XML Attribute"),
                    (11, "XML Delimiter"),
                    (12, "XML Attribute Quotes"),
                    (13, "XML Attribute Value"),
                    (14, "XML Attribute Quotes"),
                    (15, "XML Attribute"),
                    (16, "XML Delimiter"),
                ],
            },
            Rule {
                pattern: "(?i)&[a-z0-9]+?;",
                captures: &[(0, "XML Attribute")],
            },
            Rule {
                pattern: r#"(?s)(<!\[CDATA\[)(.*?)(\]\]>)"#,
                captures: &[(1, "XML Delimiter"), (2, "XML CData Section"), (3, "XML Delimiter")],
            },
        ],
    },
    Language {
        id: "php",
        aliases: &["php3", "php4", "php5"],
        rules: &[
            Rule {
                pattern: r#"/\*([^*]|[\r\n]|(\*+([^*/]|[\r\n])))*\*+/"#,
                captures: &[(0, "Comment")],
            },
            Rule {
                pattern: r#"(//.*?)\r?$"#,
                captures: &[(1, "Comment")],
            },
            Rule {
                pattern: r#"(#.*?)\r?$"#,
                captures: &[(1, "Comment")],
            },
            Rule {
                pattern: r#"'[^\n]*?(?<!\\)'"#,
                captures: &[(0, "String")],
            },
            Rule {
                pattern: r#""[^\n]*?(?<!\\)""#,
                captures: &[(0, "String")],
            },
            Rule {
                pattern: r#"\b(abstract|and|array|as|break|case|catch|cfunction|class|clone|const|continue|declare|default|do|else|elseif|enddeclare|endfor|endforeach|endif|endswitch|endwhile|exception|extends|fclose|file|final|for|foreach|function|global|goto|if|implements|interface|instanceof|mysqli_fetch_object|namespace|new|old_function|or|php_user_filter|private|protected|public|static|switch|throw|try|use|var|while|xor|__CLASS__|__DIR__|__FILE__|__FUNCTION__|__LINE__|__METHOD__|__NAMESPACE__|die|echo|empty|exit|eval|include|include_once|isset|list|require|require_once|return|print|unset)\b"#,
                captures: &[(1, "Keyword")],
            },
        ],
    },
    Language {
        id: "css",
        aliases: &[],
        rules: &[Rule {
            pattern: r#"(?msi)(?:(\s*/\*.*?\*/)|(([a-z0-9#. \[\]=\":_-]+)\s*(?:,\s*|{))+(?:(\s*/\*.*?\*/)|(?:\s*([a-z0-9 -]+\s*):\s*([a-z0-9#,<>\?%. \(\)\\\/\*\{\}:'\"!_=-]+);?))*\s*})"#,
            captures: &[
                (1, "Comment"),
                (3, "CSS Selector"),
                (4, "Comment"),
                (5, "CSS Property Name"),
                (6, "CSS Property Value"),
            ],
        }],
    },
    Language {
        id: "cpp",
        aliases: &["c++", "c"],
        rules: &[
            Rule {
                pattern: r#"/\*([^*]|[\r\n]|(\*+([^*/]|[\r\n])))*\*+/"#,
                captures: &[(0, "Comment")],
            },
            Rule {
                pattern: r#"(//.*?)\r?$"#,
                captures: &[(1, "Comment")],
            },
            Rule {
                pattern: r#"(?s)("[^\n]*?(?<!\\)")"#,
                captures: &[(0, "String")],
            },
            Rule {
                pattern: r#"\b(abstract|array|auto|bool|break|case|catch|char|ref class|class|const|const_cast|continue|default|delegate|delete|deprecated|dllexport|dllimport|do|double|dynamic_cast|each|else|enum|event|explicit|export|extern|false|float|for|friend|friend_as|gcnew|generic|goto|if|in|initonly|inline|int|interface|literal|long|mutable|naked|namespace|new|noinline|noreturn|nothrow|novtable|nullptr|operator|private|property|protected|public|register|reinterpret_cast|return|safecast|sealed|selectany|short|signed|sizeof|static|static_cast|ref struct|struct|switch|template|this|thread|throw|true|try|typedef|typeid|typename|union|unsigned|using|uuid|value|virtual|void|volatile|wchar_t|while)\b"#,
                captures: &[(0, "Keyword")],
            },
        ],
    },
    Language {
        id: "java",
        aliases: &[],
        rules: &[
            Rule {
                pattern: r#"/\*([^*]|[\r\n]|(\*+([^*/]|[\r\n])))*\*+/"#,
                captures: &[(0, "Comment")],
            },
            Rule {
                pattern: r#"(//.*?)\r?$"#,
                captures: &[(1, "Comment")],
            },
            Rule {
                pattern: r#"'[^\n]*?(?<!\\)'"#,
                captures: &[(0, "String")],
            },
            Rule {
                pattern: r#"(?s)("[^\n]*?(?<!\\)")"#,
                captures: &[(0, "String")],
            },
            Rule {
                pattern: r#"\b(abstract|assert|boolean|break|byte|case|catch|char|class|const|continue|default|do|double|else|enum|extends|false|final|finally|float|for|goto|if|implements|import|instanceof|int|interface|long|native|new|null|package|private|protected|public|return|short|static|strictfp|super|switch|synchronized|this|throw|throws|transient|true|try|void|volatile|while)\b"#,
                captures: &[(0, "Keyword")],
            },
            Rule {
                pattern: r#"\b[0-9]{1,}\b"#,
                captures: &[(0, "Number")],
            },
        ],
    },
    Language {
        id: "json",
        aliases: &[],
        rules: &[
            Rule {
                pattern: r#"[,\{]\s*("[^"\\]*(?:\\[^\r\n]|[^"\\]*)*")\s*:"#,
                captures: &[(1, "Json Key")],
            },
            Rule {
                pattern: r#""[^"\\]*(?:\\[^\r\n]|[^"\\]*)*""#,
                captures: &[(0, "Json String")],
            },
            Rule {
                pattern: r#"-?(?:0|[1-9][0-9]*)(?:\.[0-9]*)?(?:[eE][-+]?[0-9]+)?"#,
                captures: &[(0, "Json Number")],
            },
            Rule {
                pattern: r#"\b(true|false|null)\b"#,
                captures: &[(1, "Json Const")],
            },
        ],
    },
    Language {
        id: "powershell",
        aliases: &["posh", "ps1", "pwsh"],
        rules: &[
            Rule {
                pattern: r#"(?s)(<\#.*?\#>)"#,
                captures: &[(1, "Comment")],
            },
            Rule {
                pattern: r#"(\#.*?)\r?$"#,
                captures: &[(1, "Comment")],
            },
            Rule {
                pattern: r#"'[^\n]*?(?<!\\)'"#,
                captures: &[(0, "String")],
            },
            Rule {
                pattern: r#"(?s)@".*?"@"#,
                captures: &[(0, "String (C# @ Verbatim)")],
            },
            Rule {
                pattern: r#"(?s)("[^\n]*?(?<!`)")"#,
                captures: &[(0, "String")],
            },
            Rule {
                pattern: r#"\$(?:[\d\w\-]+(?::[\d\w\-]+)?|\$|\?|\^)"#,
                captures: &[(0, "PowerShell Variable")],
            },
            Rule {
                pattern: r#"\${[^}]+}"#,
                captures: &[(0, "PowerShell Variable")],
            },
            Rule {
                pattern: r#"(?i)\b(begin|break|catch|continue|data|do|dynamicparam|elseif|else|end|exit|filter|finally|foreach|for|from|function|if|in|param|process|return|switch|throw|trap|try|until|while)\b"#,
                captures: &[(1, "Keyword")],
            },
            Rule {
                pattern: r#"\b(\w+\-\w+)\b"#,
                captures: &[(1, "PowerShell Command")],
            },
            Rule {
                pattern: "-(?:c|i)?(?:eq|ne|gt|ge|lt|le|notlike|like|notmatch|match|notcontains|contains|replace)",
                captures: &[(0, "PowerShell Operator")],
            },
            Rule {
                pattern: "-(?:band|and|as|join|not|bxor|xor|bor|or|isnot|is|split)",
                captures: &[(0, "PowerShell Operator")],
            },
            Rule {
                pattern: r#"-\w+\d*\w*"#,
                captures: &[(0, "PowerShell Parameter")],
            },
            Rule {
                pattern: r#"(?:\+=|-=|\*=|/=|%=|=|\+\+|--|\+|-|\*|/|%|\||,)"#,
                captures: &[(0, "PowerShell Operator")],
            },
            Rule {
                pattern: r#"(?:\>\>|2\>&1|\>|2\>\>|2\>)"#,
                captures: &[(0, "PowerShell Operator")],
            },
            Rule {
                pattern: r#"(?is)\[(cmdletbinding|alias|outputtype|parameter|validatenotnull|validatenotnullorempty|validatecount|validateset|allownull|allowemptycollection|allowemptystring|validatescript|validaterange|validatepattern|validatelength|supportswildcards)[^\]]+\]"#,
                captures: &[(1, "PowerShell Attribute")],
            },
            Rule {
                pattern: r#"(\[)([^\]]+)(\])(::)?"#,
                captures: &[
                    (1, "PowerShell Operator"),
                    (2, "PowerShell Type"),
                    (3, "PowerShell Operator"),
                    (4, "PowerShell Operator"),
                ],
            },
        ],
    },
    Language {
        id: "typescript",
        aliases: &["ts"],
        rules: &[
            Rule {
                pattern: r#"/\*([^*]|[\r\n]|(\*+([^*/]|[\r\n])))*\*+/"#,
                captures: &[(0, "Comment")],
            },
            Rule {
                pattern: r#"(//.*?)\r?$"#,
                captures: &[(1, "Comment")],
            },
            Rule {
                pattern: r#"'[^\n]*?'"#,
                captures: &[(0, "String")],
            },
            Rule {
                pattern: r#""[^\n]*?""#,
                captures: &[(0, "String")],
            },
            Rule {
                pattern: r#"\b(abstract|any|bool|boolean|break|byte|case|catch|char|class|const|constructor|continue|debugger|declare|default|delete|do|double|else|enum|export|extends|false|final|finally|float|for|function|goto|if|implements|import|in|instanceof|int|interface|long|module|native|new|number|null|package|private|protected|public|return|short|static|string|super|switch|synchronized|this|throw|throws|transient|true|try|typeof|var|void|volatile|while|with)\b"#,
                captures: &[(1, "Keyword")],
            },
        ],
    },
    Language {
        id: "f#",
        aliases: &["fs", "f#", "fsharp"],
        rules: &[
            Rule {
                pattern: r#"\(\*([^*]|[\r\n]|(\*+([^*)]|[\r\n])))*\*+\)"#,
                captures: &[(0, "Comment")],
            },
            Rule {
                pattern: r#"(///)(?:\s*?(<[/a-zA-Z0-9\s"=]+>))*([^\r\n]*)"#,
                captures: &[(1, "XML Doc Tag"), (2, "XML Doc Tag"), (3, "XML Doc Comment")],
            },
            Rule {
                pattern: r#"(//.*?)\r?$"#,
                captures: &[(1, "Comment")],
            },
            Rule {
                pattern: r#"'[^\n]*?(?<!\\)'"#,
                captures: &[(0, "String")],
            },
            Rule {
                pattern: r#"(?s)@"(?:""|.)*?"(?!")"#,
                captures: &[(0, "String (C# @ Verbatim)")],
            },
            Rule {
                pattern: r#"(?s)"""(?:""|.)*?"""(?!")"#,
                captures: &[(0, "String (C# @ Verbatim)")],
            },
            Rule {
                pattern: r#"(?s)("[^\n]*?(?<!\\)")"#,
                captures: &[(0, "String")],
            },
            Rule {
                pattern: r#"^\s*(\#else|\#endif|\#if).*?$"#,
                captures: &[(1, "Preprocessor Keyword")],
            },
            Rule {
                pattern: r#"\b(let!|use!|do!|yield!|return!)\s"#,
                captures: &[(1, "Keyword")],
            },
            Rule {
                pattern: r#"\b(abstract|and|as|assert|base|begin|class|default|delegate|do|done|downcast|downto|elif|else|end|exception|extern|false|finally|for|fun|function|global|if|in|inherit|inline|interface|internal|lazy|let|match|member|module|mutable|namespace|new|null|of|open|or|override|private|public|rec|return|sig|static|struct|then|to|true|try|type|upcast|use|val|void|when|while|with|yield|atomic|break|checked|component|const|constraint|constructor|continue|eager|fixed|fori|functor|include|measure|method|mixin|object|parallel|params|process|protected|pure|recursive|sealed|tailcall|trait|virtual|volatile|async|let!|use!|do!)\b"#,
                captures: &[(1, "Keyword")],
            },
            Rule {
                pattern: r#"(\w|\s)(->)(\w|\s)"#,
                captures: &[(2, "Keyword")],
            },
        ],
    },
    Language {
        id: "koka",
        aliases: &["kk", "kki"],
        rules: &[
            Rule {
                pattern: r#"/\*([^*/]|/(?!\*)|\*(?!/))*(((?<comment>/\*)([^*/]|/(?!\*)|\*(?!/))*)+((?<-comment>\*/)([^*/]|/(?!\*)|\*(?!/))*)+)*(\*+/)"#,
                captures: &[(0, "Comment")],
            },
            Rule {
                pattern: r#"(//.*?)\r?$"#,
                captures: &[(1, "Comment")],
            },
            Rule {
                pattern: r#"(?<![$%&\*\+@!\\\^~=\.:\-\?\|<>/])([=\.\|]|\->|\:=)(?![$%&\*\+@!\\\^~=\.:\-\?\|<>/])"#,
                captures: &[(1, "Keyword")],
            },
            Rule {
                pattern: r#"(?:\b(type|struct|cotype|rectype)\b|::?(?![$%&\*\+@!\\\^~=\.:\-\?\|<>/])|\b(alias)\s+[a-z]\w+\s*(?:<[^>]*>\s*)?(=))(?:\b(forall|exists|some|with)\b|(?:[a-z]\w*/)*[a-z]\w+\b|(?:[a-z]\w*/)*[A-Z]\w*\b|([a-z][0-9]*\b|_\w*\b)|\->|[\s\|]|::)*(?:(?:(?<type>[\(\[<])(?:(?:([a-z]\w*)\s*[:]|\b(forall|exists|some|with)\b|(?:[a-z]\w*/)*[a-z]\w+\b|(?:[a-z]\w*/)*[A-Z]\w*\b|([a-z][0-9]*\b|_\w*\b)|\->|[\s\|])|[,])*)+(?:(?<-type>[\)\]>])(?:(?:([a-z]\w*)\s*[:]|\b(forall|exists|some|with)\b|(?:[a-z]\w*/)*[a-z]\w+\b|(?:[a-z]\w*/)*[A-Z]\w*\b|([a-z][0-9]*\b|_\w*\b)|\->|[\s\|])|(?(type)[,]))*)+)*"#,
                captures: &[
                    (0, "Type"),
                    (1, "Keyword"),
                    (2, "Keyword"),
                    (3, "Keyword"),
                    (4, "Keyword"),
                    (5, "Type Variable"),
                    (6, "Plain Text"),
                    (7, "Keyword"),
                    (8, "Type Variable"),
                    (9, "Plain Text"),
                    (10, "Keyword"),
                    (11, "Type Variable"),
                ],
            },
            Rule {
                pattern: r#"\b(module)\s+(interface\s+)?((?:[a-z]\w*/)*[a-z]\w*)"#,
                captures: &[(1, "Keyword"), (2, "Keyword"), (3, "Name Space")],
            },
            Rule {
                pattern: r#"\b(import)\s+((?:[a-z]\w*/)*[a-z]\w*)\s*(?:(=)\s*(qualified\s+)?((?:[a-z]\w*/)*[a-z]\w*))?"#,
                captures: &[
                    (1, "Keyword"),
                    (2, "Name Space"),
                    (3, "Keyword"),
                    (4, "Keyword"),
                    (5, "Name Space"),
                ],
            },
            Rule {
                pattern: r#"\b(infix|infixr|infixl|type|cotype|rectype|struct|alias|interface|instance|external|fun|function|val|var|con|module|import|as|public|private|abstract|yield|forall|exists|some|with)\b"#,
                captures: &[(1, "Keyword")],
            },
            Rule {
                pattern: r#"\b(if|then|else|elif|match|return)\b"#,
                captures: &[(1, "Control Keyword")],
            },
            Rule {
                pattern: r#"\b(include|inline|cs|js|file)\b"#,
                captures: &[(1, "Pseudo Keyword")],
            },
            Rule {
                pattern: r#"([a-z]\w*/)*([a-z]\w*|\((?:[$%&\*\+@!\\\^~=\.:\-\?\|<>/])+\))"#,
                captures: &[(1, "Name Space")],
            },
            Rule {
                pattern: r#"([a-z]\w*/)*([A-Z]\w*)"#,
                captures: &[(1, "Name Space"), (2, "Constructor")],
            },
            Rule {
                pattern: r#"(?:[$%&\*\+@!\\\^~=\.:\-\?\|<>/])+"#,
                captures: &[(0, "Operator")],
            },
            Rule {
                pattern: r#"[{}\(\)\[\];,]"#,
                captures: &[(0, "Delimiter")],
            },
            Rule {
                pattern: r#"0[xX][\da-fA-F]+|\d+(\.\d+([eE][\-+]?\d+)?)?"#,
                captures: &[(0, "Number")],
            },
            Rule {
                pattern: r#"(?s)'(?:[^\t\n\\']+|(\\(?:[nrt\\"']|x[\da-fA-F]{2}|u[\da-fA-F]{4}|U[\da-fA-F]{6}))|\\)*'"#,
                captures: &[(0, "String"), (1, "String Escape")],
            },
            Rule {
                pattern: r#"(?s)@"(?:("")|[^"]+)*"(?!")"#,
                captures: &[(0, "String (C# @ Verbatim)"), (1, "String Escape")],
            },
            Rule {
                pattern: r#"(?s)"(?:[^\t\n\\"]+|(\\(?:[nrt\\"']|x[\da-fA-F]{2}|u[\da-fA-F]{4}|U[\da-fA-F]{6}))|\\)*""#,
                captures: &[(0, "String"), (1, "String Escape")],
            },
            Rule {
                pattern: r#"^\s*(\#error|\#line|\#pragma|\#warning|\#!/usr/bin/env\s+koka|\#).*?$"#,
                captures: &[(1, "Preprocessor Keyword")],
            },
        ],
    },
    Language {
        id: "haskell",
        aliases: &["hs"],
        rules: &[
            Rule {
                pattern: "{-+([^-{}]|{(?!-)|-(?!})|(?<!-)})*(?>(?>(?<comment>{-)([^-{}]|{(?!-)|-(?!})|(?<!-)})*)+(?>(?<-comment>-})([^-{}]|{(?!-)|-(?!})|(?<!-)})*)+)*(-+})",
                captures: &[(0, "Comment")],
            },
            Rule {
                pattern: r#"(--.*?)\r?$"#,
                captures: &[(1, "Comment")],
            },
            Rule {
                pattern: r#"(?:\b(class|instance|deriving)\b|::(?!(?:[\!\#\$%\&\⋆\+\./<=>\?@\\\^\-~\|]|:))|\b(type)\s+(?:(\bforall\b|=>)|((?:[A-Z][\w']*\.)*)(?:(?:[A-Z][\w']*|\(:(?:(?:[\!\#\$%\&\⋆\+\./<=>\?@\\\^\-~\|]|:))*\))|:(?:(?:[\!\#\$%\&\⋆\+\./<=>\?@\\\^\-~\|]|:))*)|(?!deriving|where|data|type|newtype|instance|class)([a-z][\w']*)|\->|[ \t!\#]|\r?\n[ \t]+(?=[\(\)\[\]]|->|=>|[A-Z])|::)*\s*(=)|\b(data|newtype)\s+(?:(\bforall\b|=>)|((?:[A-Z][\w']*\.)*)(?:(?:[A-Z][\w']*|\(:(?:(?:[\!\#\$%\&\⋆\+\./<=>\?@\\\^\-~\|]|:))*\))|:(?:(?:[\!\#\$%\&\⋆\+\./<=>\?@\\\^\-~\|]|:))*)|(?!deriving|where|data|type|newtype|instance|class)([a-z][\w']*)|\->|[ \t!\#]|\r?\n[ \t]+(?=[\(\)\[\]]|->|=>|[A-Z])|::)*\s*(=)\s*((?:[A-Z][\w']*|\(:(?:(?:[\!\#\$%\&\⋆\+\./<=>\?@\\\^\-~\|]|:))*\)))|\s+(\|)\s*((?:[A-Z][\w']*|\(:(?:(?:[\!\#\$%\&\⋆\+\./<=>\?@\\\^\-~\|]|:))*\))))(?:(\bforall\b|=>)|((?:[A-Z][\w']*\.)*)(?:(?:[A-Z][\w']*|\(:(?:(?:[\!\#\$%\&\⋆\+\./<=>\?@\\\^\-~\|]|:))*\))|:(?:(?:[\!\#\$%\&\⋆\+\./<=>\?@\\\^\-~\|]|:))*)|(?!deriving|where|data|type|newtype|instance|class)([a-z][\w']*)|\->|[ \t!\#]|\r?\n[ \t]+(?=[\(\)\[\]]|->|=>|[A-Z])|::)*(?:(?:(?<type>[\(\[<])(?:(?:(\bforall\b|=>)|((?:[A-Z][\w']*\.)*)(?:(?:[A-Z][\w']*|\(:(?:(?:[\!\#\$%\&\⋆\+\./<=>\?@\\\^\-~\|]|:))*\))|:(?:(?:[\!\#\$%\&\⋆\+\./<=>\?@\\\^\-~\|]|:))*)|(?!deriving|where|data|type|newtype|instance|class)([a-z][\w']*)|\->|[ \t!\#]|\r?\n[ \t]+(?=[\(\)\[\]]|->|=>|[A-Z]))|[,])*)+(?:(?<-type>[\)\]>])(?:(?:(\bforall\b|=>)|((?:[A-Z][\w']*\.)*)(?:(?:[A-Z][\w']*|\(:(?:(?:[\!\#\$%\&\⋆\+\./<=>\?@\\\^\-~\|]|:))*\))|:(?:(?:[\!\#\$%\&\⋆\+\./<=>\?@\\\^\-~\|]|:))*)|(?!deriving|where|data|type|newtype|instance|class)([a-z][\w']*)|\->|[ \t!\#]|\r?\n[ \t]+(?=[\(\)\[\]]|->|=>|[A-Z]))|(?(type)[,]))*)+)*"#,
                captures: &[
                    (0, "Type"),
                    (1, "Keyword"),
                    (2, "Keyword"),
                    (3, "Keyword"),
                    (4, "Name Space"),
                    (5, "Type Variable"),
                    (6, "Keyword"),
                    (7, "Keyword"),
                    (8, "Keyword"),
                    (9, "Name Space"),
                    (10, "Type Variable"),
                    (11, "Keyword"),
                    (12, "Constructor"),
                    (13, "Keyword"),
                    (14, "Constructor"),
                    (15, "Keyword"),
                    (16, "Name Space"),
                    (17, "Type Variable"),
                    (18, "Keyword"),
                    (19, "Name Space"),
                    (20, "Type Variable"),
                    (21, "Keyword"),
                    (22, "Name Space"),
                    (23, "Type Variable"),
                ],
            },
            Rule {
                pattern: r#"\b(module)\s+(((?:[A-Z][\w']*\.)*)(?:[A-Z][\w']*|\(:(?:(?:[\!\#\$%\&\⋆\+\./<=>\?@\\\^\-~\|]|:))*\)))(?:\s*\((?:[\[\],\s]|((?:[A-Z][\w']*|\(:(?:(?:[\!\#\$%\&\⋆\+\./<=>\?@\\\^\-~\|]|:))*\)))|(?:[a-z][\w']*|\([\!\#\$%\&\⋆\+\./<=>\?@\\\^\-~\|](?:(?:[\!\#\$%\&\⋆\+\./<=>\?@\\\^\-~\|]|:))*\))|((?:--.*\r?\n|{-(?:[^-]|-(?!})|[\r\n])*-}))|\((?:[,\.\s]|((?:[A-Z][\w']*|\(:(?:(?:[\!\#\$%\&\⋆\+\./<=>\?@\\\^\-~\|]|:))*\)))|(?:[a-z][\w']*|\([\!\#\$%\&\⋆\+\./<=>\?@\\\^\-~\|](?:(?:[\!\#\$%\&\⋆\+\./<=>\?@\\\^\-~\|]|:))*\)))*\))*\))?"#,
                captures: &[
                    (1, "Keyword"),
                    (2, "Name Space"),
                    (4, "Type"),
                    (5, "Comment"),
                    (6, "Constructor"),
                ],
            },
            Rule {
                pattern: r#"\b(module|as)\s+(((?:[A-Z][\w']*\.)*)(?:[A-Z][\w']*|\(:(?:(?:[\!\#\$%\&\⋆\+\./<=>\?@\\\^\-~\|]|:))*\)))"#,
                captures: &[(1, "Keyword"), (2, "Name Space")],
            },
            Rule {
                pattern: r#"\b(import)\s+(qualified\s+)?(((?:[A-Z][\w']*\.)*)(?:[A-Z][\w']*|\(:(?:(?:[\!\#\$%\&\⋆\+\./<=>\?@\\\^\-~\|]|:))*\)))\s*(?:\((?:[\[\],\s]|((?:[A-Z][\w']*|\(:(?:(?:[\!\#\$%\&\⋆\+\./<=>\?@\\\^\-~\|]|:))*\)))|(?:[a-z][\w']*|\([\!\#\$%\&\⋆\+\./<=>\?@\\\^\-~\|](?:(?:[\!\#\$%\&\⋆\+\./<=>\?@\\\^\-~\|]|:))*\))|((?:--.*\r?\n|{-(?:[^-]|-(?!})|[\r\n])*-}))|\((?:[,\.\s]|((?:[A-Z][\w']*|\(:(?:(?:[\!\#\$%\&\⋆\+\./<=>\?@\\\^\-~\|]|:))*\)))|(?:[a-z][\w']*|\([\!\#\$%\&\⋆\+\./<=>\?@\\\^\-~\|](?:(?:[\!\#\$%\&\⋆\+\./<=>\?@\\\^\-~\|]|:))*\)))*\))*\))?(?:(hiding)(?:\s*\((?:[\[\],\s]|((?:[A-Z][\w']*|\(:(?:(?:[\!\#\$%\&\⋆\+\./<=>\?@\\\^\-~\|]|:))*\)))|(?:[a-z][\w']*|\([\!\#\$%\&\⋆\+\./<=>\?@\\\^\-~\|](?:(?:[\!\#\$%\&\⋆\+\./<=>\?@\\\^\-~\|]|:))*\))|((?:--.*\r?\n|{-(?:[^-]|-(?!})|[\r\n])*-}))|\((?:[,\.\s]|((?:[A-Z][\w']*|\(:(?:(?:[\!\#\$%\&\⋆\+\./<=>\?@\\\^\-~\|]|:))*\)))|(?:[a-z][\w']*|\([\!\#\$%\&\⋆\+\./<=>\?@\\\^\-~\|](?:(?:[\!\#\$%\&\⋆\+\./<=>\?@\\\^\-~\|]|:))*\)))*\))*\)))?"#,
                captures: &[
                    (1, "Keyword"),
                    (2, "Keyword"),
                    (3, "Name Space"),
                    (5, "Type"),
                    (6, "Comment"),
                    (7, "Constructor"),
                    (8, "Keyword"),
                    (9, "Type"),
                    (10, "Comment"),
                    (11, "Constructor"),
                ],
            },
            Rule {
                pattern: r#"\b(case|class|data|default|deriving|do|else|foreign|if|import|in|infix|infixl|infixr|instance|let|module|newtype|of|then|type|where)\b"#,
                captures: &[(1, "Keyword")],
            },
            Rule {
                pattern: r#"(?<!(?:[\!\#\$%\&\⋆\+\./<=>\?@\\\^\-~\|]|:))(\.\.|:|::|=|\\|\||<-|->|@|~|=>)(?!(?:[\!\#\$%\&\⋆\+\./<=>\?@\\\^\-~\|]|:))"#,
                captures: &[(1, "Keyword")],
            },
            Rule {
                pattern: r#"((?:[A-Z][\w']*\.)*)(?:[a-z][\w']*|\([\!\#\$%\&\⋆\+\./<=>\?@\\\^\-~\|](?:(?:[\!\#\$%\&\⋆\+\./<=>\?@\\\^\-~\|]|:))*\))"#,
                captures: &[(1, "Name Space")],
            },
            Rule {
                pattern: r#"((?:[A-Z][\w']*\.)*)(?:[A-Z][\w']*|\(:(?:(?:[\!\#\$%\&\⋆\+\./<=>\?@\\\^\-~\|]|:))*\))"#,
                captures: &[(0, "Constructor"), (1, "Name Space")],
            },
            Rule {
                pattern: r#"[\!\#\$%\&\⋆\+\./<=>\?@\\\^\-~\|](?:(?:[\!\#\$%\&\⋆\+\./<=>\?@\\\^\-~\|]|:))*"#,
                captures: &[(0, "Operator")],
            },
            Rule {
                pattern: r#":(?:(?:[\!\#\$%\&\⋆\+\./<=>\?@\\\^\-~\|]|:))*"#,
                captures: &[(0, "Constructor")],
            },
            Rule {
                pattern: r#"[{}\(\)\[\];,]"#,
                captures: &[(0, "Delimiter")],
            },
            Rule {
                pattern: r#"0[xX][\da-fA-F]+|\d+(\.\d+([eE][\-+]?\d+)?)?"#,
                captures: &[(0, "Number")],
            },
            Rule {
                pattern: r#"'[^\n]*?'"#,
                captures: &[(0, "String")],
            },
            Rule {
                pattern: r#""[^\n]*?""#,
                captures: &[(0, "String")],
            },
        ],
    },
    Language {
        id: "markdown",
        aliases: &["md", "markdown"],
        rules: &[
            Rule {
                pattern: r#"^(\#.*)\r?|^.*\r?\n([-]+|[=]+)\r?$"#,
                captures: &[(0, "Markdown Header")],
            },
            Rule {
                pattern: r#"^([ ]{4}(?![ ])(?:.|\r?\n[ ]{4})*)|^(```+[ \t]*\w*)((?:[ \t\r\n]|.)*?)(^```+)[ \t]*\r?$"#,
                captures: &[
                    (1, "Markdown Code"),
                    (2, "XML Doc Tag"),
                    (3, "Markdown Code"),
                    (4, "XML Doc Tag"),
                ],
            },
            Rule {
                pattern: r#"^\s*((-\s*){3}|(\*\s*){3}|(=\s*){3})[ \t\-\*=]*\r?$"#,
                captures: &[(0, "Markdown Header")],
            },
            Rule {
                pattern: r#"^[ \t]*([\*\+\-]|\d+\.)"#,
                captures: &[(1, "Markdown List Item")],
            },
            Rule {
                pattern: r#"\\[\\`\*_{}\[\]\(\)\#\+\-\.\!]"#,
                captures: &[(0, "String Escape")],
            },
            Rule {
                pattern: r#"\!?\[\!?\[([^\]\n]+)\][ \t]*(\([^\)\n]*\)|\[[^\]\n]*\])\][ \t]*(\([^\)\n]*\)|\[[^\]\n]*\])|\!?\[([^\]\n]+)\][ \t]*(\([^\)\n]*\)|\[[^\]\n]*\])"#,
                captures: &[
                    (1, "Markdown Bold"),
                    (2, "XML Doc Tag"),
                    (3, "XML Doc Tag"),
                    (4, "Markdown Bold"),
                    (5, "XML Doc Tag"),
                ],
            },
            Rule {
                pattern: r#"^[ ]{0,3}\[[^\]\n]+\]:(.|\r|\n[ \t]+(?![\r\n]))*$"#,
                captures: &[(0, "XML Doc Tag")],
            },
            Rule {
                pattern: r#"\*(?!\*)([^\*\n]|\*\w)+?\*(?!\w)|\*\*([^\*\n]|\*(?!\*))+?\*\*"#,
                captures: &[(0, "Markdown Bold")],
            },
            Rule {
                pattern: r#"_([^_\n]|_\w)+?_(?!\w)|__([^_\n]|_(?=[\w_]))+?__(?!\w)"#,
                captures: &[(0, "Markdown Emphasized")],
            },
            Rule {
                pattern: r#"`[^`\n]+?`|``([^`\n]|`(?!`))+?``"#,
                captures: &[(0, "Markdown Code")],
            },
            Rule {
                pattern: r#""[^"\n]+?"|'[\w\-_]+'"#,
                captures: &[(0, "String")],
            },
            Rule {
                pattern: r#"</?\w.*?>"#,
                captures: &[(0, "Html Tag Delimiter")],
            },
            Rule {
                pattern: r#"\&\#?\w+?;"#,
                captures: &[(0, "HTML Entity")],
            },
        ],
    },
    Language {
        id: "fortran",
        aliases: &["fortran"],
        rules: &[
            Rule {
                pattern: "!.*",
                captures: &[(0, "Comment")],
            },
            Rule {
                pattern: r#"".*?"|'.*?'"#,
                captures: &[(0, "String")],
            },
            Rule {
                pattern: r#"(?i)\b(?:program|endprogram)\b"#,
                captures: &[(0, "Keyword")],
            },
            Rule {
                pattern: r#"(?i)\b(?:module|endmodule|contains)\b"#,
                captures: &[(0, "Keyword")],
            },
            Rule {
                pattern: r#"(?i)\b(?:type|endtype|abstract)\b"#,
                captures: &[(0, "Keyword")],
            },
            Rule {
                pattern: r#"(?i)\b(?:interface|endinterface|operator|assignment)\b"#,
                captures: &[(0, "Keyword")],
            },
            Rule {
                pattern: r#"(?i)\b(?:function|endfunction|subroutine|endsubroutine|elemental|recursive|pure)\b"#,
                captures: &[(0, "Keyword")],
            },
            Rule {
                pattern: r#"(?i)INTEGER|REAL|DOUBLE\s*PRECISION|COMPLEX|CHARACTER|LOGICAL|TYPE"#,
                captures: &[(0, "Keyword")],
            },
            Rule {
                pattern: r#"(?i)\b(?:parameter|allocatable|optional|pointer|save|dimension|target)\b"#,
                captures: &[(0, "Keyword")],
            },
            Rule {
                pattern: r#"(?i)\b(intent)\s*(\()\s*(in|out|inout)\s*(\))"#,
                captures: &[(1, "Keyword"), (2, "Brackets"), (3, "Keyword"), (4, "Brackets")],
            },
            Rule {
                pattern: r#"(?i)\b(namelist)(/)\w+(/)"#,
                captures: &[(1, "Keyword"), (2, "Brackets"), (3, "Brackets")],
            },
            Rule {
                pattern: r#"(?i)\b(PRESENT|INT|REAL|DBLE|CMPLX|AIMAG|CONJG|AINT|ANINT|NINT|ABS|MOD|SIGN|DIM|DPROD|MODULO|FLOOR|CEILING|MAX|MIN|SQRT|EXP|LOG|LOG10|SIN|COS|TAN|ASIN|ACOS|ATAN|ATAN2|SINH|COSH|TANH|ICHAR|CHAR|LGE|LGT|LLE|LLT|IACHAR|ACHAR|INDEX|VERIFY|ADJUSTL|ADJUSTR|SCAN|LEN_TRIM|REPEAT|TRIM|KIND|SELECTED_INT_KIND|SELECTED_REAL_KIND|LOGICAL|IOR|IAND|NOT|IEOR| ISHFT|ISHFTC|BTEST|IBSET|IBCLR|BITSIZE|TRANSFER|RADIX|DIGITS|MINEXPONENT|MAXEXPONENT|PRECISION|RANGE|HUGE|TINY|EPSILON|EXPONENT|SCALE|NEAREST|FRACTION|SET_EXPONENT|SPACING|RRSPACING|LBOUND|SIZE|UBOUND|MASK|MATMUL|DOT_PRODUCT|SUM|PRODUCT|MAXVAL|MINVAL|COUNT|ANY|ALL|ALLOCATED|SIZE|SHAPE|LBOUND|UBOUND|MERGE|SPREAD|PACK|UNPACK|RESHAPE|TRANSPOSE|EOSHIFT|CSHIFT|MAXLOC|MINLOC|ASSOCIATED)\b(\()"#,
                captures: &[(1, "Intrinsic"), (2, "Brackets")],
            },
            Rule {
                pattern: "(?i)(call)\\s+(DATE_AND_TIME|SYSTEM_CLOCK|RANDOM_NUMBER|RANDOM_SEED|MVBITS)\u{8}",
                captures: &[(1, "Keyword"), (2, "Intrinsic")],
            },
            Rule {
                pattern: r#"\=|\*|\+|\\|\-|\.\w+\.|>|<|::|%|,|;|\?|\$"#,
                captures: &[(0, "Special Character")],
            },
            Rule {
                pattern: "&",
                captures: &[(0, "Continuation")],
            },
            Rule {
                pattern: r#"\b[0-9.]+(_\w+)?\b"#,
                captures: &[(0, "Number")],
            },
            Rule {
                pattern: r#"[\(\)\[\]]"#,
                captures: &[(0, "Brackets")],
            },
            Rule {
                pattern: r#"(?i)(?:#define|#elif|#elifdef|#elifndef|#else|#endif|#error|#if|#ifdef|#ifndef|#include|#line|#pragma|#undef)\b"#,
                captures: &[(0, "Preprocessor Keyword")],
            },
            Rule {
                pattern: r#"(?i)\b(?:end|use|do|enddo|select|endselect|case|endcase|if|then|else|endif|implicit|none|do\s+while|call|public|private|protected|where|go\s*to|file|block|data|blockdata|end\s*blockdata|default|procedure|include|go\s*to|allocate|deallocate|open|close|write|stop|return)\b"#,
                captures: &[(0, "Keyword")],
            },
        ],
    },
    Language {
        id: "python",
        aliases: &["py", "python"],
        rules: &[
            Rule {
                pattern: r#"(?<=:\s*)("{3})([^"]+)("{3})"#,
                captures: &[(0, "Comment")],
            },
            Rule {
                pattern: r#"(?<=:\s*)('{3})([^']+)('{3})"#,
                captures: &[(0, "Comment")],
            },
            Rule {
                pattern: r#"(#.*)\r?"#,
                captures: &[(0, "Comment")],
            },
            Rule {
                pattern: r#"(?<==\s*f*b*r*u*)("{3})([^"]+)("{3})"#,
                captures: &[(0, "String")],
            },
            Rule {
                pattern: r#"(?<==\s*f*b*r*u*)('{3})([^']+)('{3})"#,
                captures: &[(0, "String")],
            },
            Rule {
                pattern: r#"'[^\n]*?'"#,
                captures: &[(0, "String")],
            },
            Rule {
                pattern: r#""[^\n]*?""#,
                captures: &[(0, "String")],
            },
            Rule {
                pattern: r#"(?i)\b(False|await|else|import|pass|None|break|except|in|raise|True|class|finally|is|return|and|continue|for|lambda|try|as|def|from|nonlocal|while|assert|del|global|not|with|async|elif|if|or|yield|self)\b"#,
                captures: &[(1, "Keyword")],
            },
            Rule {
                pattern: r#"(?i)\b(abs|delattr|hash|memoryview|set|all|dict|help|min|setattr|any|dir|hex|next|slice|ascii|divmod|id|object|sorted|bin|enumerate|input|oct|staticmethod|bool|eval|int|open|str|breakpoint|exec|isinstance|ord|sum|bytearray|filter|issubclass|pow|super|bytes|float|iter|print|tuple|callable|format|len|property|type|chr|frozenset|list|range|vars|classmethod|getattr|locals|repr|zip|compile|globals|map|reversed|__import__|complex|hasattr|max|round)\b"#,
                captures: &[(1, "Intrinsic")],
            },
            Rule {
                pattern: r#"\b([0-9.]|[0-9.]+(e-*)(?=[0-9]))+?\b"#,
                captures: &[(0, "Number")],
            },
        ],
    },
    Language {
        id: "matlab",
        aliases: &["m", "mat", "matlab"],
        rules: &[
            Rule {
                pattern: r#"(%.*)\r?"#,
                captures: &[(0, "Comment")],
            },
            Rule {
                pattern: r#"(?<!\.)('[^\n]*?')"#,
                captures: &[(0, "String")],
            },
            Rule {
                pattern: r#""[^\n]*?""#,
                captures: &[(0, "String")],
            },
            Rule {
                pattern: r#"(?i)\b(break|case|catch|continue|else|elseif|end|for|function|global|if|otherwise|persistent|return|switch|try|while)\b"#,
                captures: &[(1, "Keyword")],
            },
            Rule {
                pattern: r#"\.\.\."#,
                captures: &[(0, "Continuation")],
            },
            Rule {
                pattern: r#"\b([0-9.]|[0-9.]+(e-*)(?=[0-9]))+?\b"#,
                captures: &[(0, "Number")],
            },
        ],
    },
];

pub(super) static DEFAULT_LIGHT: &[Style] = &[
    Style {
        scope: "Plain Text",
        foreground: Some("#FF000000"),
        background: Some("#FFFFFFFF"),
        italic: false,
        bold: false,
    },
    Style {
        scope: "HTML Server-Side Script",
        foreground: None,
        background: Some("#FFFFFF00"),
        italic: false,
        bold: false,
    },
    Style {
        scope: "HTML Comment",
        foreground: Some("#FF008000"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "Html Tag Delimiter",
        foreground: Some("#FF0000FF"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "HTML Element ScopeName",
        foreground: Some("#FFA31515"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "HTML Attribute ScopeName",
        foreground: Some("#FFFF0000"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "HTML Attribute Value",
        foreground: Some("#FF0000FF"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "HTML Operator",
        foreground: Some("#FF0000FF"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "Comment",
        foreground: Some("#FF008000"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "XML Doc Tag",
        foreground: Some("#FF808080"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "XML Doc Comment",
        foreground: Some("#FF008000"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "String",
        foreground: Some("#FFA31515"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "String (C# @ Verbatim)",
        foreground: Some("#FFA31515"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "Keyword",
        foreground: Some("#FF0000FF"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "Preprocessor Keyword",
        foreground: Some("#FF0000FF"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "HTML Entity",
        foreground: Some("#FFFF0000"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "Json Key",
        foreground: Some("#FFFF8700"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "Json String",
        foreground: Some("#FF008B8B"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "Json Number",
        foreground: Some("#FF00d700"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "Json Const",
        foreground: Some("#FFaf87ff"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "XML Attribute",
        foreground: Some("#FFFF0000"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "XML Attribute Quotes",
        foreground: Some("#FF000000"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "XML Attribute Value",
        foreground: Some("#FF0000FF"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "XML CData Section",
        foreground: Some("#FF808080"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "XML Comment",
        foreground: Some("#FF008000"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "XML Delimiter",
        foreground: Some("#FF0000FF"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "XML Name",
        foreground: Some("#FFA31515"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "Class Name",
        foreground: Some("FF48D1CC"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "CSS Selector",
        foreground: Some("#FFA31515"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "CSS Property Name",
        foreground: Some("#FFFF0000"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "CSS Property Value",
        foreground: Some("#FF0000FF"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "SQL System Function",
        foreground: Some("FFFF00FF"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "PowerShell Attribute",
        foreground: Some("#FFB0E0E6"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "PowerShell Operator",
        foreground: Some("#FF808080"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "PowerShell Type",
        foreground: Some("#FF008080"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "PowerShell Variable",
        foreground: Some("#FFFF4500"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "PowerShell Command",
        foreground: Some("#FF000080"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "PowerShell Parameter",
        foreground: Some("#FF808080"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "Type",
        foreground: Some("#FF008080"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "Type Variable",
        foreground: Some("#FF008080"),
        background: None,
        italic: true,
        bold: false,
    },
    Style {
        scope: "Name Space",
        foreground: Some("#FF000080"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "Constructor",
        foreground: Some("#FF800080"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "Predefined",
        foreground: Some("#FF000080"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "Pseudo Keyword",
        foreground: Some("#FF000080"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "String Escape",
        foreground: Some("#FF808080"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "Control Keyword",
        foreground: Some("#FF0000FF"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "Number",
        foreground: None,
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "Operator",
        foreground: None,
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "Delimiter",
        foreground: None,
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "Markdown Header",
        foreground: Some("#FF0000FF"),
        background: None,
        italic: false,
        bold: true,
    },
    Style {
        scope: "Markdown Code",
        foreground: Some("#FF008080"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "Markdown List Item",
        foreground: None,
        background: None,
        italic: false,
        bold: true,
    },
    Style {
        scope: "Markdown Emphasized",
        foreground: None,
        background: None,
        italic: true,
        bold: false,
    },
    Style {
        scope: "Markdown Bold",
        foreground: None,
        background: None,
        italic: false,
        bold: true,
    },
    Style {
        scope: "Built In Function",
        foreground: Some("#FF6B8E23"),
        background: None,
        italic: false,
        bold: true,
    },
    Style {
        scope: "Built In Value",
        foreground: Some("#FF556B2F"),
        background: None,
        italic: false,
        bold: true,
    },
    Style {
        scope: "Attribute",
        foreground: Some("#FF008B8B"),
        background: None,
        italic: true,
        bold: false,
    },
    Style {
        scope: "Special Character",
        foreground: None,
        background: None,
        italic: false,
        bold: false,
    },
];

pub(super) static DEFAULT_DARK: &[Style] = &[
    Style {
        scope: "Plain Text",
        foreground: Some("#FFDADADA"),
        background: Some("#FF1E1E1E"),
        italic: false,
        bold: false,
    },
    Style {
        scope: "HTML Server-Side Script",
        foreground: None,
        background: Some("#FFFFFF00"),
        italic: false,
        bold: false,
    },
    Style {
        scope: "HTML Comment",
        foreground: Some("#FF57A64A"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "Html Tag Delimiter",
        foreground: Some("#FF569CD6"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "HTML Element ScopeName",
        foreground: Some("#FFA31515"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "HTML Attribute ScopeName",
        foreground: Some("#FFFF0000"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "HTML Attribute Value",
        foreground: Some("#FF569CD6"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "HTML Operator",
        foreground: Some("#FF569CD6"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "Comment",
        foreground: Some("#FF57A64A"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "XML Doc Tag",
        foreground: Some("#FF608B4E"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "XML Doc Comment",
        foreground: Some("#FF608B4E"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "String",
        foreground: Some("#FFD69D85"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "String (C# @ Verbatim)",
        foreground: Some("#FFD69D85"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "Keyword",
        foreground: Some("#FF569CD6"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "Preprocessor Keyword",
        foreground: Some("#FF569CD6"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "HTML Entity",
        foreground: Some("#FFFF0000"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "Json Key",
        foreground: Some("#FFFF8700"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "Json String",
        foreground: Some("#FF008B8B"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "Json Number",
        foreground: Some("#FF00d700"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "Json Const",
        foreground: Some("#FFaf87ff"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "XML Attribute",
        foreground: Some("#FF92CAF4"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "XML Attribute Quotes",
        foreground: Some("#FF569CD6"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "XML Attribute Value",
        foreground: Some("#FF569CD6"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "XML CData Section",
        foreground: Some("#FFC0D088"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "XML Comment",
        foreground: Some("#FF57A64A"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "XML Delimiter",
        foreground: Some("#FF808080"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "XML Name",
        foreground: Some("#FF#E6E6E6"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "Class Name",
        foreground: Some("#FF4EC9B0"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "CSS Selector",
        foreground: Some("#FFA31515"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "CSS Property Name",
        foreground: Some("#FFFF0000"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "CSS Property Value",
        foreground: Some("#FF569CD6"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "SQL System Function",
        foreground: Some("FFFF00FF"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "PowerShell Attribute",
        foreground: Some("#FFB0E0E6"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "PowerShell Operator",
        foreground: Some("#FF9B9B9B"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "PowerShell Type",
        foreground: Some("#FF008080"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "PowerShell Variable",
        foreground: Some("#FFFF4500"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "PowerShell Command",
        foreground: Some("#FFFFFF00"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "PowerShell Parameter",
        foreground: Some("#FF9B9B9B"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "Type",
        foreground: Some("#FF008080"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "Type Variable",
        foreground: Some("#FF008080"),
        background: None,
        italic: true,
        bold: false,
    },
    Style {
        scope: "Name Space",
        foreground: Some("#FF000080"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "Constructor",
        foreground: Some("#FF800080"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "Predefined",
        foreground: Some("#FF000080"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "Pseudo Keyword",
        foreground: Some("#FF000080"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "String Escape",
        foreground: Some("#FF9B9B9B"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "Control Keyword",
        foreground: Some("#FF569CD6"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "Number",
        foreground: Some("#FFB5CEA8"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "Operator",
        foreground: None,
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "Delimiter",
        foreground: None,
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "Markdown Header",
        foreground: Some("#FF569CD6"),
        background: None,
        italic: false,
        bold: true,
    },
    Style {
        scope: "Markdown Code",
        foreground: Some("#FFD69D85"),
        background: None,
        italic: false,
        bold: false,
    },
    Style {
        scope: "Markdown List Item",
        foreground: None,
        background: None,
        italic: false,
        bold: true,
    },
    Style {
        scope: "Markdown Emphasized",
        foreground: None,
        background: None,
        italic: true,
        bold: false,
    },
    Style {
        scope: "Markdown Bold",
        foreground: None,
        background: None,
        italic: false,
        bold: true,
    },
    Style {
        scope: "Built In Function",
        foreground: Some("#FF6B8E23"),
        background: None,
        italic: false,
        bold: true,
    },
    Style {
        scope: "Built In Value",
        foreground: Some("#FF556B2F"),
        background: None,
        italic: false,
        bold: true,
    },
    Style {
        scope: "Attribute",
        foreground: Some("#FF008B8B"),
        background: None,
        italic: true,
        bold: false,
    },
    Style {
        scope: "Special Character",
        foreground: None,
        background: None,
        italic: false,
        bold: false,
    },
];
