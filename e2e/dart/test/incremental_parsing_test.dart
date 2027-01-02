import 'package:test/test.dart';
import 'package:tree_sitter_language_pack/tree_sitter_language_pack.dart';

void main() {
  setUpAll(RustLib.init);
  tearDownAll(RustLib.dispose);

  test('reuses an edited tree across parses', () async {
    final pack = await TreeSitterLanguagePackBridge.packWithConfig();
    final parser = await pack.parser(name: 'python');
    final original = (await parser.parse(source: "x = 'é'\n"))!;
    final edited = await original.edited(
      edit: InputEdit(
        startByte: BigInt.from(5),
        oldEndByte: BigInt.from(7),
        newEndByte: BigInt.from(9),
        startPosition: Point(row: BigInt.from(0), column: BigInt.from(5)),
        oldEndPosition: Point(row: BigInt.from(0), column: BigInt.from(7)),
        newEndPosition: Point(row: BigInt.from(0), column: BigInt.from(9)),
      ),
    );
    const source = "x = '🙂'\n";
    final fresh = (await parser.parse(source: source))!;
    final expected = await (await fresh.rootNode()).toSexp();
    for (var run = 0; run < 2; run++) {
      final tree = await parser.parseIncremental(
        source: source,
        oldTree: edited,
      );
      expect(await (await tree!.rootNode()).toSexp(), expected);
    }
  });
}
