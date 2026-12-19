#!/bin/sh
# Build every LDUB binary with locked dependencies in the build container and
# record what built them in target/release/BUILDINFO.
set -e
cd "$(dirname "$0")/.."
podman build -q -t ldub-build -f tools/Containerfile tools >/dev/null
tools/in-container sh -c '
    set -e
    cargo build --release --locked --workspace
    cargo test --release --locked -q -p ldub-workload -p ldub-runner
    printf "{\"rustc\":\"%s\",\"cargo\":\"%s\",\"gtk4_devel\":\"%s\",\"qt6_devel\":\"%s\",\"cargo_lock_sha256\":\"%s\",\"profile\":\"release (thin LTO, codegen-units 16, lld)\"}\n" \
        "$(rustc --version)" "$(cargo --version)" "$(pkg-config --modversion gtk4)" "$(pkg-config --modversion Qt6Core)" \
        "$(sha256sum Cargo.lock | cut -d" " -f1)" > target/release/BUILDINFO
'
podman image inspect ldub-build --format '{{.Id}}' > target/release/BUILD_IMAGE
echo "built: $(ls target/release/ldub-* | grep -v '\.d$' | tr '\n' ' ')"
