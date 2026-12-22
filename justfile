# `just jobs=N RECIPE` caps build and test parallelism for that run; unset leaves what the environment says
jobs := ""
export CARGO_BUILD_JOBS := if jobs != "" { jobs } else { env_var_or_default('CARGO_BUILD_JOBS', num_cpus()) }
export NEXTEST_TEST_THREADS := if jobs != "" { jobs } else { env_var_or_default('NEXTEST_TEST_THREADS', 'num-cpus') }

# List the recipes
default:
    @just --list

# The tests. `just test`: all of them. `just test --changed`: only the crates changed against main and their dependents
test *flags:
    {{ if flags == "--changed" { "changedtests run" } else { just_executable() + " test-all" } }}

# Every test: nextest, then the doc tests (nextest does not run them)
test-all:
    cargo nextest run --workspace --all-features
    cargo test --workspace --doc -q

# Checks only, never edits: format, clippy, docs, then spirit_level (`just tools` installs it)
lint:
    cargo fmt --all --check
    cargo clippy --workspace --all-targets --all-features -- -D warnings
    RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps -q
    spl check

# Install spirit_level (https://github.com/romixlab/spirit_level) and the tools its checks run
tools:
    cargo install --locked --git https://github.com/romixlab/spirit_level spirit_level_cli
    spl tools needed --spec --missing | xargs -r cargo binstall -y

# Build with the deploy profile and put usbpeek on PATH: with binkeep where it is installed, else with cargo install
install:
    if command -v binkeep >/dev/null; then just install-binkeep; else cargo install --locked --path crates/usbpeek_cli; fi

[private]
install-binkeep:
    cargo build --profile deploy --locked -p usbpeek_cli
    binkeep list put usbpeek {{justfile_directory()}}/deploy/binkeep.toml
    binkeep install usbpeek {{justfile_directory()}}/target/deploy

# Bring this checkout up to main and install it
deploy:
    test -z "$(git status --porcelain)" || { echo "local changes, commit or move them first:" >&2; git status --short >&2; exit 1; }
    git pull --ff-only
    just install

# Fuzz the decoder for this many seconds, from the seeds (needs a nightly compiler and cargo-fuzz)
fuzz seconds="60":
    cargo +nightly-2026-11-19 fuzz run --target {{arch()}}-unknown-linux-gnu decode fuzz/corpus/decode fuzz/seeds -- -max_total_time={{seconds}}
