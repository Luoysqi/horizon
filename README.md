<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/media/readme/title-dark.png">
    <img src="docs/media/readme/title-light.png" alt="Horizon" width="320">
  </picture>
</p>

<p align="center">
  <b>Minecraft 26.3, rewritten from scratch in Rust.</b><br>
  Unofficial language-fix fork with a complete launcher catalog and live catalog translation.
</p>

<p align="center">
  <a href="https://github.com/Luoysqi/horizon/releases"><b>Download the language-fix build</b></a> ·
  <a href="https://github.com/horizon-rust/horizon"><b>Upstream repository</b></a> ·
  <a href="docs/README.md"><b>Developer docs</b></a> ·
  <a href="LICENSE"><b>License</b></a>
</p>

<p align="center">
  <sub>This is an unofficial community fork of <a href="https://github.com/horizon-rust/horizon">horizon-rust/horizon</a>.
  It is not affiliated with or endorsed by the Horizon Team. Official builds are available only from
  <a href="https://playhorizon.dev">playhorizon.dev</a> or the <a href="https://github.com/horizon-rust/horizon/releases">upstream Releases</a>.</sub>
</p>

<p align="center">
  <img src="docs/media/readme/hero-lookout.webp" alt="A player's view from a wooden lookout over a village, with forest, snowy peaks and the sea running to the horizon" width="100%">
</p>

<h2 align="center">What this fork changes</h2>

- **Complete launcher catalog:** all 87 language files in `launcher/lang/` now contain 2,282 entries each. English and Chinese follow upstream; the other 85 locales are filled with machine translations.
- **Live catalog translation:** mod, modpack, resource pack, shader pack and data pack descriptions from the browser are machine-translated in the background, cached on disk, and refreshed when the language changes. Markdown code blocks, inline code and links are preserved. Set `HORIZON_LAUNCHER_NO_MT=1` to disable this.
- **Localized UI strings:** labels passed through reusable controls and browser support notes now follow the selected language.
- **Version 0.2.110:** built with `HORIZON_LAUNCHER_VERSION=0.2.110` and `HORIZON_LAUNCHER_TAG=launcher@0.2.110`; `horizon-launcher --version` prints `horizon-launcher 0.2.110`.
- **Self-update guard for this fork:** the bundled `launch.vbs` sets `HORIZON_LAUNCHER_NO_SELF_UPDATE=1` before starting the launcher so the official updater does not replace this build.

The fork is based on `horizon-rust/horizon@e4f39395` (branch commit `77aa71bd`). Gameplay code and upstream features are unchanged.

<h2 align="center">Before and after (Japanese)</h2>

<p align="center">
  <sub>Left: upstream build. Right: this fork. The catalog translator assumes English source text, so a third-party description originally written in another language may remain in that language.</sub>
</p>

<table align="center">
  <tr>
    <th align="center">Before</th>
    <th align="center">After</th>
  </tr>
  <tr>
    <td width="50%"><img src="docs/media/language-fix/settings-appearance-before.png" alt="Settings Appearance before: English theme descriptions and sidebar labels"></td>
    <td width="50%"><img src="docs/media/language-fix/settings-appearance-after.png" alt="Settings Appearance after: Japanese theme descriptions and sidebar labels"></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/media/language-fix/data-privacy-before.png" alt="Data and privacy before: English headings and descriptions"></td>
    <td width="50%"><img src="docs/media/language-fix/data-privacy-after.png" alt="Data and privacy after: Japanese headings and descriptions"></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/media/language-fix/new-instance-before.png" alt="New vanilla instance before: English action cards"></td>
    <td width="50%"><img src="docs/media/language-fix/new-instance-after.png" alt="New vanilla instance after: Japanese action cards"></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/media/language-fix/mod-browser-before.png" alt="Mod browser before: English project descriptions"></td>
    <td width="50%"><img src="docs/media/language-fix/mod-browser-after.png" alt="Mod browser after: Japanese project descriptions"></td>
  </tr>
</table>

<h2 align="center">Download</h2>

Windows x64 builds are attached to [Releases](https://github.com/Luoysqi/horizon/releases).

- **Standalone executable:** download `horizon-launcher-windows-x64-language-fix.exe`. Set `HORIZON_LAUNCHER_NO_SELF_UPDATE=1` before running it, otherwise a future official self-update may replace this fork.
- **Packaged release (recommended):** download `horizon-launcher-windows-x64-language-fix.zip`, extract it, and run `launch.vbs`. The script sets `HORIZON_LAUNCHER_NO_SELF_UPDATE=1` automatically.
- **Script for the standalone executable:** `launch.vbs` is also attached separately. Place it next to the executable and run it to start the fork with the self-update guard enabled.

SHA-256 for `horizon-launcher-windows-x64-language-fix.exe` (96,592,896 bytes):

```text
3A860CD9A0844E444E3703DC3359090C087B3CCCB62DB8197DF3E66E6BD12CA5
```

<h2 align="center">What you get</h2>

- **Vanilla Minecraft:** survival, creative and hardcore in every dimension, with the same terrain, mobs, villagers and redstone. Your saves open as they are.
- **Multiplayer:** play on vanilla and Horizon servers or over LAN, or share your world with friends by invite code. You can [host a server](https://playhorizon.dev/docs/hosting) too.
- **Mods:** Horizon's own mod system, with mods like zoom and a minimap, and shader packs. Browse the [catalogue](https://playhorizon.dev/mods) or [make a mod](https://playhorizon.dev/docs/make-a-mod).
- **Beyond vanilla:** terrain up to 1,024 chunks away, HDR, controller support, graphics presets and dynamic lights.
- **Dedicated server:** server software for high performance, low memory usage, and near instant startup. See [the server benchmark](docs/performance/server-benchmarks.md).

<h2 align="center">What you need</h2>

- **Your own copy of Minecraft: Java Edition.** Horizon ships no Minecraft files. It builds them from the game you bought, so install version 26.3 and start it once.
- **Windows x64** for the provided language-fix build. The source can be built on the platforms supported upstream; see the [build guide](docs/native-client.md#run-from-a-checkout).

<h2 align="center">Build from source</h2>

Build the launcher following the upstream [build guide](docs/native-client.md#run-from-a-checkout). To stamp this fork's version into the binary, set these environment variables before building the `horizon-launcher` package:

```powershell
$env:HORIZON_LAUNCHER_VERSION = "0.2.110"
$env:HORIZON_LAUNCHER_TAG = "launcher@0.2.110"
```

The fork was built on Windows x64 with Rust stable (`rustc 1.100.1`) and the Windows SDK resource compiler.

<h2 align="center">Credits and license</h2>

Horizon is created by the [Horizon Team](https://github.com/horizon-rust/horizon) and its [contributors](https://github.com/horizon-rust/horizon/graphs/contributors). This fork only adds launcher localization and catalog translation changes on top of their work. Machine translations should be reviewed before being relied on for critical UI text.

<sub>Horizon is released under the [GNU LGPL, version 3 or later](LICENSE), for the project's original work. Code merged before the move from MIT stays available under the [MIT licence](LICENSES/MIT.txt). Dependencies keep their own licences, see the [notices](THIRD_PARTY_NOTICES.md).</sub>

<sub>NOT AN OFFICIAL MINECRAFT PRODUCT. NOT APPROVED BY OR ASSOCIATED WITH MOJANG OR MICROSOFT. Minecraft is a trademark of Mojang Synergies AB; its code and assets belong to Mojang and Microsoft under the [Minecraft EULA](https://www.minecraft.net/en-us/eula).</sub>