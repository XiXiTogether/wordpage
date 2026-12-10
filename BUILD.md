# Build on Windows

Install the Rust stable MSVC toolchain, the Visual Studio C++ build tools, and Microsoft Edge WebView2 Runtime, then run:

```powershell
cargo build --release --locked
```

The executable is at `target/release/wordpage-desktop.exe`. A new local profile starts with the demonstration deck.
