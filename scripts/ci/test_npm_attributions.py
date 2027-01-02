"""The published npm packages carry `ATTRIBUTIONS.md` after the release workflow rewrites their manifests."""

import json
import os
import shutil
import subprocess
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
NODE = ROOT / "crates/ts-pack-core-node"
WASM = ROOT / "crates/ts-pack-core-wasm"
NOTICE = "ATTRIBUTIONS.md"


def step_script(job: str, name: str) -> str:
    workflow = yaml.safe_load((ROOT / ".github/workflows/publish.yaml").read_text())
    script = next(step["run"] for step in workflow["jobs"][job]["steps"] if step.get("name") == name)
    return script.replace("${{ needs.prepare.outputs.version }}", "1.2.3")


def run_step(script: str, cwd: Path, env: dict[str, str] | None = None) -> None:
    subprocess.run(["bash", "-eo", "pipefail", "-c", script], cwd=cwd, env=env, check=True)


def test_platform_packages_keep_the_notice_through_create_npm_dirs(tmp_path: Path) -> None:
    shutil.copytree(NODE / "npm", tmp_path / "npm")
    (tmp_path / "artifacts").mkdir()
    # ~keep Stands in for `napi create-npm-dirs`, which rewrites `files` to the native binary alone.
    napi = tmp_path / "bin/napi"
    napi.parent.mkdir()
    napi.write_text(
        "#!/usr/bin/env bash\n"
        '[ "$1" = create-npm-dirs ] || exit 0\n'
        "for manifest in npm/*/package.json; do\n"
        '  jq \'.files = [.main]\' "$manifest" > "$manifest.new"\n'
        '  mv "$manifest.new" "$manifest"\n'
        "done\n"
    )
    napi.chmod(0o755)
    env = {**os.environ, "PATH": f"{napi.parent}{os.pathsep}{os.environ['PATH']}"}

    run_step(step_script("publish-node", "Prepare platform packages"), tmp_path, env)

    manifests = sorted(tmp_path.glob("npm/*/package.json"))
    assert len(manifests) == 7
    for manifest in manifests:
        data = json.loads(manifest.read_text())
        assert data["files"] == [data["main"], NOTICE], manifest
        assert (manifest.parent / NOTICE).is_file(), manifest


def test_wasm_package_ships_the_notice(tmp_path: Path) -> None:
    shutil.copy(WASM / "package.json", tmp_path)
    shutil.copy(WASM / NOTICE, tmp_path)
    (tmp_path / "pkg").mkdir()
    (tmp_path / "pkg/package.json").write_text(json.dumps({"files": ["ts_pack_core_wasm.js"]}))

    run_step(step_script("build-wasm", "Patch WASM package.json"), tmp_path)

    assert (tmp_path / "pkg" / NOTICE).read_bytes() == (WASM / NOTICE).read_bytes()
    assert json.loads((tmp_path / "pkg/package.json").read_text())["files"] == ["ts_pack_core_wasm.js", NOTICE]
