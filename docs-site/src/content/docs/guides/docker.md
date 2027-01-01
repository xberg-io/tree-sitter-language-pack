---
title: "Docker"
description: "Run ts-pack in Docker — a statically-linked Alpine image with all parsers compiled in."
---

The Docker image ships a statically-linked `ts-pack` binary on Alpine Linux.
The build process compiles all parsers at image build time; the container needs
no internet access or runtime downloads.

## Quick start

```bash
docker pull ghcr.io/xberg-io/ts-pack:latest

# Parse a file by mounting the current directory
docker run --rm \
  -v "$(pwd):/work" -w /work \
  ghcr.io/xberg-io/ts-pack:latest \
  parse src/main.py

# From stdin
echo "def hello(): pass" | docker run --rm -i \
  ghcr.io/xberg-io/ts-pack:latest \
  parse - --language python
```

## Image contents

The image is two layers:

1. A Rust/Alpine builder that compiles `ts-pack-cli` with all parsers statically linked via `TSLP_LINK_MODE=static`
2. A minimal `alpine:latest` runtime containing `/usr/local/bin/ts-pack`

The binary links statically against musl libc, so it runs on any Linux machine without extra dependencies.

## Building locally

Before building, you need the parser C sources cloned locally:

```bash
uv run scripts/clone_vendors.py
```

Then build the image from the repository root (the full context must be present):

```bash
docker build -f docker/Dockerfile -t ts-pack .
```

The build takes several minutes — it compiles every grammar in `sources/language_definitions.json` from C.

## Verify the image

```bash
docker run --rm ts-pack --version
docker run --rm ts-pack list | wc -l   # → 600 (598 names: 587 grammars and 11 aliases, plus a blank line and the "598 language(s)" total)
```

## Use in CI

```yaml
# GitHub Actions
jobs:
  analyze:
    runs-on: ubuntu-latest
    container:
      image: ghcr.io/xberg-io/ts-pack:latest
      # The image runs as uid 65532, which cannot write to the workspace actions/checkout uses.
      options: --user root
    steps:
      - uses: actions/checkout@v7
      - name: Extract structure
        run: ts-pack process src/main.py --features structure
```

## Build a smaller image with a parser subset

To target a language subset, set `TSLP_LANGUAGES` at build time:

```dockerfile
FROM rust:alpine AS builder
RUN apk add --no-cache musl-dev gcc g++ python3 bash
WORKDIR /build
COPY . .
RUN TSLP_LANGUAGES=python,javascript,typescript \
    TSLP_LINK_MODE=static \
    PROJECT_ROOT=/build \
    cargo build --release -p ts-pack-cli && \
    strip target/release/ts-pack

FROM alpine:latest
COPY --from=builder /build/target/release/ts-pack /usr/local/bin/ts-pack
ENTRYPOINT ["ts-pack"]
```

Run `TSLP_LANGUAGES=python,javascript,typescript uv run scripts/clone_vendors.py` first to
fetch just those grammar sources — the script takes no command-line flags, only the
`TSLP_LANGUAGES` environment variable.

## Multi-arch

The published image targets `linux/amd64` and `linux/arm64`. The `ci-docker.yaml`
and `publish-docker.yaml` workflows handle this via `docker buildx`.
