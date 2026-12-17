use super::*;

fn check(dialect: Dialect, date: &str, cases: &[(&str, &str)]) {
    let date = DateTime::parse_from_rfc3339(date).unwrap();
    for (format, expected) in cases {
        let response = super::format(format, dialect, date);
        assert_eq!(response.output, *expected, "{dialect:?} {format:?} at {date}");
    }
}

/// Python 3.13 `datetime.strftime` on macOS with `timezone(timedelta(...))`.
#[test]
fn strftime_matches_python() {
    check(
        Dialect::Strftime,
        "2024-03-05T14:07:09.123456+01:00",
        &[
            ("%Y-%m-%d %H:%M:%S", "2024-03-05 14:07:09"),
            (
                "%a %A %b %B %d %e %j %U %W %w %u",
                "Tue Tuesday Mar March 05  5 065 09 10 2 2",
            ),
            ("%I:%M %p", "02:07 PM"),
            ("%y %C %G %g %V", "24 20 2024 24 10"),
            ("%z %:z %Z", "+0100 +01:00 UTC+01:00"),
            ("%f", "123456"),
            ("%c", "Tue Mar  5 14:07:09 2024"),
            ("%x %X", "03/05/24 14:07:09"),
            ("%D %F %T %R %r", "03/05/24 2024-03-05 14:07:09 14:07 02:07:09 PM"),
            ("%-d/%-m %-H:%-M:%-S %-j", "5/3 14:7:9 65"),
            ("%k %l", "14  2"),
            ("100%% %n.", "100% \n."),
            ("%h", "Mar"),
        ],
    );
    check(
        Dialect::Strftime,
        "2024-12-29T00:05:00-05:30",
        &[
            (
                "%a %A %b %B %d %e %j %U %W %w %u",
                "Sun Sunday Dec December 29 29 364 52 52 0 7",
            ),
            ("%I:%M %p", "12:05 AM"),
            ("%y %C %G %g %V", "24 20 2024 24 52"),
            ("%z %:z %Z", "-0530 -05:30 UTC-05:30"),
            ("%f", "000000"),
            ("%c", "Sun Dec 29 00:05:00 2024"),
            ("%-d/%-m %-H:%-M:%-S %-j", "29/12 0:5:0 364"),
            ("%k %l", " 0 12"),
        ],
    );
}

/// `DateTimeFormatter.ofPattern(pattern, Locale.US).format(OffsetDateTime.parse(date))` on Java 21.
#[test]
fn java_matches_date_time_formatter() {
    check(
        Dialect::Java,
        "2024-03-05T14:07:09.123456789+01:00",
        &[
            ("yyyy-MM-dd'T'HH:mm:ss.SSSXXX", "2024-03-05T14:07:09.123+01:00"),
            ("EEE, d MMM yyyy h:mm a", "Tue, 5 Mar 2024 2:07 PM"),
            (
                "EEEE MMMM QQQ QQQQ Q QQ D DDD",
                "Tuesday March Q1 1st quarter 1 01 65 065",
            ),
            ("YYYY-'W'ww YY w", "2024-W10 24 10"),
            ("G GGGG GGGGG u uuuuu yy y", "AD Anno Domini A 2024 02024 24 2024"),
            ("hh KK kk HH h K k H", "02 02 14 14 2 2 14 14"),
            ("n SSSSSSSSS S", "123456789 123456789 1"),
            (
                "x xx xxx X XX XXX O OOOO Z ZZZZ ZZZZZ",
                "+01 +0100 +01:00 +01 +0100 +01:00 GMT+1 GMT+01:00 +0100 GMT+01:00 +01:00",
            ),
            ("'It''s' h 'o''clock'", "It's 2 o'clock"),
            ("[yyyy]", "2024"),
            ("MMMMM EEEEE LLL", "M T Mar"),
        ],
    );
    check(
        Dialect::Java,
        "2024-12-29T00:05:00-05:30",
        &[
            (
                "EEEE MMMM QQQ QQQQ Q QQ D DDD",
                "Sunday December Q4 4th quarter 4 04 364 364",
            ),
            ("YYYY-'W'ww YY w", "2025-W01 25 1"),
            ("hh KK kk HH h K k H", "12 00 24 00 12 0 24 0"),
            ("n SSSSSSSSS S", "0 000000000 0"),
            (
                "x xx xxx X XX XXX O OOOO Z ZZZZ ZZZZZ",
                "-0530 -0530 -05:30 -0530 -0530 -05:30 GMT-5:30 GMT-05:30 -0530 GMT-05:30 -05:30",
            ),
        ],
    );
    check(Dialect::Java, "2024-01-01T00:00:00Z", &[("XXX X O", "Z Z GMT")]);
}

/// Moment.js 2.30.1: `moment.parseZone(date).format(format)`.
#[test]
fn moment_matches_moment_js() {
    check(
        Dialect::Moment,
        "2024-03-05T14:07:09.123+01:00",
        &[
            ("YYYY-MM-DDTHH:mm:ss.SSSZ", "2024-03-05T14:07:09.123+01:00"),
            ("dddd, MMMM Do YYYY, h:mm:ss a", "Tuesday, March 5th 2024, 2:07:09 pm"),
            ("ddd dd d do E e", "Tue Tu 2 2nd 2 2"),
            ("DDD DDDD DDDo", "65 065 65th"),
            ("Q Qo W WW w ww GGGG gggg GG gg", "1 1st 10 10 10 10 2024 2024 24 24"),
            ("[Today is] dddd", "Today is Tuesday"),
            ("LT LTS L LL", "2:07 PM 2:07:09 PM 03/05/2024 March 5, 2024"),
            ("LLL LLLL", "March 5, 2024 2:07 PM Tuesday, March 5, 2024 2:07 PM"),
            (
                "l ll lll llll",
                "3/5/2024 Mar 5, 2024 Mar 5, 2024 2:07 PM Tue, Mar 5, 2024 2:07 PM",
            ),
            ("X x", "1709644029 1709644029123"),
            ("ZZ z", "+0100 UTC"),
            ("k kk H HH h hh", "14 14 14 14 2 02"),
            ("SSSS SSSSSS S SS", "1230 123000 1 12"),
            ("YYY Y", "242024 2024"),
            ("\\YYYY YY", "YYYY 24"),
            ("N NNNN NNNNN", "AD Anno Domini AD"),
            ("Hmm hmmss", "1407 20709"),
            ("M Mo MM MMM MMMM", "3 3rd 03 Mar March"),
            ("[]A", "PM"),
        ],
    );
    check(
        Dialect::Moment,
        "2024-12-29T00:05:00.000-05:30",
        &[
            ("ddd dd d do E e", "Sun Su 0 0th 7 0"),
            ("Q Qo W WW w ww GGGG gggg GG gg", "4 4th 52 52 1 01 2024 2025 24 25"),
            ("X x", "1735450500 1735450500000"),
            ("k kk H HH h hh", "24 24 0 00 12 12"),
            ("Hmm hmmss", "005 120500"),
        ],
    );
}

/// Day.js 1.11.13 without plugins: `dayjs(date).format(format)` with the process time zone at the date's offset.
#[test]
fn dayjs_matches_day_js() {
    check(
        Dialect::Dayjs,
        "2024-03-05T14:07:09.123+01:00",
        &[
            ("YYYY-MM-DDTHH:mm:ss.SSSZ", "2024-03-05T14:07:09.123+01:00"),
            ("[YYYY] YYYY-MM-DD", "YYYY 2024-03-05"),
            ("ddd dd d dddd MMM MMMM M MM", "Tue Tu 2 Tuesday Mar March 3 03"),
            ("h hh a A H HH m mm s ss D DD", "2 02 pm PM 14 14 7 07 9 09 5 05"),
            ("Y YYY ZZ", "+0100 +0100 +0100"),
            ("SS S", "SS S"),
            ("[] x", "[] x"),
        ],
    );
    check(
        Dialect::Dayjs,
        "2024-12-29T00:05:00.000-05:00",
        &[
            ("h hh a A H HH m mm s ss D DD", "12 12 am AM 0 00 5 05 0 00 29 29"),
            ("Y YYY ZZ", "-0500 -0500 -0500"),
        ],
    );
}

/// The date 2009-06-15T13:45:30.6175425-07:00 of Microsoft's "Custom date and time format strings" page, formatted
/// with the invariant culture: custom specifiers as that page describes them, standard formats with the invariant
/// patterns in dotnet/runtime `CalendarData.cs` and `CultureData.cs` (`MM/dd/yyyy`, `dddd, dd MMMM yyyy`,
/// `yyyy MMMM`, `HH:mm`, era "A.D.").
#[test]
fn dotnet_matches_documented_examples() {
    check(
        Dialect::DotNet,
        "2009-06-15T13:45:30.6175425-07:00",
        &[
            ("%d", "15"),
            ("dd", "15"),
            ("ddd", "Mon"),
            ("dddd", "Monday"),
            ("%f", "6"),
            ("ff", "61"),
            ("fff", "617"),
            ("ffff", "6175"),
            ("fffff", "61754"),
            ("ffffff", "617542"),
            ("fffffff", "6175425"),
            ("%F", "6"),
            ("FFFFFFF", "6175425"),
            ("%g", "A.D."),
            ("%h", "1"),
            ("hh", "01"),
            ("%H", "13"),
            ("%K", "-07:00"),
            ("%m", "45"),
            ("%M", "6"),
            ("MMM", "Jun"),
            ("MMMM", "June"),
            ("%t", "P"),
            ("tt", "PM"),
            ("%y", "9"),
            ("yy", "09"),
            ("yyy", "2009"),
            ("yyyy", "2009"),
            ("yyyyy", "02009"),
            ("%z", "-7"),
            ("zz", "-07"),
            ("zzz", "-07:00"),
            ("d", "06/15/2009"),
            ("D", "Monday, 15 June 2009"),
            ("f", "Monday, 15 June 2009 13:45"),
            ("F", "Monday, 15 June 2009 13:45:30"),
            ("g", "06/15/2009 13:45"),
            ("G", "06/15/2009 13:45:30"),
            ("M", "June 15"),
            ("O", "2009-06-15T13:45:30.6175425-07:00"),
            ("R", "Mon, 15 Jun 2009 20:45:30 GMT"),
            ("s", "2009-06-15T13:45:30"),
            ("t", "13:45"),
            ("T", "13:45:30"),
            ("u", "2009-06-15 20:45:30Z"),
            ("Y", "2009 June"),
            ("hh:mm:ss.FFF 'o\\'clock'", "01:45:30.617 o'clock"),
            ("'o''clock'", "oclock"),
        ],
    );
    check(
        Dialect::DotNet,
        "2009-06-15T01:45:30.05-07:00",
        &[("%h", "1"), ("ss.FF", "30.05"), ("ss.FFF", "30.05")],
    );
    check(
        Dialect::DotNet,
        "2009-06-15T13:45:30-07:00",
        &[("ss.FFF", "30"), ("ss.fff", "30.000")],
    );
    check(
        Dialect::DotNet,
        "0001-01-01T00:00:00Z",
        &[("%y", "1"), ("yyy", "001"), ("yyyy", "0001")],
    );
}

/// Go's `time` package: formatting the reference time `2006-01-02T15:04:05-07:00` with a layout yields the layout
/// (layouts below are package constants without `MST`, `_2` and `Z07:00`, which print differently); `.999` drops trailing zeros and, with them all
/// gone, the dot (the `RFC3339Nano` behaviour documented for zero nanoseconds).
#[test]
fn go_layouts_reproduce_the_reference_time() {
    let reference = "2006-01-02T15:04:05-07:00";
    let layouts = [
        "01/02 03:04:05PM '06 -0700",
        "Monday, 02-Jan-06 15:04:05 -07:00",
        "Mon, 02 Jan 2006 15:04:05 -0700",
        "2006-01-02T15:04:05-07:00",
        "3:04PM",
        "2006-01-02 15:04:05",
        "January 2, 2006 3:04:05 pm -07",
        "002",
    ];
    for layout in layouts {
        check(Dialect::Go, reference, &[(layout, layout)]);
    }
    check(
        Dialect::Go,
        "2006-01-02T15:04:05.1234Z",
        &[
            ("Jan _2 15:04:05.000", "Jan  2 15:04:05.123"),
            ("15:04:05.999999", "15:04:05.1234"),
            ("Z07:00 _2006", "Z _2006"),
        ],
    );
    check(
        Dialect::Go,
        "2006-01-02T15:04:05Z",
        &[("2006-01-02T15:04:05.999999999Z07:00", "2006-01-02T15:04:05Z")],
    );
    check(
        Dialect::Go,
        "2006-01-02T15:04:05+05:30",
        &[("-07 -0700 Janet Mon2", "+05 +0530 Janet Mon2")],
    );
}

#[test]
fn tokens_are_explained() {
    let date = DateTime::parse_from_rfc3339("2024-03-05T14:07:09+01:00").unwrap();
    let response = super::format("dd.mm.yyyy", Dialect::DotNet, date);
    let tokens: Vec<(&str, TokenKind, Option<&str>, &str)> = response
        .tokens
        .iter()
        .map(|t| (t.token.as_str(), t.kind, t.field, t.output.as_str()))
        .collect();
    assert_eq!(
        tokens,
        [
            ("dd", TokenKind::Field, Some("dayPadded"), "05"),
            (".", TokenKind::Literal, None, "."),
            ("mm", TokenKind::Field, Some("minutePadded"), "07"),
            (".", TokenKind::Literal, None, "."),
            ("yyyy", TokenKind::Field, Some("year"), "2024"),
        ]
    );
    assert_eq!(response.tokens[4].detail, Some(4));
    let response = super::format("%Q %c", Dialect::Strftime, date);
    assert_eq!(response.tokens[0].kind, TokenKind::Unsupported);
    assert_eq!(response.tokens[2].kind, TokenKind::Composite);
    assert_eq!(
        super::format("zzzz", Dialect::Java, date).tokens[0].kind,
        TokenKind::Unsupported
    );
}

fn equivalents(format: &str, dialect: Dialect) -> Vec<(Dialect, Option<String>, Vec<&'static str>)> {
    let date = DateTime::parse_from_rfc3339("2024-03-05T14:07:09+01:00").unwrap();
    super::format(format, dialect, date)
        .equivalents
        .into_iter()
        .map(|e| (e.dialect, e.format, e.missing))
        .collect()
}

#[test]
fn writes_the_format_in_the_other_languages() {
    assert_eq!(
        equivalents("yyyy-MM-dd'T'HH:mm:ss.SSSXXX", Dialect::Java),
        [
            (Dialect::DotNet, None, vec!["offsetColonZ"]),
            (Dialect::Strftime, None, vec!["fraction", "offsetColonZ"]),
            (Dialect::Moment, None, vec!["offsetColonZ"]),
            (Dialect::Dayjs, None, vec!["offsetColonZ"]),
            (Dialect::Go, Some("2006-01-02T15:04:05.000Z07:00".into()), vec![]),
        ]
    );
    assert_eq!(
        equivalents("dddd, MMMM d, yyyy 'at' h:mm tt", Dialect::DotNet),
        [
            (Dialect::Java, Some("EEEE, MMMM d, yyyy 'at' h:mm a".into()), vec![]),
            (Dialect::Strftime, Some("%A, %B %-d, %Y at %-I:%M %p".into()), vec![]),
            (Dialect::Moment, Some("dddd, MMMM D, YYYY [at] h:mm A".into()), vec![]),
            (Dialect::Dayjs, Some("dddd, MMMM D, YYYY [at] h:mm A".into()), vec![]),
            (Dialect::Go, Some("Monday, January 2, 2006 at 3:04 PM".into()), vec![]),
        ]
    );
    let go = equivalents("%Y 1 %d", Dialect::Strftime).pop().unwrap();
    assert_eq!(go, (Dialect::Go, None, vec![]));
}

#[test]
fn invoke_reports_invalid_dates() {
    let response = invoke(
        "format",
        serde_json::json!({"format": "yyyy", "dialect": "dotnet", "date": "yesterday"}),
    )
    .unwrap();
    assert_eq!(response["error"], INVALID_DATE);
    let response = invoke(
        "format",
        serde_json::json!({"format": "yyyy", "dialect": "dotnet", "date": "2024-03-05T14:07:09+01:00"}),
    )
    .unwrap();
    assert_eq!(response["output"], "2024");
    assert_eq!(response["date"], "2024-03-05T14:07:09+01:00");
}
