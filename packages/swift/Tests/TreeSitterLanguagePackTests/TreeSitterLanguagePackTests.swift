import XCTest
import Foundation

import TreeSitterLanguagePack
import SwiftTreeSitter

// Requires the native `tree-sitter-language-pack-swift` + `ts-pack-core-ffi` Rust crates to
// be built and wired via `scripts/setup-swift-bridge.sh` (see `mise run swift:bridge release`
// and .github/workflows/ci-swift.yaml), compiled with TSLP_LINK_MODE=static and TSLP_LANGUAGES=mojo,nim,norg
// (see mise-tasks/swift/bridge.sh). Every test below that needs a real grammar (parsing, root-node
// kind, `process()`) uses "nim", one of those three statically-compiled languages, so this
// suite needs no network access and no warm download cache. "python"/"rust"/"markdown"
// appear only as literal data values in the pure language-detection tests below, which
// consult a static extension/shebang lookup table and never touch a parser.

/// Pure functions that need no grammar at all: extension/path/shebang lookup tables.
final class LanguageDetectionTests: XCTestCase {
    func testDetectLanguageFromExtensionMapsPyToPython() {
        XCTAssertEqual(
            TreeSitterLanguagePack.detectLanguageFromExtension(ext: "py"),
            "python",
            "\"py\" is a well-known extension and must resolve to \"python\""
        )
    }

    func testDetectLanguageFromExtensionIsCaseInsensitive() {
        XCTAssertEqual(
            TreeSitterLanguagePack.detectLanguageFromExtension(ext: "RS"),
            "rust",
            "extension matching must be case-insensitive per documented behavior"
        )
    }

    func testDetectLanguageFromExtensionReturnsNilForUnknownExtension() {
        XCTAssertNil(TreeSitterLanguagePack.detectLanguageFromExtension(ext: "this-extension-does-not-exist"))
    }

    func testDetectLanguageFromPathMatchesRustFile() {
        XCTAssertEqual(TreeSitterLanguagePack.detectLanguageFromPath(path: "src/main.rs"), "rust")
    }

    func testDetectLanguageFromPathReturnsNilWithoutExtension() {
        XCTAssertNil(
            TreeSitterLanguagePack.detectLanguageFromPath(path: "Makefile"),
            "a path with no extension has nothing to detect from"
        )
    }

    func testDetectLanguageFromContentMatchesPythonShebang() {
        XCTAssertEqual(
            TreeSitterLanguagePack.detectLanguageFromContent(content: "#!/usr/bin/env python3\npass"),
            "python"
        )
    }

    func testDetectLanguageFromContentReturnsNilWithoutShebang() {
        XCTAssertNil(TreeSitterLanguagePack.detectLanguageFromContent(content: "no shebang here"))
    }

    func testDetectLanguageAliasResolvesPathExtension() {
        XCTAssertEqual(
            TreeSitterLanguagePack.detectLanguage(path: "README.md"),
            "markdown",
            "detectLanguage is documented as a path/extension detection alias"
        )
    }
}

/// Bundled query lookup: also pure, no grammar required.
final class BundledQueryTests: XCTestCase {
    func testGetHighlightsQueryReturnsNilForUnknownLanguage() {
        XCTAssertNil(TreeSitterLanguagePack.getHighlightsQuery(language: "this-language-does-not-exist"))
    }
}

/// Registry checks against "nim", which the Swift bridge build compiles in statically
/// (TSLP_LANGUAGES=mojo,nim,norg), so these never touch the network.
final class RegistryTests: XCTestCase {
    private func makePack() throws -> Pack {
        try TreeSitterLanguagePack.packWithConfig("{}")
    }

    func testHasLanguageIsTrueForStaticallyCompiledLanguage() throws {
        let pack = try makePack()
        XCTAssertTrue(
            pack.hasLanguage(name: "nim"),
            "nim is compiled in by the swift build task (TSLP_LANGUAGES=mojo,nim,norg)"
        )
    }

    func testHasLanguageIsFalseForUnknownLanguage() throws {
        let pack = try makePack()
        XCTAssertFalse(pack.hasLanguage(name: "totally-bogus-language-name"))
    }

    func testAvailableLanguagesContainsStaticallyCompiledLanguage() throws {
        let pack = try makePack()
        XCTAssertTrue(pack.availableLanguages().contains("nim"))
    }

    func testLanguageCountMatchesAvailableLanguagesCount() throws {
        let pack = try makePack()
        let count = pack.languageCount()
        let names = pack.availableLanguages()
        XCTAssertEqual(
            count,
            UInt(names.count),
            "languageCount() must always equal availableLanguages().count; a mismatch means one of the two "
                + "accessors is stale relative to the other"
        )
    }
}

/// Real parsing through the upstream SwiftTreeSitter.Parser, mirroring
/// CapsulePassthroughTests.swift's hand-written pattern: `getLanguage()` hands back a real
/// `SwiftTreeSitter.Language` capsule usable directly with `SwiftTreeSitter.Parser`.
///
/// Uses "nim" (statically compiled, see the file-header comment) rather than "python": the
/// upstream e2e CapsulePassthroughTests.swift precedent parses python, but that grammar is
/// not one of TSLP_LANGUAGES=mojo,nim,norg baked into this package's build, so it would make
/// this suite network-dependent.
final class ParsingTests: XCTestCase {
    // parsers/nim/src/grammar.json names its start rule "module", and node-types.json
    // confirms "module" is a named node type — verified directly against the grammar
    // sources vendored in this repo, not assumed from another language's doc example.
    func testGetLanguageProducesAParserUsableNimLanguage() throws {
        let nimLanguage = try TreeSitterLanguagePack.getLanguage(name: "nim")

        var parser = Parser()
        try parser.setLanguage(nimLanguage)

        let tree = try XCTUnwrap(parser.parse("echo \"hello\""), "parsing valid nim source must produce a tree")
        let root = try XCTUnwrap(tree.rootNode)

        XCTAssertEqual(root.nodeType, "module", "nim's tree-sitter grammar names its root node \"module\"")
    }

    // fixtures/smoke/nim.json asserts `not_error` for this exact source, so it is
    // known-valid nim, not a guess.
    func testProcessEchoesBackTheRequestedLanguageForValidNim() throws {
        let configObj = try TreeSitterLanguagePack.processConfigFromJson("{\"language\":\"nim\"}")
        let result = try TreeSitterLanguagePack.process(source: "echo \"hello\"", config: configObj)

        XCTAssertEqual(result.language, "nim")
    }

    // Structure extraction is tested through "mojo", not "nim". `structure_kind_at()` in
    // crates/ts-pack-core/src/intel/intelligence.rs matches an exact, hardcoded set of
    // tree-sitter node kind names, and nim's grammar (parsers/nim/src/node-types.json) uses
    // none of them — its declarations are named `declaration` / `declColonEquals` — so a nim
    // structure assertion would be vacuous. mojo is Python-derived and its
    // parsers/mojo/src/node-types.json declares both `function_definition` and
    // `class_definition` as named nodes (verified against the vendored grammar, not assumed),
    // which `structure_kind_at()` maps to `Function` and `Class`. mojo is in the
    // TSLP_LANGUAGES=mojo,nim,norg set baked into this package, so this stays offline.
    //
    // This test exists because every other test in this suite reads only scalar fields off
    // `process()`. That left the whole structure path — and any per-element decoding a future
    // binding shape introduces for it — completely unexercised: alef 0.87.0's first-class
    // promotion made `process()` throw a DecodingError on every source containing structure,
    // and all 17 tests here still passed. Assert on a real structure item, not just a count,
    // so that the element representation is actually exercised. ~keep
    func testProcessExtractsStructureItemsForMojo() throws {
        let configObj = try TreeSitterLanguagePack.processConfigFromJson("{\"language\":\"mojo\"}")
        let result = try TreeSitterLanguagePack.process(
            source: "def greet():\n    pass\n\nclass Greeter:\n    pass\n",
            config: configObj
        )

        // Asserted as the typed enum, in source order, rather than via `kind.toString()`.
        // `StructureKind` decodes from serde's external tagging through a hand-written
        // `init(from:)`; comparing the decoded case is what proves that decoder ran and
        // mapped the wire tag correctly. A string comparison would also pass on
        // `.other(field0: "Function")`, which is the exact shape a broken decoder produces. ~keep
        XCTAssertEqual(result.structure.map(\.kind), [.function, .class],
                       "mojo `def` then `class` must decode as Function then Class, in source order")
        XCTAssertEqual(result.structure.map(\.name), ["greet", "Greeter"],
                       "structure items must carry the declared names")
    }
}

/// Error paths: unknown languages and invalid configuration must fail loudly, never
/// silently succeed with garbage output.
final class ErrorHandlingTests: XCTestCase {
    func testGetLanguageThrowsForUnknownLanguage() {
        XCTAssertThrowsError(try TreeSitterLanguagePack.getLanguage(name: "this-language-does-not-exist-anywhere"))
    }

    func testProcessThrowsForEmptyLanguageName() throws {
        let configObj = try TreeSitterLanguagePack.processConfigFromJson("{\"language\":\"\"}")
        XCTAssertThrowsError(try TreeSitterLanguagePack.process(source: "hello", config: configObj))
    }
}

final class IncrementalParsingTests: XCTestCase {
    func testEditedTreeCanBeReusedWithoutTransferringOwnership() throws {
        let pack = try TreeSitterLanguagePack.packWithConfig("{}")
        let parser = try pack.parser(name: "nim")
        let original = try XCTUnwrap(parser.parse("let x = 1\n"))
        let edited = try original.edited(
            TreeSitterLanguagePack.InputEdit(
                startByte: 8,
                oldEndByte: 9,
                newEndByte: 10,
                startPosition: TreeSitterLanguagePack.Point(row: 0, column: 8),
                oldEndPosition: TreeSitterLanguagePack.Point(row: 0, column: 9),
                newEndPosition: TreeSitterLanguagePack.Point(row: 0, column: 10)
            )
        )

        XCTAssertNotNil(parser.parseIncremental("let x = 12\n", previousTree: edited))
        XCTAssertNotNil(parser.parseIncremental("let x = 12\n", previousTree: edited))
    }
}
