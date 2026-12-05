# N7 Training Program

A portable Windows app that builds custom **Mass Effect 1 Legendary Edition end-game
character exports**, so you can import a Commander Shepard into ME2 with the important
choices already made, without replaying ME1.

## Features

- Pick gender, class, level, origin, service history, credits and first name.
- Major decisions: Virmire survivor, romance, Wrex, the Council and councilor, the Rachni
  Queen, Feros, Shiala, Kirrahe, Garrus, Bring Down the Sky, Tali's geth data, and more.
- Minor carry-overs on an Advanced tab.
- Paragon/Renegade estimated from your choices, with fine-tuning.
- Conflict warnings in the style of the Dragon Age Keep. A conflict shows on the entry and
  in a summary, and export stays blocked until you fix it. Some dependencies are fixed for
  you automatically.
- Spoiler control (None, Light, Full), archetype presets, a codex-style dossier summary,
  ME2/ME3 ripple badges, and choice popularity with its source.
- Import a custom face from one of your own saves.
- Shareable JSON profiles.
- Validate before export, auto-detect the save folder, and back it up before writing.
- Portable: a single exe with no installer and no registry writes.

v1 supports the **Legendary Edition** (`.pcsav`). Original Trilogy (`.MassEffectSave`)
support is planned for v1.1, and the format layer is built so it can be added as another
codec.

## Download and updates

Grab the latest portable exe: [N7TrainingProgram.exe](https://github.com/TheTechPunk/n7-training-program/releases/latest/download/N7TrainingProgram.exe). No installer; it keeps its data in `N7Data/` next to the exe.

The app checks GitHub Releases on launch (and from **Check for updates** in the footer). When a newer version exists it offers **Install and restart**: it downloads the new exe and its `.sig`, verifies the Ed25519 signature against the public key built into the app, swaps itself in place and relaunches. An unsigned or tampered download is refused.

### Cutting a release (maintainers)

1. Bump `version` in the root `Cargo.toml` and merge to `main` (or push a matching `v*` tag).
2. `.github/workflows/release.yml` sees no release for that version yet, builds on Windows, signs with the `N7_UPDATE_SIGNING_KEY` Actions secret (a hex Ed25519 seed from `n7 gen-key`, or an unencrypted OpenSSH Ed25519 private key such as Bitwarden makes, matching `UPDATE_PUBLIC_KEY` in `crates/n7-core/src/update_sig.rs`), and publishes the exe, `.sig` and `SHA256SUMS.txt`.

Keep a private backup of the signing seed. If it is lost, generate a new key, update `UPDATE_PUBLIC_KEY`, and users must download that one release manually.

## How the template works

Every export is **synthetic**. The app does not ship, embed or patch anyone else's save.
It writes a fresh character export from your profile, the bundled flag catalog, class data,
and a baseline of story-progress plot IDs that every end-game save shares. See
[`docs/synthetic-template.md`](docs/synthetic-template.md) and
[`docs/save-format.md`](docs/save-format.md).

## Command line

```
cargo run -p n7-cli -- default-profile > me.n7profile.json
cargo run -p n7-cli -- validate me.n7profile.json
cargo run -p n7-cli -- build me.n7profile.json -o Char_01.pcsav
cargo run -p n7-cli -- inspect "path\to\Char_01.pcsav"
```

Copy the built file to `Documents\BioWare\Mass Effect Legendary Edition\Save\ME1\Char\`.
Then start ME2 LE, choose New Career, and import it.

## License

GPL-3.0-or-later; see [`LICENSE`](LICENSE). It reuses the save layout and class/item
databases from [Trilogy Save Editor](https://github.com/KarlitosVII/trilogy-save-editor)
(CeCILL 2.1, which is GPL-compatible). See [`THIRD_PARTY.md`](THIRD_PARTY.md).

## Disclaimer

This is an unofficial fan tool, not affiliated with or endorsed by Electronic Arts or
BioWare. Mass Effect is a trademark of Electronic Arts Inc. Back up your saves.
Choice popularity figures are restated from their named sources.

## Building

The desktop app is a Tauri 2 shell (`app/src-tauri`) around `n7-core`, with a plain
HTML/CSS/JS front end in `app/ui` (no Node build step; fonts are bundled for offline use).

Requirements: Rust stable. On Windows, WebView2 (preinstalled on Windows 10/11). On Linux,
`libwebkit2gtk-4.1-dev librsvg2-dev libayatana-appindicator3-dev`.

```sh
cargo test --workspace                              # core tests
cargo build --release -p n7-training-program        # app
```

The Windows build produces a single portable `target/release/N7TrainingProgram.exe`: no
installer and no registry writes. If the folder next to the exe is writable, WebView data
goes to `N7Data/webview` beside it. CI (`.github/workflows/build.yml`) runs the tests on
Linux and uploads the Windows exe as the `N7TrainingProgram-windows-portable` artifact.

To work on the UI without Rust, open `app/ui/index.html` in a browser: `app/ui/mock.js`
supplies a small fake backend whenever the Tauri runtime is absent.
