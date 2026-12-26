# 🤖 b2ak — boot.img to AnyKernel zip

A command-line tool that turns an Android `boot.img` into an AnyKernel
flashable zip. It unpacks the image with `magiskboot`, swaps the extracted
kernel into a fresh AnyKernel checkout, and writes a recovery-flashable zip.

> **Attribution:** This project is a Rust rewrite of
> [zylhdrXP/bootimg-to-anykernel](https://github.com/zylhdrXP/bootimg-to-anykernel).
> The command flow follows that Python project.

---

## ⚙️ How it works

1. **Input** — a local `.img` file, a direct `http(s)` link, or a
   [gofile.io](https://gofile.io) link (`https://gofile.io/d/<content_id>`).
2. **magiskboot** — on first use the tool finds the latest Magisk release on
   GitHub, downloads the APK, and extracts the `magiskboot` binary matching the
   host architecture (x86_64, aarch64, x86, arm). It is cached in
   `$WORKSPACE_DIR/magiskboot`.
3. **Unpack** — `magiskboot unpack boot.img` runs inside a temporary directory.
4. **AnyKernel** — the extracted `kernel` is renamed to `Image`, a shallow
   clone of the AnyKernel repository is made, and `Image` is copied in.
5. **Zip** — the checkout is archived with all files at the zip root and `.git`
   excluded.

`git` must be on `PATH`. No OpenSSL development package is required: the HTTP
client uses rustls.

---

## 🚀 Usage

```bash
b2ak <boot.img | url> [-o OUTPUT.zip] [-p PASSWORD]
```

| Argument | Description |
| --- | --- |
| `<input>` | Local `boot.img` path, direct `http(s)` link, or gofile.io link |
| `-o`, `--output` | Output zip (default: `AnyKernel_Flashable.zip`) |
| `-p`, `--password` | Password for password-protected gofile.io content |
| `-h`, `--help` | Print help |
| `-V`, `--version` | Print version |

Examples:

```bash
b2ak boot.img
b2ak boot.img -o Pixel7_AnyKernel.zip
b2ak https://gofile.io/d/abc123
b2ak https://gofile.io/d/abc123 -p mypassword
b2ak https://example.com/boot.img -o out.zip
```

Progress logs go to stderr (`RUST_LOG=info` by default); the path of the
written zip is printed on stdout.

### 📱 gofile.io details

For a gofile link the tool:

1. Creates a temporary anonymous gofile account (or uses `GF_TOKEN`).
2. Recursively walks the content tree, preferring a file named `boot.img` and
   falling back to the first `.img` file.
3. Streams it into the temporary workspace and runs the normal pipeline.

If gofile changes its website-token obfuscation, set `GOFILE_WT_SALT` to the
current salt; otherwise the tool falls back to the built-in default.

---

## 🔧 Configuration

All settings are environment variables, read from the environment and an
optional `.env` file (see `.env.example`).

| Variable | Default | Description |
| --- | --- | --- |
| `ANYKERNEL_REPO` | `https://github.com/osm0sis/AnyKernel3.git` | Repository cloned for each run |
| `ANYKERNEL_BRANCH` | `master` | Branch passed to `git clone -b` |
| `GF_TOKEN` | — | gofile.io account token; anonymous account created when empty |
| `GF_TIMEOUT` | `15.0` | gofile.io connect/read timeout in seconds |
| `GOFILE_WT_SALT` | dynamic | Override the gofile website-token salt |
| `WORKSPACE_DIR` | `.` | Temporary files and cached `magiskboot` |
| `MAGISKBOOT_PATH` | `$WORKSPACE_DIR/magiskboot` | Cached magiskboot binary |
| `RUST_LOG` | `info` | `trace`, `debug`, `info`, `warn`, `error` |

---

## 📦 Downloads

Prebuilt binaries are attached to every GitHub Release. No Rust toolchain is
needed on the target machine.

| Platform | Rust target | Archive |
| --- | --- | --- |
| Linux x86_64 | `x86_64-unknown-linux-musl` | `b2ak-<version>-linux-x86_64.tar.gz` |
| Linux aarch64 | `aarch64-unknown-linux-musl` | `b2ak-<version>-linux-aarch64.tar.gz` |
| Linux armv7 | `armv7-unknown-linux-musleabihf` | `b2ak-<version>-linux-armv7.tar.gz` |
| Linux i686 | `i686-unknown-linux-musl` | `b2ak-<version>-linux-i686.tar.gz` |
| Windows x86_64 | `x86_64-pc-windows-gnu` | `b2ak-<version>-windows-x86_64.zip` |

Each archive contains the `b2ak` binary, `README.md`, and `.env.example`. A
combined `SHA256SUMS` file is published alongside the archives.

```bash
version=0.2.0
base="https://github.com/GegeDevs/b2ak-rust/releases/download/v${version}"

curl -LO "$base/b2ak-${version}-linux-x86_64.tar.gz"
curl -LO "$base/SHA256SUMS"
sha256sum -c SHA256SUMS

tar -xzf "b2ak-${version}-linux-x86_64.tar.gz"
./b2ak boot.img
```

### Windows note

The `magiskboot` binary inside the Magisk APK is an Android ELF binary, so it
cannot run on Windows and is not downloaded there. Set `MAGISKBOOT_PATH` to a
Windows `magiskboot` binary you provide; everything else works the same.

macOS is not a release target for the same reason: there is no Mach-O
`magiskboot`.

### Cutting a release

1. Bump `version` in `Cargo.toml`, run a build so `Cargo.lock` picks up the new
   version, and commit both files.
2. Tag the commit and push the tag:

   ```bash
   git tag v0.2.0
   git push origin v0.2.0
   ```

3. Alternatively, open **Actions → Release → Run workflow** and enter `v0.2.0`.
   The manual run creates the tag if it does not exist yet.

The version in the tag (or manual input) must match `Cargo.toml`, otherwise the
workflow fails before building. Versions containing a hyphen (for example
`v0.3.0-beta.1`) are published as pre-releases.

The `Release` workflow builds all targets with
[`cross`](https://github.com/cross-rs/cross), packages each binary, generates
`SHA256SUMS`, and publishes the GitHub Release.

---

## 🛠️ Build from source

Only needed when developing; releases are built by GitHub Actions.

```bash
cargo build --release --locked
cargo test --locked
cargo fmt --check
cargo clippy --all-targets -- -D warnings
```

The test suite covers the gofile RC4/salt helpers, content-ID extraction,
`boot.img` preference, zip root layout, and magiskboot candidate selection.

---

## 📂 Repository layout

| Path | Purpose |
| --- | --- |
| `src/main.rs` | CLI argument parsing and pipeline orchestration |
| `src/fetch.rs` | Direct HTTP and gofile.io download |
| `src/repack.rs` | magiskboot unpack, AnyKernel clone, zip creation |
| `src/gofile.rs` | gofile.io API, salt extraction, RC4/base64, recursive file walk |
| `src/magiskboot.rs` | Magisk APK download and arch-aware `magiskboot` extraction |
| `src/config.rs` | Environment configuration |
| `.github/workflows/ci.yml` | Format, clippy, tests, build on every push |
| `.github/workflows/release.yml` | Tag-driven multi-platform binary releases |
| `.env.example` | Environment template |

---

## 🧯 Troubleshooting

| Symptom | Fix |
| --- | --- |
| `failed to execute git` | Install `git` on the host. |
| `Failed to unpack the boot image` | The input is not a supported Android boot image, or it is corrupted. |
| magiskboot download fails | GitHub may be rate-limiting; retry, or place a working `magiskboot` at `MAGISKBOOT_PATH`. |
| `the link returned text/html` | Use a direct download link, not a preview page. |

---

## 📄 License

This is a Rust rewrite of
[zylhdrXP/bootimg-to-anykernel](https://github.com/zylhdrXP/bootimg-to-anykernel);
see that project for the original license and credits. The licenses of the
bundled dependencies also apply. AnyKernel3 is cloned at runtime and is not
redistributed with this tool.
