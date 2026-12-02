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

This repository implements the Stanford Java Karel Robot dialect independently from any desktop interface. Its supported grammar and world behavior are listed in [reference coverage](REFERENCE-COVERAGE.md); it is not a general Java interpreter.

## Language coverage

The parser accepts a Karel class extending `Karel` or `SuperKarel`, a `public void run()` entry point, helper methods, local `int`, `double`, `boolean`, and `Color` variables, method parameters, expressions, conditionals, `while` loops, and the canonical Java Karel `for` loop. It implements the base movement, turning, and beeper commands and all conditions on Stanford's Java reference card. `SuperKarel` adds turns, random conditions, corner colors, and color predicates.

The runtime includes a finite rectangular world with configurable dimensions, robot position and direction, walls, beeper piles, a finite or unlimited beeper bag, and corner colors. Invalid moves and beeper operations return source-located runtime errors. The public `Host` trait exposes the world and reports events so an embedding application can display or animate execution.

## Command-line runner

Run a Java Karel source file in a default 10 by 10 world, with Karel at `(1, 1)` facing east and an unlimited bag:

```sh
potoo-karel program.java
```

Configure a world with repeatable flags:

```sh
potoo-karel program.java \
  --size 8 6 \
  --robot 1 1 north \
  --bag 12 \
  --beepers 4 3 2 \
  --wall 2 2 east \
  --color 5 2 yellow \
  --seed 1234
```

Coordinates start at `(1, 1)`. The runner prints Karel's final position and direction, remaining bag count, beeper piles, and colored corners.

## Use as a library

Call `parse` and `execute`, or use `run` to do both. Create a `World` with `World::new`, then set its starting pose, bag, walls, beepers, and colors. Pass the world as a `Host`, or implement `Host` to observe world events and provide a custom random source.

## Limits

The world is limited to one million corners. The parser limits nested statements and expressions to 256 levels, execution to one million statements and loop steps, and recursive method depth to 256. The `random` condition uses a seeded pseudorandom generator by default; embedders can supply their own source or set the seed.

## Development

Install Rust 1.93 or later. From the repository root, run:

```sh
cargo fmt --all -- --check
cargo check --locked
```

No prebuilt release has been published.

## License

This project is licensed under [GPL-3.0-or-later](LICENSE).

## Project policies

- [Code of conduct](CODE_OF_CONDUCT.md)
- [Contributing](CONTRIBUTING.md)
- [Security policy](SECURITY.md)
- [GPL-3.0-or-later license](LICENSE)
