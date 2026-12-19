# Contributing

Thanks for helping improve Valorant Resolution Changer.

## Reporting bugs

Open an issue with the **Bug report** template. Include your app version, Windows version, GPU, and the end of the log file. You can open the log from **About › Open data folder** in the app.

## Making changes

1. Fork the repository and create a branch from `main`.
2. Install [Rust](https://rustup.rs) 1.95 or newer.
3. Make your change. Keep functions small, and put logic that can be tested without a window in its own module with unit tests.
4. Run the same checks as CI:

   ```powershell
   cargo fmt --all
   cargo clippy --all-targets -- -D warnings
   cargo test
   ```

5. Try the change on a real Windows machine. Display and hotkey code can't be fully tested in CI.
6. Add a line to `CHANGELOG.md` under an `Unreleased` heading if users will notice the change.
7. Open a pull request and describe what changed and how you tested it.

## Code guidelines

- Keep each `unsafe` block around one Win32 call, with a `// SAFETY:` comment saying why it's fine.
- Don't `unwrap()` things that can fail on a user's machine. Fall back to a default or show a message.
- Keep text in the app short and plain. An error message should say what to do next.
- Don't break old `config.json` files. Existing keys keep their meaning.
- Write code the next person can read without a tour. A plain function beats a clever abstraction.
