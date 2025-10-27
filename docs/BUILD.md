# NyxDB Build Instructions

This document provides comprehensive instructions for building NyxDB from source on various platforms and for different use cases.

## Table of Contents

- [Prerequisites](#prerequisites)
- [Quick Start](#quick-start)
- [Platform-Specific Instructions](#platform-specific-instructions)
- [Build Configurations](#build-configurations)
- [Cross-Compilation](#cross-compilation)
- [C/C++ Bindings](#cc-bindings)
- [Testing](#testing)
- [Troubleshooting](#troubleshooting)

## Prerequisites

### System Requirements

- **Rust**: 1.70.0 or later (recommended: latest stable)
- **Operating System**: 
  - Linux (Ubuntu 18.04+, CentOS 7+, or equivalent)
  - macOS 10.15+ (Catalina or later)
  - Windows 10+ (with WSL2 recommended)
- **Memory**: Minimum 4GB RAM (8GB+ recommended for large builds)
- **Storage**: At least 2GB free space for build artifacts

### Installing Rust

If you don't have Rust installed:

```bash
# Install Rust using rustup
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

# Reload your shell or run:
source ~/.cargo/env

# Verify installation
rustc --version
cargo --version
```

### Additional Tools

For C/C++ bindings generation:
```bash
# Install cbindgen
cargo install cbindgen

# For cross-compilation (optional)
rustup target add aarch64-unknown-linux-gnu
rustup target add x86_64-pc-windows-gnu
```

## Quick Start

### Clone and Build

```bash
# Clone the repository
git clone https://github.com/vectra-db/vectra-core.git
cd vectra-core

# Build in debug mode
cargo build

# Build in release mode (optimized)
cargo build --release

# Run tests
cargo test

# Run benchmarks
cargo bench
```

### Basic Usage Test

```bash
# Run the basic example
cargo run --example basic

# Run the persistent database example
cargo run --example persistent
```

## Platform-Specific Instructions

### Linux (Ubuntu/Debian)

```bash
# Install system dependencies
sudo apt update
sudo apt install -y build-essential pkg-config libssl-dev

# Clone and build
git clone https://github.com/vectra-db/vectra-core.git
cd vectra-core
cargo build --release

# Install system-wide (optional)
sudo cp target/release/libnyx_core.so /usr/local/lib/
sudo cp target/release/libnyx_core.a /usr/local/lib/
sudo ldconfig
```

### Linux (CentOS/RHEL/Fedora)

```bash
# Install system dependencies
sudo yum groupinstall -y "Development Tools"
sudo yum install -y openssl-devel pkg-config

# Or for newer versions:
sudo dnf groupinstall -y "Development Tools"
sudo dnf install -y openssl-devel pkg-config

# Clone and build
git clone https://github.com/vectra-db/vectra-core.git
cd vectra-core
cargo build --release
```

### macOS

```bash
# Install Xcode command line tools
xcode-select --install

# Install Homebrew (if not already installed)
/bin/bash -c "$(curl -fsSL https://raw.githubusercontent.com/Homebrew/install/HEAD/install.sh)"

# Clone and build
git clone https://github.com/vectra-db/vectra-core.git
cd vectra-core
cargo build --release

# For universal binaries (Intel + Apple Silicon)
rustup target add x86_64-apple-darwin
rustup target add aarch64-apple-darwin
cargo build --release --target x86_64-apple-darwin
cargo build --release --target aarch64-apple-darwin
```

### Windows

#### Using WSL2 (Recommended)

```bash
# Install WSL2 and Ubuntu
wsl --install

# Inside WSL2, follow Linux instructions
sudo apt update
sudo apt install -y build-essential pkg-config libssl-dev
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source ~/.cargo/env

git clone https://github.com/vectra-db/vectra-core.git
cd vectra-core
cargo build --release
```

#### Native Windows Build

```powershell
# Install Visual Studio Build Tools or Visual Studio Community
# Download from: https://visualstudio.microsoft.com/downloads/

# Install Rust for Windows
# Download from: https://rustup.rs/

# Clone and build
git clone https://github.com/vectra-db/vectra-core.git
cd vectra-core
cargo build --release
```

## Build Configurations

### Debug Build

```bash
# Standard debug build
cargo build

# Debug with specific features
cargo build --features "debug-logging"
```

### Release Build

```bash
# Optimized release build
cargo build --release

# Release with link-time optimization
cargo build --release --config profile.release.lto=true

# Minimal size release build
cargo build --release --config profile.release.opt-level=\"z\" --config profile.release.strip=true
```

### Development Build

```bash
# Fast compilation for development
cargo build --profile dev

# With optimizations for better performance during development
cargo build --profile dev --config profile.dev.opt-level=1
```

### Library Builds

```bash
# Build as dynamic library (.so/.dylib/.dll)
cargo build --release --lib

# Build as static library (.a/.lib)
cargo rustc --release --lib -- --crate-type staticlib

# Build both dynamic and static libraries
cargo build --release
```

## Cross-Compilation

### Mobile Targets

#### iOS

```bash
# Add iOS targets
rustup target add aarch64-apple-ios
rustup target add x86_64-apple-ios

# Build for iOS device (ARM64)
cargo build --release --target aarch64-apple-ios

# Build for iOS simulator (x86_64)
cargo build --release --target x86_64-apple-ios

# Create universal iOS library
lipo -create \
    target/aarch64-apple-ios/release/libnyx_core.a \
    target/x86_64-apple-ios/release/libnyx_core.a \
    -output libnyx_core_universal.a
```

#### Android

```bash
# Install Android NDK
# Download from: https://developer.android.com/ndk/downloads

# Add Android targets
rustup target add aarch64-linux-android
rustup target add armv7-linux-androideabi
rustup target add i686-linux-android
rustup target add x86_64-linux-android

# Set up environment (adjust paths as needed)
export ANDROID_NDK_HOME=/path/to/android-ndk
export PATH=$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin:$PATH

# Configure cargo for Android
mkdir -p ~/.cargo
cat >> ~/.cargo/config.toml << EOF
[target.aarch64-linux-android]
ar = "aarch64-linux-android-ar"
linker = "aarch64-linux-android21-clang"

[target.armv7-linux-androideabi]
ar = "arm-linux-androideabi-ar"
linker = "armv7a-linux-androideabi21-clang"

[target.i686-linux-android]
ar = "i686-linux-android-ar"
linker = "i686-linux-android21-clang"

[target.x86_64-linux-android]
ar = "x86_64-linux-android-ar"
linker = "x86_64-linux-android21-clang"
EOF

# Build for Android
cargo build --release --target aarch64-linux-android
cargo build --release --target armv7-linux-androideabi
cargo build --release --target i686-linux-android
cargo build --release --target x86_64-linux-android
```

### Other Platforms

```bash
# Linux ARM64
rustup target add aarch64-unknown-linux-gnu
cargo build --release --target aarch64-unknown-linux-gnu

# Windows from Linux
rustup target add x86_64-pc-windows-gnu
sudo apt install -y gcc-mingw-w64-x86-64
cargo build --release --target x86_64-pc-windows-gnu

# WebAssembly
rustup target add wasm32-unknown-unknown
cargo build --release --target wasm32-unknown-unknown
```

## C/C++ Bindings

### Generate C Headers

```bash
# Install cbindgen if not already installed
cargo install cbindgen

# Generate C header file
cbindgen --config cbindgen.toml --crate vectra-core --output nyx_core.h

# Or use the provided script (if available)
./scripts/generate_headers.sh
```

### Build C/C++ Compatible Library

```bash
# Build as C-compatible dynamic library
cargo build --release --lib

# Build as C-compatible static library
cargo rustc --release --lib -- --crate-type staticlib

# The generated files will be:
# - target/release/libnyx_core.so (Linux)
# - target/release/libnyx_core.dylib (macOS)
# - target/release/nyx_core.dll (Windows)
# - target/release/libnyx_core.a (static library)
```

### Example C Integration

```c
// example.c
#include "nyx_core.h"
#include <stdio.h>

int main() {
    // Create a new database
    NyxDB* db = nyx_db_new_temp(METRIC_COSINE);
    
    // Insert a vector
    float vector[] = {0.1, 0.2, 0.3, 0.4};
    int result = nyx_db_insert(db, "test_vector", vector, 4);
    
    if (result == 0) {
        printf("Vector inserted successfully\n");
    }
    
    // Clean up
    nyx_db_free(db);
    return 0;
}
```

```bash
# Compile C example
gcc -o example example.c -L./target/release -lnyx_core -lpthread -ldl -lm
```

## Testing

### Run All Tests

```bash
# Run unit tests
cargo test

# Run tests with output
cargo test -- --nocapture

# Run specific test module
cargo test db_tests

# Run integration tests only
cargo test --test integration_tests

# Run FFI tests
cargo test --test ffi_tests
```

### Run Benchmarks

```bash
# Run all benchmarks
cargo bench

# Run specific benchmark
cargo bench search_benchmark

# Generate benchmark report
cargo bench -- --output-format html
```

### Performance Testing

```bash
# Build with performance optimizations
RUSTFLAGS="-C target-cpu=native" cargo build --release

# Run with profiling
cargo build --release
perf record --call-graph=dwarf ./target/release/examples/basic
perf report
```

## Build Optimization

### Compiler Optimizations

```bash
# Maximum optimization
RUSTFLAGS="-C opt-level=3 -C target-cpu=native -C codegen-units=1" cargo build --release

# Size optimization
RUSTFLAGS="-C opt-level=z -C strip=symbols" cargo build --release

# Link-time optimization
cargo build --release --config profile.release.lto=true
```

### Custom Build Profiles

Add to `Cargo.toml`:

```toml
[profile.release-small]
inherits = "release"
opt-level = "z"
lto = true
codegen-units = 1
strip = true

[profile.release-fast]
inherits = "release"
opt-level = 3
lto = "fat"
codegen-units = 1
target-cpu = "native"
```

Use with:
```bash
cargo build --profile release-small
cargo build --profile release-fast
```

## Troubleshooting

### Common Build Issues

#### 1. Linker Errors

```bash
# Linux: Install build essentials
sudo apt install build-essential

# macOS: Install Xcode command line tools
xcode-select --install

# Windows: Install Visual Studio Build Tools
```

#### 2. OpenSSL Issues (Linux)

```bash
# Ubuntu/Debian
sudo apt install libssl-dev pkg-config

# CentOS/RHEL
sudo yum install openssl-devel pkg-config
```

#### 3. Cross-compilation Issues

```bash
# Install target-specific linkers
sudo apt install gcc-aarch64-linux-gnu  # For ARM64
sudo apt install gcc-mingw-w64          # For Windows

# Set up cargo config
mkdir -p ~/.cargo
echo '[target.aarch64-unknown-linux-gnu]' >> ~/.cargo/config.toml
echo 'linker = "aarch64-linux-gnu-gcc"' >> ~/.cargo/config.toml
```

#### 4. Memory Issues During Build

```bash
# Reduce parallel jobs
cargo build --jobs 1

# Or set environment variable
export CARGO_BUILD_JOBS=2
cargo build --release
```

#### 5. Dependency Issues

```bash
# Clean and rebuild
cargo clean
cargo build --release

# Update dependencies
cargo update

# Check for conflicts
cargo tree
```

### Debug Build Issues

```bash
# Verbose build output
cargo build --verbose

# Check what's being compiled
cargo build --verbose 2>&1 | grep rustc

# Environment information
rustc --version --verbose
cargo --version --verbose
```

### Performance Issues

```bash
# Profile the build
time cargo build --release

# Check binary size
ls -lh target/release/libnyx_core.*

# Analyze dependencies
cargo bloat --release
```

## Continuous Integration

### GitHub Actions Example

```yaml
# .github/workflows/build.yml
name: Build and Test

on: [push, pull_request]

jobs:
  test:
    runs-on: ${{ matrix.os }}
    strategy:
      matrix:
        os: [ubuntu-latest, macos-latest, windows-latest]
        rust: [stable, beta]

    steps:
    - uses: actions/checkout@v3
    
    - name: Install Rust
      uses: actions-rs/toolchain@v1
      with:
        toolchain: ${{ matrix.rust }}
        override: true
        components: rustfmt, clippy
    
    - name: Build
      run: cargo build --release
    
    - name: Test
      run: cargo test
    
    - name: Clippy
      run: cargo clippy -- -D warnings
    
    - name: Format check
      run: cargo fmt -- --check
```

This comprehensive build guide should help you successfully compile NyxDB for any target platform or use case. For additional help, please refer to the [API Documentation](API.md) and [Usage Guide](USAGE_GUIDE.md).