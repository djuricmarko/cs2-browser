# Contributing to CS2 Browser

Thanks for taking the time to contribute! Bug reports, feature ideas, documentation fixes and code
are all welcome.

By participating you agree to follow the [Code of Conduct](CODE_OF_CONDUCT.md).

## Ways to contribute

- **Report a bug**: open an issue with the *Bug report* template. Include your OS, the app version
  and steps to reproduce.
- **Suggest a feature**: open an issue with the *Feature request* template and describe the problem
  it solves.
- **Send a pull request**: for anything larger than a small fix, open an issue first so we can agree
  on the approach before you spend time on it.
- **Security issues**: please do **not** open a public issue. See [SECURITY.md](SECURITY.md).

## Development setup

You need [Rust](https://rustup.rs) 1.92 or newer and a free
[Steam Web API key](https://steamcommunity.com/dev/apikey) to load the server list.

```sh
git clone https://github.com/<your-username>/cs2-browser.git
cd cs2-browser
cargo run
```

Useful commands while working:

```sh
cargo run -- --probe 203.0.113.10:27015   # query one server without the GUI
CS2B_API_KEY=your_key cargo run -- --list  # fetch the server list without the GUI
CS2B_DATA_DIR=/tmp/cs2b cargo run          # use a throwaway config folder
```

See [How it works](README.md#how-it-works) for an overview of the code layout.

## Pull request workflow

`main` is protected: every change goes through a pull request, CI must pass, and a maintainer must
approve it before it is merged.

1. Fork the repository and create a branch from `main`
   (`feat/country-flags`, `fix/ping-timeout`, …).
2. Make your change. Add or update tests when you change behavior. The A2S parser, filters,
   storage and slot watcher all have unit tests next to the code.
3. Make sure everything passes locally:

   ```sh
   cargo fmt --check
   cargo clippy --all-targets -- -D warnings
   cargo test
   ```

4. Push your branch and open a pull request against `main`. Fill in the template.
   PRs are squash-merged and the **PR title becomes the commit message**, so the title must follow
   Conventional Commits (a CI check verifies it).
5. Address review comments. Push new commits to the same branch; the PR updates automatically.

## Commit messages

This project uses [Conventional Commits](https://www.conventionalcommits.org):

```
<type>(<optional scope>): <description>
```

| Type | Use for |
|---|---|
| `feat` | A new feature |
| `fix` | A bug fix |
| `docs` | Documentation only |
| `style` | Formatting, no code change |
| `refactor` | Code change that neither fixes a bug nor adds a feature |
| `perf` | Performance improvement |
| `test` | Adding or fixing tests |
| `build` | Build system or dependencies |
| `ci` | CI configuration |
| `chore` | Other maintenance |

Examples:

```
feat(ui): show country flags next to server names
fix(a2s): handle servers that send an empty player list
docs: explain the --probe command
```

Use the imperative mood, keep the first line under ~72 characters, and mark breaking changes with
`!` (`feat!: ...`) or a `BREAKING CHANGE:` footer.

## Code style

- `rustfmt` defaults; CI rejects unformatted code.
- No new `clippy` warnings.
- UI text is in English.
- Keep the app portable: avoid dependencies that need system libraries at runtime (for example
  OpenSSL); prefer pure-Rust crates.
- Network work belongs in the worker (`src/worker.rs`), never on the UI thread.

## License

By contributing, you agree that your contributions will be licensed under the [MIT License](LICENSE).
