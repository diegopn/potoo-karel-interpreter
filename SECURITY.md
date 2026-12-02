# Security Policy

## Supported versions

The `develop` branch is the active development line. Reports affecting `develop` and the latest published release will be considered; older releases may no longer receive security updates.

## Report a vulnerability

Do not publish vulnerability details in issues, pull requests, discussions, or public comments. If GitHub provides the private **Report a vulnerability** form on the repository’s Security page, use it. Otherwise, use the [Potoo contact page](https://diegopn.github.io/#contato) only to request a private reporting channel. Do not include technical details or a proof of concept in that first message.

After arranging a private channel, include the affected version or commit, Rust version, operating system, reproduction steps, impact, and a minimal Karel Robot example. Remove credentials, personal information, and unrelated data.

For non-security issues, see [CONTRIBUTING.md](CONTRIBUTING.md). For conduct concerns, see [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md).

## Security boundaries

The runtime executes the supported Karel Robot subset in memory. The language has no filesystem, network, or process operations. The CLI reads the source file named by the user. A `Host` implementation can expose additional effects through its callbacks and remains responsible for constraining them.

The world is limited to one million corners. Parsing is limited to 256 nested statements and expressions; execution is limited to one million statements and loop steps and 256 nested method calls. These limits reduce accidental resource exhaustion, but do not provide operating-system isolation for untrusted programs or custom hosts.
