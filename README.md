
Official CI and release builds target Linux x86_64 and Windows x86_64. macOS is no longer supported. Any macOS archives or instructions below refer to historical releases only.
<h1 align="center">Karel Robot Interpreter</h1>

<p align="center">An independent Rust library and command-line interpreter for the Stanford Java Karel Robot language.</p>

<p align="center">
  <a href="https://github.com/diegopn/potoo-karel-interpreter/releases">Releases</a> ·
  <a href="https://compedu.stanford.edu/karel-reader/docs/java/en/reference.html">Stanford Java reference</a>
</p>

<p align="center">
  <a href="https://www.rust-lang.org/"><img alt="Rust" src="https://img.shields.io/badge/Rust-000000?style=for-the-badge&logo=rust&logoColor=white"></a>
  <a href="https://doc.rust-lang.org/cargo/"><img alt="Cargo" src="https://img.shields.io/badge/Cargo-DEA584?style=for-the-badge&logo=rust&logoColor=white"></a>
  <img alt="Rust library" src="https://img.shields.io/badge/Rust_library-4A86CF?style=for-the-badge">
  <img alt="CLI" src="https://img.shields.io/badge/CLI-6A4C93?style=for-the-badge">
</p>

Teach robot programming with Stanford Karel syntax in a configurable, reproducible world.

**Key features**

- Parse Java classes that extend Karel or SuperKarel.
- Use movement, turns, beepers, corner colors, and robot conditions.
- Write if/else, while, counted for loops, and supported expressions.
- Configure the finite world, robot pose, walls, beepers, and color through the API or CLI.
- Seed random behavior for reproducible runs and embed world events through Host.


This package implements Stanford's Java Karel Robot teaching language as a standalone Rust library and command-line runner. It accepts a Java class extending `Karel` or `SuperKarel`, a `public void run()` entry point, private helper methods, local `int`, `double`, `boolean`, and `Color` values, method parameters and return values, recursion, expressions, and nested blocks. Java syntax outside this teaching language is rejected.

## Language reference

The base instructions are `move()`, `turnLeft()`, `putBeeper()`, and `pickBeeper()`. Conditions include `frontIsClear()`, `frontIsBlocked()`, `leftIsClear()`, `leftIsBlocked()`, `rightIsClear()`, `rightIsBlocked()`, `beepersPresent()`, `noBeepersPresent()`, `beepersInBag()`, `noBeepersInBag()`, `facingNorth()`, `facingSouth()`, `facingEast()`, `facingWest()`, `notFacingNorth()`, `notFacingSouth()`, `notFacingEast()`, and `notFacingWest()`.

The `SuperKarel` profile adds `turnRight()`, `turnAround()`, `random()` and `random(probability)`, `paintCorner(color)`, and `cornerColorIs(color)`. Corner colors include the Java color constants, including `PINK`, `DARK_GRAY`, and `LIGHT_GRAY`; `Color.NO_COLOR` refers to an unpainted corner. Unqualified color names are also accepted when no local variable has that name. Local names take precedence and method calls remain calls.

Control flow follows the reader's Java subset: `if`, optional `else`, `while`, and the counted `for (int i = 0; i < count; i++)` loop. Blocks and single-statement bodies are supported. Expressions include integer and real arithmetic, comparisons, equality, boolean literals, `!`, `&&`, `||`, parentheses, colors, and method calls. `&&` and `||` short-circuit.

## World and embedding API

The world is a finite, one-based grid with outer boundary walls, configurable interior walls, beeper piles, corner colors, a robot position and direction, and a finite or unlimited beeper bag. `World::new` and `World::try_standard` initialize the random source from operating-system entropy and return errors if it is unavailable. `World::standard` and `World::default` provide the 10 by 10 world and panic if entropy is unavailable. Karel begins at `(1, 1)` facing east with an unlimited bag. Invalid moves and beeper operations return source-located runtime errors. Before execution, the interpreter checks names, types, scopes, method signatures, and local initialization in every method, including branches that will not run. Static errors are reported by `execute` and `run` before the world changes.

The public API exposes `parse`, `execute`, and `run`. Parsing checks syntax, and execution validates the complete program before making changes. Integer arithmetic follows Java 32-bit behavior. Real arithmetic uses IEEE 754, including infinities and NaN. Compound assignments narrow to the destination type as in Java. The subset does not support method overloading. Create or configure a `World`, then pass it as a `Host`. Embedding hosts can observe movement, turns, beeper operations, and painting, and can provide their own random source for probabilities strictly between zero and one. Events are delivered after the world changes. A callback failure returns `RunError::Host` with the source location and leaves the change in place. The interpreter has no filesystem, network, or process operations.

## Command-line runner

Pass a Java source file to `potoo-karel`:

    potoo-karel program.java

Use `potoo-karel --help` to display the command-line options. The runner accepts options for world size, robot pose, beeper bag, beeper piles, walls, corner colors, and random seed. Coordinates begin at `(1, 1)`. It prints Karel's final position and direction, remaining bag count, beeper piles, and colored corners.

## Limits

A world may contain at most one million corners. Parsing is limited to 64 nested statements and expressions, and expression trees are limited to 64 levels, including left-associated operators. Execution is limited to one million statements and loop steps and 64 nested method calls. These limits bound recursive processing of untrusted source. The default `random` source is seeded from operating-system entropy. Embedders can provide their own random source, and `World::set_random_seed` or the CLI `--seed` option makes runs reproducible.

## Development

Use Rust 1.93 or later. From the repository root, run:

```sh
cargo fmt --all -- --check
cargo check --locked
cargo test --locked
```

## Install a prebuilt runner

The v0.2.0 release provides native command-line packages for Linux x86_64 (GNU), Windows x86_64 (MSVC), Intel macOS x86_64, and Apple silicon macOS arm64. Download your platform's archive and `SHA256SUMS` from the [latest release](https://github.com/diegopn/potoo-karel-interpreter/releases/latest), then run the matching commands below from the folder containing both files. Each archive contains `potoo-karel` (or `potoo-karel.exe` on Windows) and the repository license. Replace `program.java` with your source file.

### Linux x86_64 (GNU)

```sh
set -euo pipefail
archive="potoo-karel-interpreter-v0.2.0-x86_64-unknown-linux-gnu.tar.gz"
grep -F "  $archive" SHA256SUMS | sha256sum --check -
tar -xzf "$archive"
mkdir -p "$HOME/.local/bin"
install -m 755 "${archive%.tar.gz}/potoo-karel" "$HOME/.local/bin/potoo-karel"
export PATH="$HOME/.local/bin:$PATH"
potoo-karel program.java
```

To keep the command available in new Linux sessions, add the `export PATH="$HOME/.local/bin:$PATH"` line to your shell profile.

### Windows x86_64 (MSVC, PowerShell)

```powershell
$archive = "potoo-karel-interpreter-v0.2.0-x86_64-pc-windows-msvc.zip"
$line = Get-Content .\SHA256SUMS | Where-Object { $_.EndsWith("  $archive") } | Select-Object -First 1
if (-not $line) { throw "No SHA256SUMS entry found for $archive" }
$expected = ($line -split '\s+')[0]
$actual = (Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash.ToLowerInvariant()
if ($actual -ne $expected) { throw "SHA-256 mismatch for $archive" }
$installDir = Join-Path $env:USERPROFILE ".local\bin"
New-Item -ItemType Directory -Force $installDir | Out-Null
Expand-Archive -LiteralPath $archive -DestinationPath $installDir
$exe = Join-Path $installDir "potoo-karel-interpreter-v0.2.0-x86_64-pc-windows-msvc\potoo-karel.exe"
& $exe .\program.java
```

To run `potoo-karel.exe` from any folder, add `$env:USERPROFILE\.local\bin\potoo-karel-interpreter-v0.2.0-x86_64-pc-windows-msvc` to your user `Path` environment variable in Windows Settings.

### Intel macOS x86_64

```sh
set -euo pipefail
archive="potoo-karel-interpreter-v0.2.0-x86_64-apple-darwin.tar.gz"
grep -F "  $archive" SHA256SUMS | shasum -a 256 -c -
tar -xzf "$archive"
mkdir -p "$HOME/.local/bin"
install -m 755 "${archive%.tar.gz}/potoo-karel" "$HOME/.local/bin/potoo-karel"
export PATH="$HOME/.local/bin:$PATH"
potoo-karel program.java
```

### Apple silicon macOS arm64

```sh
set -euo pipefail
archive="potoo-karel-interpreter-v0.2.0-aarch64-apple-darwin.tar.gz"
grep -F "  $archive" SHA256SUMS | shasum -a 256 -c -
tar -xzf "$archive"
mkdir -p "$HOME/.local/bin"
install -m 755 "${archive%.tar.gz}/potoo-karel" "$HOME/.local/bin/potoo-karel"
export PATH="$HOME/.local/bin:$PATH"
potoo-karel program.java
```

On macOS, add the `export PATH="$HOME/.local/bin:$PATH"` line to `~/.zprofile` to keep the command available in future sessions.

## Install from source

With Rust 1.93 or later and network access, Cargo can install the command from the v0.2.0 source:

```sh
cargo install --git https://github.com/diegopn/potoo-karel-interpreter.git --tag v0.2.0 --locked --bin potoo-karel
```

## Use as a Rust library

Add the crate as a dependency:

```toml
[dependencies]
potoo-karel-interpreter = { git = "https://github.com/diegopn/potoo-karel-interpreter.git", tag = "v0.2.0" }
```

Create a world, execute a program against it, then inspect the resulting state:

```rust
use potoo_karel_interpreter::{World, run};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let source = r#"class Example extends Karel {
    public void run() {
        move();
    }
}"#;
    let mut world = World::new(10, 10)?;
    run(source, &mut world)?;
    println!("Karel's position: {:?}", world.robot_position());
    Ok(())
}
```

The `World` type implements `Host`. Implement `Host` when an embedding application needs to observe world events or provide its own random source.

## License

This project is licensed under [GPL-3.0-or-later](LICENSE).

## Support

If this interpreter is useful in your work, you can support its continued development:

<p align="left">
  <a href="https://github.com/sponsors/diegopn"><img alt="Become a sponsor" src="https://img.shields.io/badge/Become_a_sponsor-EA4AAA?style=for-the-badge&logo=githubsponsors&logoColor=white"></a>
</p>

## Project policies

- [Code of Conduct](CODE_OF_CONDUCT.md)
- [Contributing](CONTRIBUTING.md)
- [Security Policy](SECURITY.md)

## DOI and citation

No Figshare DOI is assigned for this project. Use the repository's [main branch](https://github.com/diegopn/potoo-karel-interpreter/tree/main) as the source.

Suggested reference (ABNT NBR 6023:2018):

> NASCIMENTO, Diego Pereira do. *Karel Robot Interpreter*. 2026. Programa de computador. Disponível em: https://github.com/diegopn/potoo-karel-interpreter/tree/main. Acesso em: 3 dez. 2026.
