//! Valid input that older grammar pins (#216, #217, #220, #269) parsed with ERROR nodes.
#![allow(clippy::unwrap_used, clippy::expect_used)] // ~keep: a failed setup step in a test must abort loudly

use tree_sitter_language_pack::Pack;

fn assert_parses_cleanly(language: &str, source: &str) -> String {
    let mut parser = Pack::new()
        .parser(language)
        .unwrap_or_else(|e| panic!("{language} grammar required; include it in TSLP_LANGUAGES: {e}"));
    let tree = parser.parse(source).unwrap();
    let root = tree.root_node();
    let sexp = root.to_sexp();
    assert!(!root.has_error(), "{language} parsed {source:?} with errors: {sexp}");
    assert_eq!(root.end_byte(), source.len());
    sexp
}

#[test]
fn bash_for_loop_without_in_list_or_separator_before_do() {
    let sexp = assert_parses_cleanly("bash", "for arg do echo \"$arg\"; done\n");
    assert!(
        sexp.starts_with("(program (for_statement variable: (variable_name)"),
        "{sexp}"
    );
}

#[test]
fn bash_read_write_redirect() {
    let sexp = assert_parses_cleanly("bash", "exec 3<>/dev/tcp/localhost/80\n");
    assert!(sexp.contains("(file_redirect descriptor: (file_descriptor)"), "{sexp}");
}

#[test]
fn c_has_include_with_system_header_argument() {
    let sexp = assert_parses_cleanly("c", "#if __has_include(<stdio.h>)\n#endif\n");
    assert!(sexp.contains("(system_lib_string)"), "{sexp}");
}

#[test]
fn dockerfile_legacy_env_value_with_spaces() {
    let sexp = assert_parses_cleanly("dockerfile", "ENV LEGACY some value here\n");
    assert!(sexp.contains("(env_instruction (env_pair"), "{sexp}");
}

#[test]
fn zig_destructuring_declarations() {
    let source = concat!(
        "fn f() void {\n",
        "    const a, const b = .{ 1, 2 };\n",
        "    var c: u8, var d: u8 = .{ 3, 4 };\n",
        "    _ = .{ a, b, c, d };\n",
        "}\n",
    );
    let sexp = assert_parses_cleanly("zig", source);
    assert!(
        sexp.contains("(variable_declaration (identifier) (identifier) (anonymous_struct_initializer"),
        "{sexp}"
    );
    assert!(
        sexp.contains("(variable_declaration (identifier) type: (builtin_type) (identifier) type: (builtin_type)"),
        "{sexp}"
    );
}

#[test]
fn bash_accepts_a_variable_substring_offset() {
    assert_parses_cleanly("bash", "c=\"${s:$i:1}\"\n");
}

#[test]
fn dockerfile_accepts_eof_and_crlf_continuations() {
    assert_parses_cleanly("dockerfile", "FROM alpine\nRUN echo done");
    assert_parses_cleanly("dockerfile", "FROM alpine\r\nRUN apk add \\\r\n    curl\r\n");
}

#[test]
fn sql_accepts_dollar_quoted_function_body() {
    assert_parses_cleanly(
        "sql",
        "CREATE FUNCTION f() RETURNS integer AS $$begin return 1; end$$ LANGUAGE plpgsql;",
    );
}

#[test]
fn sql_accepts_psql_meta_commands() {
    let sexp = assert_parses_cleanly("sql", "\\c analytics\nSELECT 1;\n");
    assert!(sexp.starts_with("(program (meta_command)"), "{sexp}");
}

#[test]
fn sql_accepts_sqlite_pragma_and_conflict_clause() {
    assert_parses_cleanly("sql", "PRAGMA foreign_keys = ON;");
    assert_parses_cleanly("sql", "INSERT OR REPLACE INTO tags (id, label) VALUES (1, 'a');");
}

#[test]
fn sql_accepts_set_lists_conflict_targets_and_delete_using() {
    assert_parses_cleanly("sql", "SET search_path TO app, public;");
    assert_parses_cleanly(
        "sql",
        "INSERT INTO tags (id, label) VALUES (1, 'a') ON CONFLICT (id) DO UPDATE SET label = EXCLUDED.label;",
    );
    assert_parses_cleanly("sql", "UPDATE tags SET (label, weight) = ('a', 1) WHERE id = 1;");
    assert_parses_cleanly("sql", "DELETE FROM tags USING old_tags WHERE tags.id = old_tags.id;");
}

#[test]
fn groovy_accepts_left_shift() {
    assert_parses_cleanly("groovy", "x = 1 << 2\n");
    let sexp = assert_parses_cleanly("groovy", "options.compilerArgs << '-parameters'\n");
    assert!(sexp.contains("(operators) (string)"), "{sexp}");
}

#[test]
fn orchard_css_and_javascript_accept_common_syntax() {
    assert_parses_cleanly("css", "@media (min-width: 10px) { .card:hover { color: red; } }\n");
    assert_parses_cleanly("javascript", "export const lookup = (item) => item?.value ?? 0;\n");
}

#[test]
fn orchard_java_exposes_string_template_boundaries() {
    let sexp = assert_parses_cleanly("java", r#"class X { String f(String s) { return STR."hi \{s}"; } }"#);
    assert!(
        sexp.contains("(string_literal (string_template_begin) (identifier) (string_template_end))"),
        "{sexp}"
    );
}

#[test]
fn orchard_python_gives_bitwise_and_precedence_over_xor() {
    let sexp = assert_parses_cleanly("python", "value = a ^ b & c\n");
    assert!(
        sexp.contains("(binary_operator left: (identifier) right: (binary_operator"),
        "{sexp}"
    );
}

#[test]
fn orchard_rust_accepts_a_trailing_comma_in_macro_declarations() {
    let sexp = assert_parses_cleanly("rust", "macro m($value:expr,) { $value }");
    assert!(
        sexp.starts_with("(source_file (macro_definition_v2 name: (identifier)"),
        "{sexp}"
    );
}

#[test]
fn sql_accepts_named_bind_parameters_alongside_postgres_casts() {
    assert_parses_cleanly("sql", "SELECT id::text FROM t WHERE id = :id AND kind = :kind;");
}

#[test]
fn sql_accepts_snowflake_clone_and_asof_joins() {
    assert_parses_cleanly("sql", "CREATE TABLE orders_backup CLONE prod.staging.orders;");
    assert_parses_cleanly("sql", "SELECT * FROM trades ASOF LEFT JOIN quotes USING (symbol, ts);");
}

#[test]
fn bash_keeps_newline_separated_assignments_out_of_the_next_command() {
    let sexp = assert_parses_cleanly("bash", "a=1 b=2\nfoo\n");
    assert!(
        sexp.starts_with("(program (variable_assignments (variable_assignment"),
        "{sexp}"
    );
    assert!(sexp.ends_with("(command name: (command_name (word))))"), "{sexp}");
}

#[test]
fn bash_ends_a_three_stage_pipeline_at_a_newline() {
    let sexp = assert_parses_cleanly("bash", "a | b | c\nd x 2>/dev/null\n");
    assert!(sexp.starts_with("(program (pipeline "), "{sexp}");
    assert!(
        sexp.contains("(redirected_statement body: (command name: (command_name (word)) argument: (word))"),
        "{sexp}"
    );
}

#[test]
fn bash_parses_coproc_inside_a_function() {
    let sexp = assert_parses_cleanly("bash", "f() {\n  coproc R { cat; }\n}\n");
    assert!(
        sexp.contains("(coproc_statement name: (variable_name) body: (compound_statement"),
        "{sexp}"
    );
}

#[test]
fn make_accepts_parentheses_inside_a_shell_function() {
    let sexp = assert_parses_cleanly("make", "X := $(shell echo 'a(b)')\n");
    assert!(sexp.contains("(shell_function (shell_command))"), "{sexp}");
}

#[test]
fn sql_accepts_identity_columns() {
    assert_parses_cleanly("sql", "CREATE TABLE t (id INT GENERATED BY DEFAULT AS IDENTITY);");
}

#[test]
fn sql_accepts_dollar_named_parameters() {
    assert_parses_cleanly("sql", "SELECT * FROM t WHERE id = $id;");
}
