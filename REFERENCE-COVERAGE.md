# Karel Robot reference coverage

## Selected source

- [Stanford Karel Reader, Java reference card](https://compedu.stanford.edu/karel-reader/docs/java/en/reference.html)
- [Stanford Karel Reader, Java chapters](https://compedu.stanford.edu/karel-reader/docs/java/en/)
- [Stanford Karel reference PDF](https://compedu.stanford.edu/karel-reader/docs/original.pdf)

Karel Robot here means Stanford's Java Karel dialect. The implementation follows the language subset taught by the reader and is not a general Java virtual machine.

## Implemented language forms

| Area | Coverage |
| --- | --- |
| Program structure | Optional Java `package` and `import` declarations; one class extending `Karel` or `SuperKarel`; `public void run()` entry point; helper methods. |
| Types and methods | `void`, `int`, `double`, `boolean`, and `Color`; typed parameters and return values; local variable scopes; recursive method calls. Parameters and non-void returns extend the reference card's parameterless `private void` helper methods. |
| Commands | `move()`, `turnLeft()`, `putBeeper()`, `pickBeeper()`; plus `turnRight()`, `turnAround()`, `random()`, `random(p)`, and `paintCorner(color)` for `SuperKarel`. |
| Conditions | `frontIsClear()`, `frontIsBlocked()`, `leftIsClear()`, `leftIsBlocked()`, `rightIsClear()`, `rightIsBlocked()`, `beepersPresent()`, `noBeepersPresent()`, `beepersInBag()`, `noBeepersInBag()`, `facingNorth()`, `facingSouth()`, `facingEast()`, `facingWest()`, and their `notFacing...()` complements. `SuperKarel` also supports `cornerColorIs(color)`. |
| Control flow | `if`, optional `else`, `while`, and Java's `for (int i = 0; i < count; i++)` form. Blocks and single statements are accepted. |
| Expressions | Integer and real arithmetic, comparisons, equality, `!`, `&&`, `||`, parentheses, boolean literals, method calls, and color constants. `&&` and `||` short-circuit. |

## World model

- The world is a finite grid with one-based coordinates. Its outer boundary acts as walls; `World::add_wall` adds interior walls between adjacent corners.
- Karel starts at `(1, 1)` facing east. The default world is 10 by 10.
- The default beeper bag is unlimited, matching the Stanford reader. Embedders can configure a finite count or an empty bag.
- Beeper piles and corner colors are stored per corner. In source programs, `Color.NO_COLOR` represents an unpainted corner; the Rust host API represents it as `None` and treats `Color::NoColor` the same way.
- `Host` provides access to the world and an event callback for movement, turns, beeper operations, and painting. It may override random choices.

## Boundaries

- This is the Karel teaching subset, not general Java. It does not implement fields, arrays, strings, arbitrary classes or inheritance, exceptions, `switch`, `break`, or `continue`.
- The parser caps nested statements and expressions at 256 levels. Runtime execution is capped at one million statements and loop steps and 256 nested method calls. A world may contain at most one million corners.
- The default `random` source is a seeded pseudorandom generator. Supply a custom `Host` or seed when a different random sequence is needed.
- The command-line runner creates one configured world and reports the final state. Embedding applications can render each `WorldEvent` as it occurs.
