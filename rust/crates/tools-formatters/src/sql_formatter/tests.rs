use devtoys_api::Indentation;

use super::{FormatOptions, SqlLanguage, format};

fn normalize(text: &str) -> String {
    text.replace("\r\n", "\n")
}

fn check(actual: impl AsRef<str>, expected: impl AsRef<str>) {
    assert_eq!(actual.as_ref(), expected.as_ref());
}

fn assert_format(language: SqlLanguage, input: impl AsRef<str>, expected: impl AsRef<str>) {
    let output = format(input.as_ref(), language, &FormatOptions::default());
    assert_eq!(
        normalize(&output),
        normalize(expected.as_ref()),
        "input: {:?}",
        input.as_ref()
    );
}

#[test]
fn standard_sql_formatter() {
    let language = SqlLanguage::Sql;
    behaves_like_sql_formatter(language);
    supports_case(language);
    supports_create_table(language);
    supports_alter_table(language);
    supports_strings(language, &["\"\"", "''"]);
    supports_between(language);
    supports_schema(language);
    supports_join(language, &[], &[]);

    // formats FETCH FIRST like LIMIT
    let input = "SELECT * FETCH FIRST 2 ROWS ONLY;";
    let expected = r#"SELECT
  *
FETCH FIRST
  2 ROWS ONLY;"#;
    assert_format(language, input, expected);
}

#[test]
fn tsql_formatter() {
    let language = SqlLanguage::Tsql;
    behaves_like_sql_formatter(language);
    supports_case(language);
    supports_create_table(language);
    supports_alter_table(language);
    supports_strings(language, &["\"\"", "''", "N''", "[]"]);
    supports_between(language);
    supports_schema(language);
    supports_operators(
        language,
        &[
            "%", "&", "|", "^", "~", "!=", "!<", "!>", "+=", "-=", "*=", "/=", "%=", "|=", "&=", "^=", "::",
        ],
    );
    supports_join(language, &["NATURAL"], &[]);

    // formats INSERT without INTO
    let input = "INSERT Customers (ID, MoneyBalance, Address, City) VALUES (12,-123.4, 'Skagen 2111','Stv');";
    let expected = r#"INSERT
  Customers (ID, MoneyBalance, Address, City)
VALUES
  (12, -123.4, 'Skagen 2111', 'Stv');"#;
    assert_format(language, input, expected);

    // recognizes @variables
    let input = "SELECT @variable;";
    let expected = "SELECT\r\n  @variable;";
    assert_format(language, input, expected);

    // formats SELECT query with CROSS JOIN
    let input = "SELECT a, b FROM t CROSS JOIN t2 on t.id = t2.id_t";
    let expected = r#"SELECT
  a,
  b
FROM
  t
  CROSS JOIN t2 on t.id = t2.id_t"#;
    assert_format(language, input, expected);
}

#[test]
fn spark_sql_formatter() {
    let language = SqlLanguage::Spark;
    behaves_like_sql_formatter(language);
    supports_case(language);
    supports_create_table(language);
    supports_alter_table(language);
    supports_strings(language, &["\"\"", "''", "``"]);
    supports_between(language);
    supports_schema(language);
    supports_operators(
        language,
        &["!=", "%", "|", "&", "^", "~", "!", "<=>", "%", "&&", "||", "=="],
    );
    supports_join(
        language,
        &[],
        &[
            "ANTI JOIN",
            "SEMI JOIN",
            "LEFT ANTI JOIN",
            "LEFT SEMI JOIN",
            "RIGHT OUTER JOIN",
            "RIGHT SEMI JOIN",
            "NATURAL ANTI JOIN",
            "NATURAL FULL OUTER JOIN",
            "NATURAL INNER JOIN",
            "NATURAL LEFT ANTI JOIN",
            "NATURAL LEFT OUTER JOIN",
            "NATURAL LEFT SEMI JOIN",
            "NATURAL OUTER JOIN",
            "NATURAL RIGHT OUTER JOIN",
            "NATURAL RIGHT SEMI JOIN",
            "NATURAL SEMI JOIN",
        ],
    );

    // formats WINDOW specification as top level
    let input = "SELECT *, LAG(value) OVER wnd AS next_value FROM tbl WINDOW wnd as (PARTITION BY id ORDER BY time);";
    let expected = r#"SELECT
  *,
  LAG(value) OVER wnd AS next_value
FROM
  tbl
WINDOW
  wnd as (
    PARTITION BY
      id
    ORDER BY
      time
  );"#;
    assert_format(language, input, expected);

    // formats window function and end as inline
    let input =
        "SELECT window(time, \"1 hour\").start AS window_start, window(time, \"1 hour\").end AS window_end FROM tbl;";
    let expected = "SELECT\r\n  window(time, \"1 hour\").start AS window_start,\r\n  window(time, \"1 hour\").end AS window_end\r\nFROM\r\n  tbl;";
    assert_format(language, input, expected);
}

#[test]
fn redshift_formatter() {
    let language = SqlLanguage::RedShift;
    behaves_like_sql_formatter(language);
    supports_create_table(language);
    supports_alter_table(language);
    supports_alter_table_modify(language);
    supports_strings(language, &["\"\"", "''", "``"]);
    supports_schema(language);
    supports_operators(
        language,
        &["%", "^", "|/", "||/", "<<", ">>", "&", "|", "~", "!", "!=", "||"],
    );
    supports_join(language, &[], &[]);

    // formats LIMIT
    let input = "SELECT col1 FROM tbl ORDER BY col2 DESC LIMIT 10;";
    let expected = r#"SELECT
  col1
FROM
  tbl
ORDER BY
  col2 DESC
LIMIT
  10;"#;
    assert_format(language, input, expected);

    // formats only -- as a line comment
    let input = r#"SELECT col FROM
-- This is a comment
MyTable;"#;
    let expected = r#"SELECT
  col
FROM
  -- This is a comment
  MyTable;"#;
    assert_format(language, input, expected);

    // recognizes @ as part of identifiers
    let input = r#"SELECT @col1 FROM tbl"#;
    let expected = r#"SELECT
  @col1
FROM
  tbl"#;
    assert_format(language, input, expected);

    // formats DISTKEY and SORTKEY after CREATE TABLE
    let input = r#"CREATE TABLE items (a INT PRIMARY KEY, b TEXT, c INT NOT NULL, d INT NOT NULL) DISTKEY(created_at) SORTKEY(created_at);"#;
    let expected = r#"CREATE TABLE items (a INT PRIMARY KEY, b TEXT, c INT NOT NULL, d INT NOT NULL)
DISTKEY
(created_at)
SORTKEY
(created_at);"#;
    assert_format(language, input, expected);

    // formats COPY
    let input = r#"COPY schema.table
FROM 's3://bucket/file.csv'
IAM_ROLE 'arn:aws:iam::123456789:role/rolename'
FORMAT AS CSV DELIMITER ',' QUOTE ''
REGION AS 'us-east-1'"#;
    let expected = r#"COPY
  schema.table
FROM
  's3://bucket/file.csv'
IAM_ROLE
  'arn:aws:iam::123456789:role/rolename'
FORMAT
  AS CSV
DELIMITER
  ',' QUOTE ''
REGION
  AS 'us-east-1'"#;
    assert_format(language, input, expected);
}

#[test]
fn postgre_sql_formatter() {
    let language = SqlLanguage::PostgreSql;
    behaves_like_sql_formatter(language);
    supports_case(language);
    supports_create_table(language);
    supports_alter_table(language);
    supports_strings(language, &["\"\"", "''", "U&\"\"", "U&''", "$$"]);
    supports_between(language);
    supports_schema(language);
    supports_operators(
        language,
        &[
            "%", "^", "!", "!!", "!=", "&", "|", "~", "#", "<<", ">>", "||/", "|/", "::", "->>", "->", "~~*", "~~",
            "!~~*", "!~~", "~*", "!~*", "!~",
        ],
    );
    supports_join(language, &[], &[]);

    // supports $n placeholders
    let input = "SELECT $1, $2 FROM tbl";
    let expected = r#"SELECT
  $1,
  $2
FROM
  tbl"#;
    assert_format(language, input, expected);

    // supports :name placeholders
    let input = "foo = :bar";
    let expected = input;
    assert_format(language, input, expected);
}

#[test]
fn pl_sql_formatter() {
    let language = SqlLanguage::PlSql;
    behaves_like_sql_formatter(language);
    supports_case(language);
    supports_create_table(language);
    supports_alter_table(language);
    supports_alter_table_modify(language);
    supports_strings(language, &["\"\"", "''", "``"]);
    supports_between(language);
    supports_schema(language);
    supports_operators(language, &["||", "**", "!=", ":="]);
    supports_join(language, &[], &[]);

    // formats FETCH FIRST like LIMIT
    let input = "SELECT col1 FROM tbl ORDER BY col2 DESC FETCH FIRST 20 ROWS ONLY;";
    let expected = r#"SELECT
  col1
FROM
  tbl
ORDER BY
  col2 DESC
FETCH FIRST
  20 ROWS ONLY;"#;
    assert_format(language, input, expected);

    // formats only -- as a line comment
    let input = "SELECT col FROM\r\n-- This is a comment\r\nMyTable;\r\n";
    let expected = r#"SELECT
  col
FROM
  -- This is a comment
  MyTable;"#;
    assert_format(language, input, expected);

    // recognizes _, $, #, . and @ as part of identifiers
    let input = "SELECT my_col$1#, col.2@ FROM tbl\r\n";
    let expected = r#"SELECT
  my_col$1#,
  col.2@
FROM
  tbl"#;
    assert_format(language, input, expected);

    // formats INSERT without INTO
    let input = "INSERT Customers (ID, MoneyBalance, Address, City) VALUES (12,-123.4, 'Skagen 2111','Stv');";
    let expected = r#"INSERT
  Customers (ID, MoneyBalance, Address, City)
VALUES
  (12, -123.4, 'Skagen 2111', 'Stv');"#;
    assert_format(language, input, expected);

    // recognizes ?[0-9]* placeholders
    let input = "SELECT ?1, ?25, ?;";
    let expected = r#"SELECT
  ?1,
  ?25,
  ?;"#;
    assert_format(language, input, expected);

    // formats SELECT query with CROSS APPLY
    let input = "SELECT a, b FROM t CROSS APPLY fn(t.id)";
    let expected = r#"SELECT
  a,
  b
FROM
  t
  CROSS APPLY fn(t.id)"#;
    assert_format(language, input, expected);

    // formats simple SELECT
    let input = "SELECT N, M FROM t";
    let expected = r#"SELECT
  N,
  M
FROM
  t"#;
    assert_format(language, input, expected);

    // formats simple SELECT with national characters
    let input = "SELECT N'value'";
    let expected = r#"SELECT
  N'value'"#;
    assert_format(language, input, expected);

    // formats SELECT query with OUTER APPLY
    let input = "SELECT a, b FROM t OUTER APPLY fn(t.id)";
    let expected = r#"SELECT
  a,
  b
FROM
  t
  OUTER APPLY fn(t.id)"#;
    assert_format(language, input, expected);

    // formats Oracle recursive sub queries
    let input = r#"WITH t1(id, parent_id) AS (
  -- Anchor member.
  SELECT
    id,
    parent_id
  FROM
    tab1
  WHERE
    parent_id IS NULL
  MINUS
    -- Recursive member.
  SELECT
    t2.id,
    t2.parent_id
  FROM
    tab1 t2,
    t1
  WHERE
    t2.parent_id = t1.id
) SEARCH BREADTH FIRST BY id SET order1,
another AS (SELECT * FROM dual)
SELECT id, parent_id FROM t1 ORDER BY order1;"#;
    let expected = r#"WITH t1(id, parent_id) AS (
  -- Anchor member.
  SELECT
    id,
    parent_id
  FROM
    tab1
  WHERE
    parent_id IS NULL
  MINUS
  -- Recursive member.
  SELECT
    t2.id,
    t2.parent_id
  FROM
    tab1 t2,
    t1
  WHERE
    t2.parent_id = t1.id
) SEARCH BREADTH FIRST BY id SET order1,
another AS (
  SELECT
    *
  FROM
    dual
)
SELECT
  id,
  parent_id
FROM
  t1
ORDER BY
  order1;"#;
    assert_format(language, input, expected);

    // formats Oracle recursive sub queries regardless of capitalization
    let input = r#"WITH t1(id, parent_id) AS (
  -- Anchor member.
  SELECT
    id,
    parent_id
  FROM
    tab1
  WHERE
    parent_id IS NULL
  MINUS
    -- Recursive member.
  SELECT
    t2.id,
    t2.parent_id
  FROM
    tab1 t2,
    t1
  WHERE
    t2.parent_id = t1.id
) SEARCH BREADTH FIRST by id set order1,
another AS (SELECT * FROM dual)
SELECT id, parent_id FROM t1 ORDER BY order1;"#;
    let expected = r#"WITH t1(id, parent_id) AS (
  -- Anchor member.
  SELECT
    id,
    parent_id
  FROM
    tab1
  WHERE
    parent_id IS NULL
  MINUS
  -- Recursive member.
  SELECT
    t2.id,
    t2.parent_id
  FROM
    tab1 t2,
    t1
  WHERE
    t2.parent_id = t1.id
) SEARCH BREADTH FIRST by id set order1,
another AS (
  SELECT
    *
  FROM
    dual
)
SELECT
  id,
  parent_id
FROM
  t1
ORDER BY
  order1;"#;
    assert_format(language, input, expected);
}

#[test]
fn n1ql_formatter() {
    let language = SqlLanguage::N1ql;
    behaves_like_sql_formatter(language);
    supports_strings(language, &["\"\"", "''", "``"]);
    supports_between(language);
    supports_schema(language);
    supports_operators(language, &["%", "==", "!="]);
    supports_join(language, &["FULL", "CROSS", "NATURAL"], &[]);

    // formats SELECT query with element selection expression
    let input = "SELECT order_lines[0].productId FROM orders;";
    let expected = r#"SELECT
  order_lines[0].productId
FROM
  orders;"#;
    assert_format(language, input, expected);

    // formats SELECT query with primary key querying
    let input = "SELECT fname, email FROM tutorial USE KEYS ['dave', 'ian'];";
    let expected = r#"SELECT
  fname,
  email
FROM
  tutorial
USE KEYS
  ['dave', 'ian'];"#;
    assert_format(language, input, expected);

    // formats INSERT with {} object literal
    let input = "INSERT INTO heroes (KEY, VALUE) VALUES ('123', {'id':1,'type':'Tarzan'});";
    let expected = r#"INSERT INTO
  heroes (KEY, VALUE)
VALUES
  ('123', {'id': 1, 'type': 'Tarzan'});"#;
    assert_format(language, input, expected);

    // formats INSERT with large object and array literals
    let input = "INSERT INTO heroes (KEY, VALUE) VALUES ('123', {'id': 1, 'type': 'Tarzan', 'array': [123456789, 123456789, 123456789, 123456789, 123456789], 'hello': 'world'});";
    let expected = r#"INSERT INTO
  heroes (KEY, VALUE)
VALUES
  (
    '123',
    {
      'id': 1,
      'type': 'Tarzan',
      'array': [
        123456789,
        123456789,
        123456789,
        123456789,
        123456789
      ],
      'hello': 'world'
    }
  );"#;
    assert_format(language, input, expected);

    // formats SELECT query with UNNEST top level reserver word
    let input = "SELECT * FROM tutorial UNNEST tutorial.children c;";
    let expected = r#"SELECT
  *
FROM
  tutorial
UNNEST
  tutorial.children c;"#;
    assert_format(language, input, expected);

    // formats SELECT query with NEST and USE KEYS
    let input = r#"SELECT * FROM usr
USE KEYS 'Elinor_33313792' NEST orders_with_users orders
ON KEYS ARRAY s.order_id FOR s IN usr.shipped_order_history END;"#;
    let expected = r#"SELECT
  *
FROM
  usr
USE KEYS
  'Elinor_33313792'
NEST
  orders_with_users orders ON KEYS ARRAY s.order_id FOR s IN usr.shipped_order_history END;"#;
    assert_format(language, input, expected);

    // formats explained DELETE query with USE KEYS and RETURNING
    let input = "EXPLAIN DELETE FROM tutorial t USE KEYS 'baldwin' RETURNING t";
    let expected = r#"EXPLAIN DELETE FROM
  tutorial t
USE KEYS
  'baldwin' RETURNING t"#;
    assert_format(language, input, expected);

    // formats UPDATE query with USE KEYS and RETURNING
    let input = "UPDATE tutorial USE KEYS 'baldwin' SET type = 'actor' RETURNING tutorial.type";
    let expected = r#"UPDATE
  tutorial
USE KEYS
  'baldwin'
SET
  type = 'actor' RETURNING tutorial.type"#;
    assert_format(language, input, expected);

    // recognizes $variables
    let input = "SELECT $variable;";
    let expected = "SELECT\r\n  $variable;";
    assert_format(language, input, expected);
}

#[test]
fn my_sql_formatter() {
    let language = SqlLanguage::MySql;
    behaves_like_maria_db_formatter(language);
    supports_operators(language, &["->", "->>"]);
}

#[test]
fn maria_db_formatter() {
    let language = SqlLanguage::MariaDb;
    behaves_like_maria_db_formatter(language);
}

#[test]
fn db2_formatter() {
    let language = SqlLanguage::Db2;
    behaves_like_sql_formatter(language);
    supports_create_table(language);
    supports_alter_table(language);
    supports_strings(language, &["\"\"", "''", "``"]);
    supports_between(language);
    supports_schema(language);
    supports_operators(language, &["%", "**", "!=", "!>", "!>", "||"]);

    // formats FETCH FIRST like LIMIT
    let input = "SELECT col1 FROM tbl ORDER BY col2 DESC FETCH FIRST 20 ROWS ONLY;";
    let expected = r#"SELECT
  col1
FROM
  tbl
ORDER BY
  col2 DESC
FETCH FIRST
  20 ROWS ONLY;"#;
    assert_format(language, input, expected);

    // formats only -- as a line comment
    let input = r#"SELECT col FROM
-- This is a comment
MyTable;"#;
    let expected = r#"SELECT
  col
FROM
  -- This is a comment
  MyTable;"#;
    assert_format(language, input, expected);

    // recognizes @ and # as part of identifiers
    let input = "SELECT col#1, @col2 FROM tbl";
    let expected = r#"SELECT
  col#1,
  @col2
FROM
  tbl"#;
    assert_format(language, input, expected);

    // recognizes :variables
    let input = "SELECT :variable;";
    let expected = r#"SELECT
  :variable;"#;
    assert_format(language, input, expected);
}

/// Core tests for all SQL formatters
fn behaves_like_sql_formatter(language: SqlLanguage) {
    supports_comments(language);
    supports_config_options(language);
    supports_operators(language, &["=", "+", "-", "*", "/", "<>", ">", "<", ">=", "<="]);

    // does nothing with empty input
    let input = "";
    let expected = "";
    let output = format(input, language, &FormatOptions::default());
    check(&output, expected);

    // formats lonely semicolon
    let input = ";";
    let expected = ";";
    assert_format(language, input, expected);

    // formats simple SELECT query
    let input = "SELECT count(*),Column1 FROM Table1;";
    let expected = r#"SELECT
  count(*),
  Column1
FROM
  Table1;"#;
    assert_format(language, input, expected);

    // formats complex SELECT
    let input = "SELECT DISTINCT name, ROUND(age/7) field1, 18 + 20 AS field2, 'some string' FROM foo;";
    let expected = r#"SELECT
  DISTINCT name,
  ROUND(age / 7) field1,
  18 + 20 AS field2,
  'some string'
FROM
  foo;"#;
    assert_format(language, input, expected);

    // formats SELECT with complex WHERE
    let input = r#"SELECT * FROM foo WHERE Column1 = 'testing'
AND ( (Column2 = Column3 OR Column4 >= NOW()) );"#;
    let expected = r#"SELECT
  *
FROM
  foo
WHERE
  Column1 = 'testing'
  AND (
    (
      Column2 = Column3
      OR Column4 >= NOW()
    )
  );"#;
    assert_format(language, input, expected);

    // formats SELECT with top level reserved words
    let input = r#"SELECT * FROM foo WHERE name = 'John' GROUP BY some_column
HAVING column > 10 ORDER BY other_column LIMIT 5;"#;
    let expected = r#"SELECT
  *
FROM
  foo
WHERE
  name = 'John'
GROUP BY
  some_column
HAVING
  column > 10
ORDER BY
  other_column
LIMIT
  5;"#;
    assert_format(language, input, expected);

    // formats LIMIT with two comma-separated values on single line
    let input = r#"LIMIT 5, 10;"#;
    let expected = r#"LIMIT
  5, 10;"#;
    assert_format(language, input, expected);

    // formats LIMIT of single value followed by another SELECT using commas
    let input = r#"LIMIT 5; SELECT foo, bar;"#;
    let expected = r#"LIMIT
  5;
SELECT
  foo,
  bar;"#;
    assert_format(language, input, expected);

    // formats LIMIT of single value and OFFSET
    let input = r#"LIMIT 5 OFFSET 8;"#;
    let expected = r#"LIMIT
  5 OFFSET 8;"#;
    assert_format(language, input, expected);

    // recognizes LIMIT in lowercase
    let input = r#"limit 5, 10;"#;
    let expected = r#"limit
  5, 10;"#;
    assert_format(language, input, expected);

    // preserves case of keywords
    let input = r#"select distinct * frOM foo WHERe a > 1 and b = 3"#;
    let expected = r#"select
  distinct *
frOM
  foo
WHERe
  a > 1
  and b = 3"#;
    assert_format(language, input, expected);

    // formats SELECT query with SELECT query inside it
    let input = r#"SELECT *, SUM(*) AS sum FROM (SELECT * FROM Posts LIMIT 30) WHERE a > b"#;
    let expected = r#"SELECT
  *,
  SUM(*) AS sum
FROM
  (
    SELECT
      *
    FROM
      Posts
    LIMIT
      30
  )
WHERE
  a > b"#;
    assert_format(language, input, expected);

    // formats simple INSERT query
    let input = r#"INSERT INTO Customers (ID, MoneyBalance, Address, City) VALUES (12,-123.4, 'Skagen 2111','Stv');"#;
    let expected = r#"INSERT INTO
  Customers (ID, MoneyBalance, Address, City)
VALUES
  (12, -123.4, 'Skagen 2111', 'Stv');"#;
    assert_format(language, input, expected);

    // formats open paren after comma
    let input = r#"WITH TestIds AS (VALUES (4),(5), (6),(7),(9),(10),(11)) SELECT * FROM TestIds;"#;
    let expected = r#"WITH TestIds AS (
  VALUES
    (4),
    (5),
    (6),
    (7),
    (9),
    (10),
    (11)
)
SELECT
  *
FROM
  TestIds;"#;
    assert_format(language, input, expected);

    // keeps short parenthesized list with nested parenthesis on single line
    let input = r#"SELECT (a + b * (c - NOW()));"#;
    let expected = r#"SELECT
  (a + b * (c - NOW()));"#;
    assert_format(language, input, expected);

    // breaks long parenthesized lists to multiple lines
    let input = r#"INSERT INTO some_table (id_product, id_shop, id_currency, id_country, id_registration) (
SELECT IF(dq.id_discounter_shopping = 2, dq.value, dq.value / 100),
IF (dq.id_discounter_shopping = 2, 'amount', 'percentage') FROM foo);"#;
    let expected = r#"INSERT INTO
  some_table (
    id_product,
    id_shop,
    id_currency,
    id_country,
    id_registration
  ) (
    SELECT
      IF(
        dq.id_discounter_shopping = 2,
        dq.value,
        dq.value / 100
      ),
      IF (
        dq.id_discounter_shopping = 2,
        'amount',
        'percentage'
      )
    FROM
      foo
  );"#;
    assert_format(language, input, expected);

    // formats simple UPDATE query
    let input = r#"UPDATE Customers SET ContactName='Alfred Schmidt', City='Hamburg' WHERE CustomerName='Alfreds Futterkiste';"#;
    let expected = r#"UPDATE
  Customers
SET
  ContactName = 'Alfred Schmidt',
  City = 'Hamburg'
WHERE
  CustomerName = 'Alfreds Futterkiste';"#;
    assert_format(language, input, expected);

    // formats simple DELETE query
    let input = r#"DELETE FROM Customers WHERE CustomerName='Alfred' AND Phone=5002132;"#;
    let expected = r#"DELETE FROM
  Customers
WHERE
  CustomerName = 'Alfred'
  AND Phone = 5002132;"#;
    assert_format(language, input, expected);

    // formats simple DROP query
    let input = r#"DROP TABLE IF EXISTS admin_role;"#;
    let expected = r#"DROP TABLE IF EXISTS admin_role;"#;
    assert_format(language, input, expected);

    // formats incomplete query
    let input = r#"SELECT count("#;
    let expected = r#"SELECT
  count("#;
    assert_format(language, input, expected);

    // formats UPDATE query with AS part
    let input =
        r#"UPDATE customers SET total_orders = order_summary.total  FROM ( SELECT * FROM bank) AS order_summary"#;
    let expected = r#"UPDATE
  customers
SET
  total_orders = order_summary.total
FROM
  (
    SELECT
      *
    FROM
      bank
  ) AS order_summary"#;
    assert_format(language, input, expected);

    // formats top-level and newline multi-word reserved words with inconsistent spacing
    let input = "SELECT * FROM foo LEFT \t   \r\n JOIN bar ORDER \r\n BY blah";
    let expected = "SELECT\r\n  *\r\nFROM\r\n  foo\r\n  LEFT \t   \r\n JOIN bar\r\nORDER \r\n BY\r\n  blah";
    assert_format(language, input, expected);

    // formats long double parenthized queries to multiple lines
    let input = r#"((foo = '0123456789-0123456789-0123456789-0123456789'))"#;
    let expected = r#"(
  (
    foo = '0123456789-0123456789-0123456789-0123456789'
  )
)"#;
    assert_format(language, input, expected);

    // formats short double parenthized queries to one line
    let input = r#"((foo = 'bar'))"#;
    let expected = r#"((foo = 'bar'))"#;
    assert_format(language, input, expected);

    // formats logical operators
    assert_format(language, r#"foo ALL bar"#, r#"foo ALL bar"#);
    assert_format(language, r#"foo = ANY (1, 2, 3)"#, r#"foo = ANY (1, 2, 3)"#);
    assert_format(language, r#"EXISTS bar"#, r#"EXISTS bar"#);
    assert_format(language, r#"foo IN (1, 2, 3)"#, r#"foo IN (1, 2, 3)"#);
    assert_format(language, r#"foo LIKE 'hello%'"#, r#"foo LIKE 'hello%'"#);
    assert_format(language, r#"foo IS NULL"#, r#"foo IS NULL"#);
    assert_format(language, r#"UNIQUE foo"#, r#"UNIQUE foo"#);

    // formats AND/OR operators
    assert_format(language, "foo AND bar", "foo\r\nAND bar");
    assert_format(language, "foo OR bar", "foo\r\nOR bar");

    // keeps separation between multiple statements
    assert_format(language, "foo;bar;", "foo;\r\nbar;");
    assert_format(language, "foo\r\n;bar;", "foo;\r\nbar;");
    assert_format(language, "foo\n\n\n;bar;\n\n", "foo;\r\nbar;");
    let input = r#"SELECT count(*),Column1 FROM Table1;
SELECT count(*),Column1 FROM Table2;"#;
    let expected = r#"SELECT
  count(*),
  Column1
FROM
  Table1;
SELECT
  count(*),
  Column1
FROM
  Table2;"#;
    assert_format(language, input, expected);

    // formats unicode correctly
    let input = r#"SELECT 结合使用, тест FROM table;"#;
    let expected = r#"SELECT
  结合使用,
  тест
FROM
  table;"#;
    assert_format(language, input, expected);

    // correctly indents create statement after select
    let input = r#"SELECT * FROM test;
CREATE TABLE TEST(id NUMBER NOT NULL, col1 VARCHAR2(20), col2 VARCHAR2(20));"#;
    let expected = r#"SELECT
  *
FROM
  test;
CREATE TABLE TEST(
  id NUMBER NOT NULL,
  col1 VARCHAR2(20),
  col2 VARCHAR2(20)
);"#;
    assert_format(language, input, expected);

    // correctly handles floats as single tokens
    let input = r#"SELECT 1e-9 AS a, 1.5e-10 AS b, 3.5E12 AS c, 3.5e12 AS d;"#;
    let expected = r#"SELECT
  1e-9 AS a,
  1.5e-10 AS b,
  3.5E12 AS c,
  3.5e12 AS d;"#;
    assert_format(language, input, expected);

    // does not split UNION ALL in half
    let input = r#"SELECT * FROM tbl1
UNION ALL
SELECT * FROM tbl2;"#;
    let expected = r#"SELECT
  *
FROM
  tbl1
UNION ALL
SELECT
  *
FROM
  tbl2;"#;
    assert_format(language, input, expected);

    // correctly formats hardcoded values in from statement
    let input = r#"SELECT Id FROM (values(1),(2),(3), (4)) as  b  (id)"#;
    let expected = r#"SELECT
  Id
FROM
  (
    values
      (1),
      (2),
      (3),
      (4)
  ) as b (id)"#;
    assert_format(language, input, expected);
}

/// Shared tests for MySQL and MariaDB
fn behaves_like_maria_db_formatter(language: SqlLanguage) {
    behaves_like_sql_formatter(language);
    supports_case(language);
    supports_create_table(language);
    supports_alter_table(language);
    supports_strings(language, &["\"\"", "''", "``"]);
    supports_between(language);
    supports_comments(language);
    supports_config_options(language);
    supports_operators(
        language,
        &["%", "&", "|", "^", "~", "!=", "!", "<=>", "<<", ">>", "&&", "||", ":="],
    );
    supports_join(
        language,
        &["FULL"],
        &[
            "STRAIGHT_JOIN",
            "NATURAL LEFT JOIN",
            "NATURAL LEFT OUTER JOIN",
            "NATURAL RIGHT JOIN",
            "NATURAL RIGHT OUTER JOIN",
        ],
    );

    // supports # comments
    let input = "SELECT a # comment\r\nFROM b # comment";
    let expected = r#"SELECT
  a # comment
FROM
  b # comment"#;
    assert_format(language, input, expected);

    // supports @variables
    let input = "SELECT @foo, @bar";
    let expected = r#"SELECT
  @foo,
  @bar"#;
    assert_format(language, input, expected);

    // supports setting variables: @var :=
    let input = "SET @foo := (SELECT * FROM tbl);";
    let expected = r#"SET
  @foo := (
    SELECT
      *
    FROM
      tbl
  );"#;
    assert_format(language, input, expected);
}
/// Tests for standard -- and /* *\/ comments
fn supports_comments(language: SqlLanguage) {
    // formats SELECT query with different comments
    let input = r#"
SELECT
/*
 * This is a block comment
 */
* FROM
-- This is another comment
MyTable -- One final comment
WHERE 1 = 2;"#;

    let expected = r#"SELECT
  /*
   * This is a block comment
   */
  *
FROM
  -- This is another comment
  MyTable -- One final comment
WHERE
  1 = 2;"#;
    assert_format(language, input, expected);

    // maintains block comment indentation
    let input = r#"SELECT
  /*
   * This is a block comment
   */
  *
FROM
  MyTable
WHERE
  1 = 2"#;

    let expected = input;
    assert_format(language, input, expected);

    // formats tricky line comments
    let input = "SELECT a--comment, here\r\nFROM b--comment";

    let expected = r#"SELECT
  a --comment, here
FROM
  b --comment"#;
    assert_format(language, input, expected);

    // formats line comments followed by semicolon
    let input = r#"
SELECT a FROM b
--comment
;"#;

    let expected = r#"SELECT
  a
FROM
  b --comment
;"#;
    assert_format(language, input, expected);

    // formats line comments followed by comma
    let input = r#"
SELECT a --comment
, b"#;

    let expected = r#"SELECT
  a --comment
,
  b"#;
    assert_format(language, input, expected);

    // formats line comments followed by close-paren
    let input = "SELECT ( a --comment\r\n )";

    let expected = r#"SELECT
  (a --comment
)"#;
    assert_format(language, input, expected);

    // formats line comments followed by open-paren
    let input = "SELECT a --comment\r\n()";

    let expected = r#"SELECT
  a --comment
  ()"#;
    assert_format(language, input, expected);

    // recognizes line-comments with Windows line-endings (converts them to UNIX)
    let input = "SELECT * FROM\r\n-- line comment 1\r\nMyTable -- line comment 2\r\n";
    let expected = "SELECT\r\n  *\r\nFROM\r\n  -- line comment 1\r\n  MyTable -- line comment 2";
    assert_format(language, input, expected);

    // formats query that ends with open comment
    let input = r#"
SELECT count(*)
/*Comment"#;

    let expected = r#"SELECT
  count(*)
  /*Comment"#;
    assert_format(language, input, expected);
}
/// Tests for all the config options
fn supports_config_options(language: SqlLanguage) {
    // supports indent option
    let input = r#"SELECT count(*),Column1 FROM Table1;"#;

    let expected = r#"SELECT
    count(*),
    Column1
FROM
    Table1;"#;

    let output = format(
        input,
        language,
        &FormatOptions {
            indentation: Indentation::FourSpaces,
            uppercase: false,
            lines_between_queries: 1,
            use_leading_comma: false,
        },
    );
    check(&output, expected);

    // supports linesBetweenQueries option
    let input = r#"SELECT * FROM foo; SELECT * FROM bar;"#;

    let expected = r#"SELECT
  *
FROM
  foo;

SELECT
  *
FROM
  bar;"#;

    let output = format(
        input,
        language,
        &FormatOptions {
            indentation: Indentation::TwoSpaces,
            uppercase: false,
            lines_between_queries: 2,
            use_leading_comma: false,
        },
    );
    check(&output, expected);

    // supports uppercase option
    let input = r#"select distinct * frOM foo left join bar WHERe cola > 1 and colb = 3"#;

    let expected = r#"SELECT
  DISTINCT *
FROM
  foo
  LEFT JOIN bar
WHERE
  cola > 1
  AND colb = 3"#;

    let output = format(
        input,
        language,
        &FormatOptions {
            indentation: Indentation::TwoSpaces,
            uppercase: true,
            lines_between_queries: 1,
            use_leading_comma: false,
        },
    );
    check(&output, expected);

    // supports indent option one tab
    let input = r#"SELECT count(*),Column1 FROM Table1;"#;

    let expected = "SELECT\n\tcount(*),\n\tColumn1\nFROM\n\tTable1;";

    let output = format(
        input,
        language,
        &FormatOptions {
            indentation: Indentation::OneTab,
            uppercase: false,
            lines_between_queries: 1,
            use_leading_comma: false,
        },
    );
    check(&output, expected);

    // supports leading comma option
    let input = r#"select f.title,
f.replacement_cost,
f.rental_rate,
r.return_date AS total_rentals FROM film f
GROUP by
f.title,
f.replacement_cost,
f.rental_rate"#;

    let expected = r#"SELECT
    f.title,
    f.replacement_cost,
    f.rental_rate,
    r.return_date AS total_rentals
FROM
    film f
GROUP BY
    f.title,
    f.replacement_cost,
    f.rental_rate"#;

    let output = format(
        input,
        language,
        &FormatOptions {
            indentation: Indentation::FourSpaces,
            uppercase: true,
            lines_between_queries: 1,
            use_leading_comma: false,
        },
    );
    check(&output, expected);

    let expected = r#"SELECT
    f.title
    , f.replacement_cost
    , f.rental_rate
    , r.return_date AS total_rentals
FROM
    film f
GROUP BY
    f.title
    , f.replacement_cost
    , f.rental_rate"#;

    let output = format(
        input,
        language,
        &FormatOptions {
            indentation: Indentation::FourSpaces,
            uppercase: true,
            lines_between_queries: 1,
            use_leading_comma: true,
        },
    );
    check(&output, expected);
}
/// Tests support for various operators
fn supports_operators(language: SqlLanguage, operators: &[&str]) {
    for op in operators {
        let input = &format!("foo{op}bar");
        let expected = &format!("foo {op} bar");
        assert_format(language, input, expected);
    }
}
/// Tests support for CASE [WHEN...] END syntax
fn supports_case(language: SqlLanguage) {
    // formats CASE ... WHEN with a blank expression
    let input = "CASE WHEN option = 'foo' THEN 1 WHEN option = 'bar' THEN 2 WHEN option = 'baz' THEN 3 ELSE 4 END;";

    let expected = r#"CASE
  WHEN option = 'foo' THEN 1
  WHEN option = 'bar' THEN 2
  WHEN option = 'baz' THEN 3
  ELSE 4
END;"#;
    assert_format(language, input, expected);

    // formats CASE ... WHEN with an expression
    let input = "CASE toString(getNumber()) WHEN 'one' THEN 1 WHEN 'two' THEN 2 WHEN 'three' THEN 3 ELSE 4 END;";

    let expected = r#"CASE
  toString(getNumber())
  WHEN 'one' THEN 1
  WHEN 'two' THEN 2
  WHEN 'three' THEN 3
  ELSE 4
END;"#;
    assert_format(language, input, expected);

    // formats CASE ... WHEN inside SELECT
    let input = "SELECT foo, bar, CASE baz WHEN 'one' THEN 1 WHEN 'two' THEN 2 ELSE 3 END FROM table";

    let expected = r#"SELECT
  foo,
  bar,
  CASE
    baz
    WHEN 'one' THEN 1
    WHEN 'two' THEN 2
    ELSE 3
  END
FROM
  table"#;
    assert_format(language, input, expected);

    // recognizes lowercase CASE ... END
    let input = "case when option = 'foo' then 1 else 2 end;";

    let expected = r#"case
  when option = 'foo' then 1
  else 2
end;"#;
    assert_format(language, input, expected);

    // ignores words CASE and END inside other strings
    let input = "SELECT CASEDATE, ENDDATE FROM table1;";

    let expected = r#"SELECT
  CASEDATE,
  ENDDATE
FROM
  table1;"#;
    assert_format(language, input, expected);

    // properly converts to uppercase in case statements
    let input = "case toString(getNumber()) when 'one' then 1 when 'two' then 2 when 'three' then 3 else 4 end;";

    let expected = r#"CASE
  toString(getNumber())
  WHEN 'one' THEN 1
  WHEN 'two' THEN 2
  WHEN 'three' THEN 3
  ELSE 4
END;"#;
    let output = format(
        input,
        language,
        &FormatOptions {
            indentation: Indentation::TwoSpaces,
            uppercase: true,
            lines_between_queries: 1,
            use_leading_comma: false,
        },
    );
    check(&output, expected);
}
/// Tests support for CREATE TABLE syntax
fn supports_create_table(language: SqlLanguage) {
    // formats short CREATE TABLE
    let input = "CREATE TABLE items (a INT PRIMARY KEY, b TEXT);";

    let expected = r#"CREATE TABLE items (a INT PRIMARY KEY, b TEXT);"#;
    assert_format(language, input, expected);

    // formats long CREATE TABLE
    let input = "CREATE TABLE items (a INT PRIMARY KEY, b TEXT, c INT NOT NULL, doggie INT NOT NULL);";

    let expected = r#"CREATE TABLE items (
  a INT PRIMARY KEY,
  b TEXT,
  c INT NOT NULL,
  doggie INT NOT NULL
);"#;
    assert_format(language, input, expected);
}
/// Tests support for ALTER TABLE syntax
fn supports_alter_table(language: SqlLanguage) {
    // formats ALTER TABLE ... ALTER COLUMN query
    let input = "ALTER TABLE supplier ALTER COLUMN supplier_name VARCHAR(100) NOT NULL;";

    let expected = r#"ALTER TABLE
  supplier
ALTER COLUMN
  supplier_name VARCHAR(100) NOT NULL;"#;
    assert_format(language, input, expected);
}
/// Tests support for ALTER TABLE ... MODIFY syntax
fn supports_alter_table_modify(language: SqlLanguage) {
    // formats ALTER TABLE ... MODIFY statement
    let input = "ALTER TABLE supplier MODIFY supplier_name char(100) NOT NULL;";

    let expected = r#"ALTER TABLE
  supplier
MODIFY
  supplier_name char(100) NOT NULL;"#;
    assert_format(language, input, expected);
}
/// Tests support for various string syntax
fn supports_strings(language: SqlLanguage, string_types: &[&str]) {
    if string_types.contains(&"\"\"") {
        // supports double-quoted strings
        let input = "\"foo JOIN bar\"";
        let expected = input;
        assert_format(language, input, expected);

        let input = "\"foo \\\" JOIN bar\"";
        let expected = input;
        assert_format(language, input, expected);
    }

    if string_types.contains(&"''") {
        // supports single-quoted strings
        let input = "'foo JOIN bar'";
        let expected = input;
        assert_format(language, input, expected);

        let input = "'foo \\' JOIN bar'";
        let expected = input;
        assert_format(language, input, expected);
    }

    if string_types.contains(&"``") {
        // supports backtick-quoted strings
        let input = "`foo JOIN bar`";
        let expected = input;
        assert_format(language, input, expected);

        let input = "`foo `` JOIN bar`";
        let expected = input;
        assert_format(language, input, expected);
    }

    if string_types.contains(&"U&\"\"") {
        // supports unicode double-quoted strings
        let input = "U&\"foo JOIN bar\"";
        let expected = input;
        assert_format(language, input, expected);

        let input = "U&\"foo \\\" JOIN bar\"";
        let expected = input;
        assert_format(language, input, expected);
    }

    if string_types.contains(&"U&''") {
        // supports single-quoted strings
        let input = "U&'foo JOIN bar'";
        let expected = input;
        assert_format(language, input, expected);

        let input = "U&'foo \\' JOIN bar'";
        let expected = input;
        assert_format(language, input, expected);
    }

    if string_types.contains(&"$$") {
        // supports dollar-quoted strings
        let input = "$xxx$foo $$ LEFT JOIN $yyy$ bar$xxx$";
        let expected = input;
        assert_format(language, input, expected);

        let input = "$$foo JOIN bar$$";
        let expected = input;
        assert_format(language, input, expected);

        let input = "$$foo $ JOIN bar$$";
        let expected = input;
        assert_format(language, input, expected);

        let input = "$$foo \r\n bar$$";
        let expected = input;
        assert_format(language, input, expected);
    }

    if string_types.contains(&"[]") {
        // supports [bracket-quoted identifiers]
        let input = "[foo JOIN bar]";
        let expected = input;
        assert_format(language, input, expected);

        let input = "[foo ]] JOIN bar]";
        let expected = input;
        assert_format(language, input, expected);
    }

    if string_types.contains(&"N''") {
        // supports T-SQL unicode strings
        let input = "N'foo JOIN bar'";
        let expected = input;
        assert_format(language, input, expected);

        let input = "N'foo \\' JOIN bar'";
        let expected = input;
        assert_format(language, input, expected);
    }
}
/// Tests support for BETWEEN _ AND _ syntax
fn supports_between(language: SqlLanguage) {
    // formats BETWEEN _ AND _ on single line
    let input = "foo BETWEEN bar AND baz";
    let expected = input;
    assert_format(language, input, expected);
}
/// Tests support for SET SCHEMA syntax
fn supports_schema(language: SqlLanguage) {
    // formats simple SET SCHEMA statements
    let input = "SET SCHEMA schema1;";
    let expected = r#"SET SCHEMA
  schema1;"#;
    assert_format(language, input, expected);
}
/// Tests support for various joins
fn supports_join(language: SqlLanguage, without: &[&str], additionally: &[&str]) {
    let is_supported_join = |join: &str| !without.iter().any(|unsupported| join.contains(unsupported));

    for join in ["CROSS JOIN", "NATURAL JOIN"] {
        if is_supported_join(join) {
            let input = &format!("SELECT * FROM tbl1 {join} tbl2");
            let expected = &format!(
                r#"SELECT
  *
FROM
  tbl1
  {join} tbl2"#
            );
            assert_format(language, input, expected);
        }
    }

    // <join> ::= [ <join type> ] JOIN
    //
    // <join type> ::= INNER | <outer join type> [ OUTER ]
    //
    // <outer join type> ::= LEFT | RIGHT | FULL

    let joins = [
        "JOIN",
        "INNER JOIN",
        "LEFT JOIN",
        "LEFT OUTER JOIN",
        "RIGHT JOIN",
        "RIGHT OUTER JOIN",
        "FULL JOIN",
        "FULL OUTER JOIN",
    ];
    for join in joins.iter().chain(additionally) {
        if is_supported_join(join) {
            let input = &format!(
                r#"SELECT customer_id.from, COUNT(order_id) AS total FROM customers
{join} orders ON customers.customer_id = orders.customer_id;"#
            );
            let expected = &format!(
                r#"SELECT
  customer_id.from,
  COUNT(order_id) AS total
FROM
  customers
  {join} orders ON customers.customer_id = orders.customer_id;"#
            );
            assert_format(language, input, expected);
        }
    }
}
