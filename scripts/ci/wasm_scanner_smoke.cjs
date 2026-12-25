// Loads a wasm-pack nodejs package and parses one snippet per grammar. A scanner that imports a
// symbol wasm32 does not provide links cleanly and fails only when the module is loaded.
const path = require("node:path");

const SNIPPETS = {
  mojo: "fn main():\n    pass\n",
  nim: 'echo "hello"\n',
  perl: "my $x = q{a};\nprint <<END;\nbody\nEND\n",
  tmux: "set -g mouse on\n",
};

const [packageDir] = process.argv.slice(2);
if (!packageDir) {
  throw new Error("usage: wasm_scanner_smoke.cjs <wasm-pack nodejs package directory>");
}
const pack = require(path.resolve(packageDir, "ts_pack_core_wasm.js"));

function parse(language, source) {
  const config = pack.WasmProcessConfig.default();
  config.language = language;
  return pack.process(source, config);
}

for (const [language, source] of Object.entries(SNIPPETS)) {
  const errors = parse(language, source).metrics.errorCount;
  if (errors > 0) {
    throw new Error(`${language}: parsed with ${errors} error nodes`);
  }
  process.stdout.write(`OK: ${language}\n`);
}

// gitcommit is selected by the build but on the default wasm skip list.
for (const language of ["gitcommit", "not-a-language"]) {
  let rejected = false;
  try {
    parse(language, "x");
  } catch {
    rejected = true;
  }
  if (!rejected) {
    throw new Error(`${language} was accepted`);
  }
  process.stdout.write(`OK: ${language} is absent\n`);
}
