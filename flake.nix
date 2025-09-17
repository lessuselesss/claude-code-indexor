{
  description = "Claude Code Project Index - Rust development environment with TDD Guard";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    rust-overlay.url = "github:oxalica/rust-overlay";
    flake-utils.url = "github:numtide/flake-utils";
  };

  outputs = { self, nixpkgs, rust-overlay, flake-utils }:
    flake-utils.lib.eachDefaultSystem (system:
      let
        overlays = [ (import rust-overlay) ];
        pkgs = import nixpkgs {
          inherit system overlays;
          config = {
            allowUnfree = true;
            allowUnfreePredicate = pkg: builtins.elem (pkgs.lib.getName pkg) [
              "surrealdb"
            ];
          };
        };

        # Rust toolchain with all necessary components
        rustToolchain = pkgs.rust-bin.stable.latest.default.override {
          extensions = [ 
            "rust-src" 
            "rust-analyzer"
            "rustfmt"
            "clippy"
          ];
          targets = [
            "x86_64-unknown-linux-gnu"
            "x86_64-apple-darwin"
            "aarch64-apple-darwin"
            "x86_64-pc-windows-gnu"
          ];
        };

        # Nightly Rust for fuzzing and experimental features
        rustNightly = pkgs.rust-bin.nightly.latest.default.override {
          extensions = [ "rust-src" ];
        };

        # TDD Guard - install directly via npm with Rust reporter and linting
        tddGuard = pkgs.writeShellScriptBin "tdd-guard" ''
          export PATH=${pkgs.nodejs_20}/bin:$PATH
          
          # Enable Rust linting for tdd-guard
          export LINTER_TYPE=rust-clippy
          
          # Install tdd-guard globally in a local directory if not already available
          TDD_GUARD_DIR="$HOME/.local/share/claude-index/tdd-guard"
          
          if [ ! -f "$TDD_GUARD_DIR/node_modules/.bin/tdd-guard" ]; then
            echo "📦 Installing tdd-guard and Rust reporter..."
            mkdir -p "$TDD_GUARD_DIR"
            cd "$TDD_GUARD_DIR"
            npm init -y > /dev/null 2>&1
            
            # Install tdd-guard core
            npm install tdd-guard > /dev/null 2>&1
            
            # Install Rust reporter if it's a separate package
            if npm view @tdd-guard/rust-reporter > /dev/null 2>&1; then
              npm install @tdd-guard/rust-reporter > /dev/null 2>&1
              echo "✅ tdd-guard with Rust reporter installed"
            else
              echo "✅ tdd-guard installed (Rust reporter built-in)"
            fi
          fi
          
          # Execute tdd-guard with all arguments
          exec "$TDD_GUARD_DIR/node_modules/.bin/tdd-guard" "$@"
        '';

        # Rust development tools
        rustDevTools = with pkgs; [
          # Core Rust tooling
          rustToolchain
          
          # Performance and profiling tools
          valgrind
          perf
          heaptrack
          flamegraph
          
          # Development utilities
          cargo-audit
          cargo-deny
          cargo-expand
          cargo-nextest
          cargo-tarpaulin
          cargo-watch
          cargo-bloat
          cargo-outdated
          cargo-flamegraph
          
          # Build tools
          pkg-config
          openssl.dev
          cmake
          
          # Documentation
          mdbook
          
          # Database for Guardian system
          surrealdb
          sqlite
        ];

        # Node.js development tools
        nodeDevTools = with pkgs; [
          nodejs_20
          nodePackages.npm
          nodePackages.yarn
        ];

        # Development scripts
        devScripts = pkgs.writeShellScriptBin "dev-scripts" ''
          export PATH=${tddGuard}/bin:${pkgs.nodejs_20}/bin:$PATH
          
          case "$1" in
            "setup")
              echo "🚀 Setting up development environment..."
              
              # Initialize Cargo workspace if not exists
              if [ ! -f "Cargo.toml" ]; then
                echo "📝 Creating Cargo workspace..."
                cat > Cargo.toml << 'EOF'
          [workspace]
          members = [
              "crates/index-core",
              "crates/guardian", 
              "crates/claude-integration",
              "crates/cli"
          ]
          resolver = "2"
          
          [workspace.dependencies]
          # Shared dependencies here
          tokio = { version = "1.41", features = ["full"] }
          serde = { version = "1.0", features = ["derive"] }
          serde_json = "1.0"
          thiserror = "1.0"
          anyhow = "1.0"
          tracing = "0.1"
          EOF
              fi
              
              # Create crate directories
              mkdir -p crates/{index-core,guardian,claude-integration,cli}/{src,tests,benches}
              
              # Initialize tdd-guard configuration
              if [ ! -f ".tdd-guard.json" ]; then
                echo "⚙️  Creating tdd-guard configuration..."
                cat > .tdd-guard.json << 'EOF'
          {
            "watchGlobs": [
              "crates/*/src/**/*.rs",
              "crates/*/tests/**/*.rs",
              "crates/*/benches/**/*.rs",
              "tests/**/*.rs",
              "Cargo.toml",
              "crates/*/Cargo.toml"
            ],
            "ignoreGlobs": [
              "target/**/*",
              "node_modules/**/*",
              ".git/**/*",
              "**/*.swp",
              "**/*.tmp"
            ],
            "commands": {
              "test": "cargo nextest run --workspace",
              "test-unit": "cargo test --workspace --lib",
              "test-integration": "cargo test --workspace --test",
              "test-crate": "cargo nextest run -p",
              "bench": "cargo bench --workspace",
              "clippy": "cargo clippy --workspace --all-targets --all-features",
              "fmt": "cargo fmt --all",
              "audit": "cargo audit",
              "deny": "cargo deny check"
            },
            "testCommand": "cargo nextest run --workspace",
            "debounceMs": 250,
            "clearOnRun": true,
            "runOnStart": true
          }
          EOF
              fi
              
              echo "✅ Development environment ready!"
              echo "💡 Run 'dev-scripts tdd' to start TDD workflow"
              ;;
              
            "tdd")
              echo "🔄 Starting TDD workflow with tdd-guard (with linting enabled)..."
              export LINTER_TYPE=rust-clippy
              tdd-guard
              ;;
              
            "lint")
              echo "🔍 Running linting checks..."
              cargo fmt --all -- --check
              cargo clippy --workspace --all-targets --all-features -- -D warnings
              echo "✅ Linting complete!"
              ;;
              
            "lint-fix")
              echo "🔧 Fixing linting issues..."
              cargo fmt --all
              cargo clippy --workspace --all-targets --all-features --fix --allow-dirty --allow-staged
              echo "✅ Linting fixes applied!"
              ;;
              
            "test")
              echo "🧪 Running all tests..."
              cargo nextest run --workspace
              ;;
              
            "test-watch")
              echo "👀 Watching for changes and running tests..."
              cargo watch -x "nextest run --workspace"
              ;;
              
            "bench")
              echo "📊 Running benchmarks..."
              cargo bench --workspace
              ;;
              
            "perf-test")
              echo "⚡ Running performance validation..."
              cargo test --release --test performance_validation
              cargo bench --bench continuous_monitoring
              ;;
              
            "security-audit")
              echo "🔒 Running security audit..."
              cargo audit
              cargo deny check
              cargo clippy --workspace --all-targets --all-features -- -D warnings
              ;;
              
            "profile")
              echo "🔍 Starting profiling session..."
              echo "Choose profiling type:"
              echo "1) Memory (valgrind)"
              echo "2) CPU (perf)"
              echo "3) Heap (heaptrack)"
              echo "4) Flamegraph"
              read -p "Enter choice (1-4): " choice
              
              case $choice in
                1) 
                  echo "Running memory profiling with valgrind..."
                  cargo build --release
                  valgrind --tool=memcheck --leak-check=full target/release/claude-index --help
                  ;;
                2)
                  echo "Running CPU profiling with perf..."
                  cargo build --release
                  sudo perf record -g target/release/claude-index build .
                  sudo perf report
                  ;;
                3)
                  echo "Running heap profiling with heaptrack..."
                  cargo build --release
                  heaptrack target/release/claude-index build .
                  ;;
                4)
                  echo "Generating flamegraph..."
                  cargo flamegraph --bin claude-index -- build .
                  echo "Flamegraph saved to flamegraph.svg"
                  ;;
              esac
              ;;
              
            "clean")
              echo "🧹 Cleaning build artifacts..."
              cargo clean
              rm -rf target/
              ;;
              
            "coverage")
              echo "📈 Generating code coverage report..."
              cargo tarpaulin --workspace --out Html --output-dir coverage/
              echo "Coverage report generated in coverage/"
              ;;
              
            "pre-commit")
              echo "✨ Running pre-commit checks..."
              cargo fmt --all -- --check
              cargo clippy --workspace --all-targets --all-features -- -D warnings
              cargo test --workspace
              cargo audit
              echo "✅ All pre-commit checks passed!"
              ;;
              
            *)
              echo "🛠️  Available commands:"
              echo "  setup       - Initialize development environment"
              echo "  tdd         - Start TDD workflow with tdd-guard (with linting)"
              echo "  lint        - Run linting checks (fmt + clippy)"
              echo "  lint-fix    - Auto-fix linting issues"
              echo "  test        - Run all tests once"
              echo "  test-watch  - Watch and run tests continuously"
              echo "  bench       - Run benchmarks"
              echo "  perf-test   - Run performance validation"
              echo "  security-audit - Run security checks"
              echo "  profile     - Interactive profiling session"
              echo "  coverage    - Generate code coverage"
              echo "  clean       - Clean build artifacts"
              echo "  pre-commit  - Run pre-commit validation"
              ;;
          esac
        '';

        # Environment variables for development
        devEnv = {
          # Rust development
          RUST_SRC_PATH = "${rustToolchain}/lib/rustlib/src/rust/library";
          RUST_LOG = "debug";
          RUST_BACKTRACE = "1";
          CARGO_INCREMENTAL = "1";
          
          # Performance optimizations for development
          RUSTFLAGS = "-C target-cpu=native -C opt-level=0 -C debuginfo=2";
          
          # Guardian system configuration
          CLAUDE_GUARDIAN_DB_PATH = "./dev-data/guardian.db";
          CLAUDE_TEST_DATA_PATH = "./test-data";
          
          # Node.js environment
          NODE_ENV = "development";
          NPM_CONFIG_PREFIX = "$HOME/.npm-global";
          
          # Development database
          DATABASE_URL = "sqlite://dev-data/test.db";
          
          # Testing configuration
          PROPTEST_CASES = "100";
          PROPTEST_MAX_SHRINK_ITERS = "1000";
        };

      in {
        # Development shells
        devShells = {
          # Full development environment
          default = pkgs.mkShell {
            buildInputs = rustDevTools ++ nodeDevTools ++ [ 
              devScripts 
              tddGuard
            ];
            
            shellHook = ''
              echo "🦀 Claude Code Project Index Development Environment"
              echo "📁 Project: $(pwd)"
              echo "🔧 Rust: $(rustc --version)"
              echo "📦 Node: $(node --version)"
              echo "⚙️  NPM: $(npm --version)"
              echo ""
              echo "🚀 Quick start:"
              echo "   dev-scripts setup   # Initialize project"
              echo "   dev-scripts tdd     # Start TDD workflow"
              echo ""
              echo "💡 Run 'dev-scripts' for all available commands"
              
              # Ensure development directories exist
              mkdir -p dev-data test-data coverage
              
              # Add tdd-guard and Node.js binaries to PATH
              export PATH="${tddGuard}/bin:${pkgs.nodejs_20}/bin:$PATH"
            '';
            
            inherit (devEnv) RUST_SRC_PATH RUST_LOG RUST_BACKTRACE 
                             CARGO_INCREMENTAL RUSTFLAGS CLAUDE_GUARDIAN_DB_PATH
                             CLAUDE_TEST_DATA_PATH NODE_ENV DATABASE_URL
                             PROPTEST_CASES PROPTEST_MAX_SHRINK_ITERS;
          };
          
          # Minimal testing environment
          testing = pkgs.mkShell {
            buildInputs = [ 
              rustToolchain
              pkgs.cargo-nextest
              pkgs.surrealdb
              pkgs.sqlite
            ];
            
            shellHook = ''
              echo "🧪 Testing Environment"
              export RUST_LOG=info
              export RUSTFLAGS="-C opt-level=1"
            '';
          };
          
          # CI/CD environment
          ci = pkgs.mkShell {
            buildInputs = rustDevTools ++ [
              pkgs.cargo-nextest
              pkgs.cargo-tarpaulin
              pkgs.cargo-audit
            ];
            
            shellHook = ''
              echo "🤖 CI/CD Environment"
              export RUST_LOG=warn
              export RUSTFLAGS="-D warnings"
              export CARGO_INCREMENTAL=0
            '';
          };
          
          # Performance profiling environment
          profiling = pkgs.mkShell {
            buildInputs = rustDevTools ++ [
              pkgs.valgrind
              pkgs.linuxPackages.perf
              pkgs.heaptrack
              pkgs.flamegraph
              pkgs.cargo-flamegraph
            ];
            
            shellHook = ''
              echo "🔍 Performance Profiling Environment"
              export RUSTFLAGS="-C opt-level=3 -C target-cpu=native -C debuginfo=2"
              export CARGO_PROFILE_RELEASE_DEBUG=true
            '';
          };
        };

        # Development packages
        packages = {
          inherit devScripts;
          
          # Individual tools
          rust-toolchain = rustToolchain;
          rust-nightly = rustNightly;
          tdd-guard = tddGuard;
        };

        # Checks for flake validation
        checks = {
          # Verify Rust toolchain
          rust-version = pkgs.runCommand "rust-version-check" {} ''
            ${rustToolchain}/bin/rustc --version > $out
          '';
          
          # Verify Node.js setup
          node-version = pkgs.runCommand "node-version-check" {} ''
            ${pkgs.nodejs_20}/bin/node --version > $out
          '';
        };

        # Apps for running scripts
        apps = {
          dev-scripts = {
            type = "app";
            program = "${devScripts}/bin/dev-scripts";
          };
        };
      }
    );
}