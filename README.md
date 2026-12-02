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

This package implements Stanford's Java Karel Robot teaching language as a standalone Rust library and command-line runner. It accepts a Java class extending `Karel` or `SuperKarel`, a `public void run()` entry point, private helper methods, local `int`, `double`, `boolean`, and `Color` values, method parameters and return values, recursion, expressions, and nested blocks. Java syntax outside this teaching language is rejected.

## Language reference

The base instructions are `move()`, `turnLeft()`, `putBeeper()`, and `pickBeeper()`. Conditions include `frontIsClear()`, `frontIsBlocked()`, `leftIsClear()`, `leftIsBlocked()`, `rightIsClear()`, `rightIsBlocked()`, `beepersPresent()`, `noBeepersPresent()`, `beepersInBag()`, `noBeepersInBag()`, `facingNorth()`, `facingSouth()`, `facingEast()`, `facingWest()`, `notFacingNorth()`, `notFacingSouth()`, `notFacingEast()`, and `notFacingWest()`.

The `SuperKarel` profile adds `turnRight()`, `turnAround()`, `random()` and `random(probability)`, `paintCorner(color)`, and `cornerColorIs(color)`. Corner colors include the Java color constants, including `PINK`, `DARK_GRAY`, and `LIGHT_GRAY`; `Color.NO_COLOR` refers to an unpainted corner. The parser also accepts color names directly as values.

Control flow follows the reader's Java subset: `if`, optional `else`, `while`, and the counted `for (int i = 0; i < count; i++)` loop. Blocks and single-statement bodies are supported. Expressions include integer and real arithmetic, comparisons, equality, boolean literals, `!`, `&&`, `||`, parentheses, colors, and method calls. `&&` and `||` short-circuit.

## World and embedding API

The world is a finite, one-based grid with outer boundary walls, configurable interior walls, beeper piles, corner colors, a robot position and direction, and a finite or unlimited beeper bag. `World::new` and `World::try_standard` initialize the random source from operating-system entropy and return errors if it is unavailable. `World::standard` and `World::default` provide the 10 by 10 world and panic if entropy is unavailable. Karel begins at `(1, 1)` facing east with an unlimited bag. Invalid moves and beeper operations return source-located runtime errors.

The public API exposes `parse`, `execute`, and `run`. Create or configure a `World`, then pass it as a `Host`. Embedding hosts can observe movement, turns, beeper operations, and painting, and can provide their own random source. The interpreter has no filesystem, network, or process operations.

## Command-line runner

Pass a Java source file to `potoo-karel`:

    potoo-karel program.java

The runner accepts options for world size, robot pose, beeper bag, beeper piles, walls, corner colors, and random seed. Coordinates begin at `(1, 1)`. It prints Karel's final position and direction, remaining bag count, beeper piles, and colored corners.

## Limits

A world may contain at most one million corners. Parsing is limited to 256 nested statements and expressions. Execution is limited to one million statements and loop steps and 256 nested method calls. The default `random` source is seeded from operating-system entropy. Embedders can provide their own random source, and `World::set_random_seed` or the CLI `--seed` option makes runs reproducible.

## Development

Use Rust 1.93 or later. From the repository root, run:

```sh
cargo fmt --all -- --check
cargo check --locked
cargo test --locked
```

## Prebuilt binaries

Tagged releases publish command-line archives for Linux x86_64, Windows x86_64, Intel macOS x86_64, and Apple silicon macOS arm64. Unix downloads are `.tar.gz` files; Windows downloads are `.zip` files. Each archive contains the interpreter executable and its license. Verify downloads with the `SHA256SUMS` file attached to each [GitHub Release](https://github.com/diegopn/potoo-karel-interpreter/releases).

## License

This project is licensed under [GPL-3.0-or-later](LICENSE).

## Project policies

- [Code of conduct](CODE_OF_CONDUCT.md)
- [Contributing](CONTRIBUTING.md)
- [Security policy](SECURITY.md)
- [GPL-3.0-or-later license](LICENSE)
