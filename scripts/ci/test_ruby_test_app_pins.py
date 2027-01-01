"""Keep Ruby registry pins checkable after generator quoting changes."""

from pathlib import Path

import pytest

from scripts import check_test_app_pins


@pytest.mark.parametrize("name_quote", ["'", '"'])
@pytest.mark.parametrize("version_quote", ["'", '"'])
def test_ruby_pin_preserves_valid_quoting_when_checking_and_fixing(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, name_quote: str, version_quote: str
) -> None:
    app = tmp_path / "test_apps/ruby"
    app.mkdir(parents=True)
    source = f"gem {name_quote}tree_sitter_language_pack{name_quote}, {version_quote}1.22.2{version_quote}\n"
    manifest = app / "Gemfile"
    manifest.write_text(source)
    monkeypatch.setattr(check_test_app_pins, "ROOT", tmp_path)
    pin = next(pin for pin in check_test_app_pins.PINS if pin.app == "ruby")

    findings, changed = check_test_app_pins.check_pin(pin, "2.0.0", fix=False)
    assert [finding.detail for finding in findings] == ["pinned to 1.22.2, expected 2.0.0"]
    assert changed is False
    assert manifest.read_text() == source

    findings, changed = check_test_app_pins.check_pin(pin, "2.0.0", fix=True)
    assert findings == []
    assert changed is True
    assert manifest.read_text() == source.replace("1.22.2", "2.0.0")
    assert check_test_app_pins.check_pin(pin, "2.0.0", fix=False) == ([], False)


def test_missing_ruby_pin_still_fails_closed(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    app = tmp_path / "test_apps/ruby"
    app.mkdir(parents=True)
    (app / "Gemfile").write_text('gem "rspec", "~> 3.13"\n')
    monkeypatch.setattr(check_test_app_pins, "ROOT", tmp_path)
    pin = next(pin for pin in check_test_app_pins.PINS if pin.app == "ruby")
    findings, changed = check_test_app_pins.check_pin(pin, "2.0.0", fix=True)
    assert len(findings) == 1
    assert findings[0].detail.startswith("pattern matched nothing:")
    assert changed is False


@pytest.mark.parametrize("release", ["2.5.0-rc.1", "2.5.0"])
@pytest.mark.parametrize(
    ("app", "template"),
    [
        ("go_e2e", '[crates.e2e.packages.go]\nversion = "v{}"\n'),
        ("php", "PINNED_VERSION='{}'\n"),
        ("c", "VERSION='{}'\n"),
        ("zig", "/releases/download/v{0}/tree-sitter-language-pack-zig-v{0}-aarch64-apple-darwin.tar.gz\n"),
    ],
)
def test_pin_moves_onto_and_off_a_prerelease(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, app: str, template: str, release: str
) -> None:
    monkeypatch.setattr(check_test_app_pins, "ROOT", tmp_path)
    for pin in (pin for pin in check_test_app_pins.PINS if pin.app == app):
        manifest = tmp_path / pin.path
        manifest.parent.mkdir(parents=True, exist_ok=True)
        for old in ("2.4.0", "2.5.0-rc.1"):
            manifest.write_text(template.format(old))
            findings, _ = check_test_app_pins.check_pin(pin, release, fix=True)
            assert findings == []
            assert check_test_app_pins.check_pin(pin, release, fix=False) == ([], False)
        # ~keep Both zig patterns share one file, so each fixes only its own occurrence.
        if app != "zig":
            assert manifest.read_text() == template.format(release)


@pytest.mark.parametrize(
    ("release", "python", "ruby"),
    [("2.5.0-rc.1", "2.5.0rc1", "2.5.0.pre.rc.1"), ("2.5.0", "2.5.0", "2.5.0")],
)
def test_registry_pins_use_the_ecosystem_spelling_alef_writes(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, release: str, python: str, ruby: str
) -> None:
    monkeypatch.setattr(check_test_app_pins, "ROOT", tmp_path)
    config = tmp_path / "alef.toml"
    template = (
        '[[crates]]\n[crates.e2e.registry.packages.python]\nversion = "{}"\n'
        '[crates.e2e.registry.packages.ruby]\nversion = "{}"\n'
    )
    config.write_text(template.format("2.4.0", "2.4.0"))

    assert check_test_app_pins.registry_pins(release, fix=True) == ([], True)
    assert config.read_text() == template.format(python, ruby)
    assert check_test_app_pins.registry_pins(release, fix=False) == ([], False)
