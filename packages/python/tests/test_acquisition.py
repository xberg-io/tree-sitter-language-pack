"""Binding-level coverage for the acquisition deadline and cache-only lookup.

The manifest URL and cache directory are process-wide environment variables, so
the tests in this module run sequentially under one lock.
"""

from __future__ import annotations

import os
import platform
import tempfile
import threading
import time
from collections.abc import Generator
from contextlib import contextmanager
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

import pytest

import tree_sitter_language_pack as pack

MANIFEST_ENV = "TREE_SITTER_LANGUAGE_PACK_MANIFEST_URL"
CACHE_ENV = "TREE_SITTER_LANGUAGE_PACK_CACHE_DIR"
_NOT_STATIC = "elixir"

_ENV_LOCK = threading.Lock()


@contextmanager
def _env(**values: str) -> Generator[None]:
    with _ENV_LOCK:
        previous = {key: os.environ.get(key) for key in values}
        os.environ.update(values)
        try:
            yield
        finally:
            for key, value in previous.items():
                if value is None:
                    os.environ.pop(key, None)
                else:
                    os.environ[key] = value


def _platform_key() -> str:
    system = platform.system()
    os_name = {"Darwin": "macos", "Windows": "windows"}.get(system, "linux")
    machine = platform.machine().lower()
    arch = {"arm64": "arm64", "aarch64": "aarch64", "x86_64": "x86_64"}.get(
        machine, machine
    )
    return f"{os_name}-{arch}"


class _CountingServer:
    """Serve a manifest immediately and a bundle body only after a stall."""

    def __init__(self, bundle_delay: float) -> None:
        self.bundle_delay = bundle_delay
        self.hits = 0
        self._server = ThreadingHTTPServer(("127.0.0.1", 0), self._handler())
        self.addr = self._server.server_address
        self._thread = threading.Thread(
            target=self._server.serve_forever,
            kwargs={"poll_interval": 0.01},
            daemon=True,
        )

    def _handler(self) -> type[BaseHTTPRequestHandler]:
        server = self

        class Handler(BaseHTTPRequestHandler):
            def do_GET(self) -> None:
                server.hits += 1
                if self.path == "/parsers.json":
                    body = server.manifest()
                    self.send_response(200)
                    self.send_header("Content-Type", "application/json")
                    self.send_header("Content-Length", str(len(body)))
                    self.send_header("Connection", "close")
                    self.end_headers()
                    self.wfile.write(body)
                    return
                body = b"not-a-bundle"
                self.send_response(200)
                self.send_header("Content-Type", "application/octet-stream")
                self.send_header("Content-Length", str(len(body)))
                self.send_header("Connection", "close")
                self.end_headers()
                self.wfile.write(body[:1])
                self.wfile.flush()
                time.sleep(server.bundle_delay)
                self.wfile.write(body[1:])

            # pyrefly: ignore[missing-override-decorator]
            def log_message(self, format: str, *args: object) -> None:
                return

        return Handler

    def manifest(self) -> bytes:
        port = self.addr[1]
        return (
            f'{{"version":"acquisition-test","platforms":{{"{_platform_key()}":'
            f'{{"url":"http://127.0.0.1:{port}/bundle","sha256":"{"0" * 64}","size":12}}}},'
            f'"languages":{{"{_NOT_STATIC}":{{"group":"all","size":1}}}},'
            f'"groups":{{"all":["{_NOT_STATIC}"]}}}}'
        ).encode()

    def start(self) -> None:
        self._thread.start()

    def close(self) -> None:
        self._server.shutdown()
        self._server.server_close()
        self._thread.join(timeout=5)


@pytest.fixture
def temp_cache() -> Generator[str]:
    with tempfile.TemporaryDirectory(prefix="tslp-py-acquisition-") as path:
        yield path


def _skip_if_static(name: str) -> None:
    if name in pack.Pack().available_languages():
        pytest.skip(f"{name} is statically linked in this build")


def test_cache_only_returns_available_language_without_a_manifest_request(
    temp_cache: str,
) -> None:
    server = _CountingServer(bundle_delay=0.0)
    server.start()
    try:
        with _env(
            **{
                MANIFEST_ENV: f"http://127.0.0.1:{server.addr[1]}/parsers.json",
                CACHE_ENV: temp_cache,
            }
        ):
            languages = pack.Pack().available_languages()
            if not languages:
                pytest.skip("no locally loadable language in this build")
            pack.Pack().language_cache_only(languages[0])
            assert server.hits == 0
    finally:
        server.close()


def test_cache_only_empty_cache_raises_cache_miss_without_a_request(
    temp_cache: str,
) -> None:
    _skip_if_static(_NOT_STATIC)
    server = _CountingServer(bundle_delay=0.0)
    server.start()
    try:
        with _env(
            **{
                MANIFEST_ENV: f"http://127.0.0.1:{server.addr[1]}/parsers.json",
                CACHE_ENV: temp_cache,
            }
        ):
            with pytest.raises(pack.CacheMissError):
                pack.Pack().language_cache_only(_NOT_STATIC)
            assert server.hits == 0
    finally:
        server.close()


def test_deadline_bounds_a_slow_bundle_download(temp_cache: str) -> None:
    _skip_if_static(_NOT_STATIC)
    server = _CountingServer(bundle_delay=5.0)
    server.start()
    try:
        with _env(
            **{
                MANIFEST_ENV: f"http://127.0.0.1:{server.addr[1]}/parsers.json",
                CACHE_ENV: temp_cache,
            }
        ):
            started = time.monotonic()
            with pytest.raises(pack.AcquisitionTimeoutError):
                pack.Pack().language_with_deadline(_NOT_STATIC, 0.5)
            elapsed = time.monotonic() - started
            assert elapsed < 4.0, f"the 0.5 s deadline took {elapsed:.2f} s"
            assert server.hits >= 2, (
                "the call should have fetched the manifest and started the bundle"
            )
    finally:
        server.close()


def test_deadline_rejects_a_non_positive_value() -> None:
    with pytest.raises(pack.ConfigError):
        pack.Pack().language_with_deadline("rust", 0.0)
