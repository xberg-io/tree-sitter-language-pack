const std = @import("std");
const tslp = @import("tree_sitter_language_pack");

// These tests require the native `ts_pack_core_ffi` library to have been built
// with at least `python` statically compiled in (TSLP_LANGUAGES must include
// "python"). The CI workflow (.github/workflows/ci-zig.yaml) builds with
// TSLP_LANGUAGES=python,rust,javascript,typescript,go,html,css,json,mojo,nim,norg,
// so "python" is guaranteed present without any network access. Do not add
// assertions here that depend on languages outside that set, or on
// auto-download (`get_language`/`has_language` for genuinely unknown names
// resolve to `LanguageNotFound` from the manifest lookup itself, before any
// network call is attempted). ~keep

test "should_return_module_root_kind_when_parsing_valid_python_source" {
    const source = "x = 1\n";

    var pack = try tslp.pack_with_config("{}");
    defer pack.free();

    var parser = try pack.parser("python");
    defer parser.free();

    // ~keep A null tree means no grammar was linked in. That is a failure, not a
    // skip: `zig build test` exits 0 on skipped tests, so skipping here would
    // restore the green-on-nothing suite this file exists to replace.
    var tree = (try parser.parse(source)) orelse
        return error.ParserReturnedNoTree;
    defer tree.free();

    var root = try tree.root_node();
    defer root.free();

    const kind = try root.kind();
    defer std.heap.c_allocator.free(kind);
    try std.testing.expectEqualStrings("module", kind);

    try std.testing.expect(try root.is_named());
    try std.testing.expect(!(try root.has_error()));
    try std.testing.expectEqual(@as(u64, 0), try root.start_byte());
    try std.testing.expectEqual(@as(u64, source.len), try root.end_byte());
    try std.testing.expect((try root.child_count()) > 0);
}

test "should_report_error_nodes_when_parsing_syntactically_invalid_python_source" {
    // Unterminated function signature: tree-sitter must recover with a
    // partial tree carrying ERROR/MISSING nodes, not fail parsing outright.
    const source = "def broken(\n";

    var pack = try tslp.pack_with_config("{}");
    defer pack.free();

    var parser = try pack.parser("python");
    defer parser.free();

    var tree = (try parser.parse(source)) orelse
        return error.ParserReturnedNoTree;
    defer tree.free();

    var root = try tree.root_node();
    defer root.free();

    try std.testing.expect(try root.has_error());
}

test "should_map_py_extension_to_python_when_detecting_language_from_extension" {
    const got = try tslp.detect_language_from_extension("py");
    try std.testing.expect(got != null);
    defer std.heap.c_allocator.free(got.?);
    try std.testing.expectEqualStrings("python", got.?);
}

test "should_report_local_python_parser_availability_without_network_when_queried_via_registry" {
    var pack = try tslp.pack_with_config("{}");
    defer pack.free();

    // `has_parser` is documented to never perform network I/O, so this is a
    // deterministic, offline assertion that the statically compiled "python"
    // grammar this test suite depends on is actually linked in.
    try std.testing.expect(try pack.has_parser("python"));
}

test "should_report_parser_unavailable_when_registry_queried_for_unknown_language" {
    var pack = try tslp.pack_with_config("{}");
    defer pack.free();

    try std.testing.expect(!(try pack.has_parser("this-language-definitely-does-not-exist-xyz")));
}

test "should_not_return_a_language_when_getting_unknown_language" {
    // ~keep `Pack.language` documents two failure modes for a name it cannot
    // supply: `LanguageNotFound` when the manifest is readable and does not
    // list it, and `Download` when the manifest itself cannot be fetched --
    // which is what CI hits, because the release artifacts for the version
    // under test are not published while that version is being tested. Pinning
    // either one makes the assertion depend on network reachability, so this
    // asserts the only thing that is invariant: the call does not hand back a
    // language. The binding returns `Error!Language`, so any success here is a
    // bug rather than a null payload to check.
    var pack = try tslp.pack_with_config("{}");
    defer pack.free();

    if (pack.language("this-language-definitely-does-not-exist-xyz")) |language| {
        var resolved = language;
        resolved.free();
        return error.UnknownLanguageResolved;
    } else |err| switch (err) {
        tslp.Error.LanguageNotFound, tslp.Error.Download => {},
        else => return err,
    }
}

test "should_report_nonzero_language_count_when_pack_queried" {
    var pack = try tslp.pack_with_config("{}");
    defer pack.free();

    try std.testing.expect((try pack.language_count()) > 0);
    try std.testing.expect(try pack.has_language("python"));
}

test "reuses an edited tree and keeps the original coordinates" {
    const before = "x = 'é'\ny = 1\n";
    const after = "x = '🙂'\ny = 1\n";
    var pack = try tslp.pack_with_config("{}");
    defer pack.free();

    var parser = try pack.parser("python");
    defer parser.free();

    var original = (try parser.parse(before)) orelse return error.ParserReturnedNoTree;
    defer original.free();
    var original_root = try original.root_node();
    defer original_root.free();

    const edit = tslp.InputEdit{
        .start_byte = 5,
        .old_end_byte = 7,
        .new_end_byte = 9,
        .start_position = .{ .row = 0, .column = 5 },
        .old_end_position = .{ .row = 0, .column = 7 },
        .new_end_position = .{ .row = 0, .column = 9 },
    };
    const edit_json = try std.json.Stringify.valueAlloc(std.testing.allocator, edit, .{});
    defer std.testing.allocator.free(edit_json);
    var edited = try original.edited(edit_json);
    defer edited.free();
    var incremental = (try parser.parse_incremental(after, edited)) orelse return error.ParserReturnedNoTree;
    defer incremental.free();
    var root = try incremental.root_node();
    defer root.free();
    try std.testing.expect(!(try root.has_error()));
    try std.testing.expectEqual(@as(u64, after.len), try root.end_byte());
    try std.testing.expectEqual(@as(u64, before.len), try original_root.end_byte());
}
