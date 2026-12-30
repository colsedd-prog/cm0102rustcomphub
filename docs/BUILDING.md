# Building

You need Windows, [Rust](https://rustup.rs) with the targets `i686-pc-windows-msvc` and `x86_64-pc-windows-msvc`, the Visual Studio C++ build tools and Python 3. Nothing of the game is needed to build.

```powershell
$env:CM_INTEIRA = '1'          # the release build
python tools/montar_exe.py     # 32 bits: exe/target/i686-pc-windows-msvc/release/cm0102-rust.exe
python tools/x64_tree.py       # writes the 64-bit source in x64/
python tools/montar_exe.py --x64
cd central-editor; cargo build --release
```

The release calls the two exes `cm0102-hub.exe` and `cm0102-hub-64.exe`.

| Folder | What it is |
|---|---|
| `rust/` | the game: `src/motor/` has one file for each source file of the original, and `central_*.rs` is what plays the competitions of the files |
| `exe/` | the program around it |
| `central-base/` | reads, checks and fits the competition files; used by the game and by the editor |
| `central-editor/` | the editor |
| `central/biblioteca/` | the original competitions, one file each |
| `central/catalogo/` | the catalogue |
| `cm0102-base/` | video, window and saves |

Tests: `cargo test --release` in `rust`, `central-base`, `central-editor` and `cm0102-base`.

The feature `clz` of the crate `rust` adds a third screen of options, made for a community patch. It is off here and is not part of the releases.

Where a comment says `CM0102/docs/...`, the document is in the [CM0102](https://github.com/CM0102-Rust/CM0102) repository.
