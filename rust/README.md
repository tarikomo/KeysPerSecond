# KeysPerSecond (Rust Port)

Java版 (`KeysPerSecond` v8.9) の全仕様を Rust + Win32 API で再現した軽量ネイティブ実装です。

## ビルド方法 (Windows)

```powershell
cd rust
cargo build --release
```

生成物: `rust/target/release/KeysPerSecond.exe`（単一実行ファイル・約1.1MB・JVM不要）

## テスト実行

```powershell
cd rust
cargo test
```
