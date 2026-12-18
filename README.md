<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/media/readme/title-dark.png">
    <img src="docs/media/readme/title-light.png" alt="Horizon" width="320">
  </picture>
</p>

<p align="center">
  <b>Minecraft 26.3, rewritten from scratch in Rust.</b><br>
  Unofficial language-fix fork with complete launcher translations and live catalog translation.
</p>

<p align="center">
  <a href="https://github.com/Luoysqi/horizon/releases"><b>Download</b></a> ·
  <a href="https://github.com/horizon-rust/horizon"><b>Upstream</b></a> ·
  <a href="LICENSE"><b>License</b></a>
</p>

<p align="center">
  <sub>Unofficial fork of <a href="https://github.com/horizon-rust/horizon">horizon-rust/horizon</a>, not affiliated with or endorsed by the Horizon Team.</sub>
</p>

<p align="center">
  <img src="docs/media/readme/hero-lookout.webp" alt="Horizon" width="100%">
</p>

<h2 align="center">Language fix</h2>

- Complete launcher catalog: 87 languages, 2,282 entries each (85 machine-translated; English and Chinese follow upstream).
- Browser catalog descriptions are machine-translated, cached, and refreshed on language switch. Disable with `HORIZON_LAUNCHER_NO_MT=1`.
- Reusable-control labels and browser support notes are localized.
- Version 0.2.110; based on `horizon-rust/horizon@e4f39395` (`77aa71bd`). Gameplay unchanged.

<h2 align="center">Download</h2>

Windows x64 builds are attached to [Releases](https://github.com/Luoysqi/horizon/releases). Requires your own Minecraft: Java Edition 26.3.

- `horizon-launcher-windows-x64-language-fix.exe` — standalone executable. Set `HORIZON_LAUNCHER_NO_SELF_UPDATE=1` before running.
- `horizon-launcher-windows-x64-language-fix.zip` — extract and run `launch.vbs` (recommended; disables self-update automatically).
- `launch.vbs` — place next to the executable and run it to start with self-update disabled.

SHA-256 (`horizon-launcher-windows-x64-language-fix.exe`):

```text
3A860CD9A0844E444E3703DC3359090C087B3CCCB62DB8197DF3E66E6BD12CA5
```

<h2 align="center">Before and after (Japanese)</h2>

<p align="center"><sub>Upstream (left) vs this fork (right).</sub></p>

<table align="center">
  <tr>
    <th align="center">Before</th>
    <th align="center">After</th>
  </tr>
  <tr>
    <td width="50%"><img src="docs/media/language-fix/settings-appearance-before.png" alt="Settings Appearance before"></td>
    <td width="50%"><img src="docs/media/language-fix/settings-appearance-after.png" alt="Settings Appearance after"></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/media/language-fix/data-privacy-before.png" alt="Data and privacy before"></td>
    <td width="50%"><img src="docs/media/language-fix/data-privacy-after.png" alt="Data and privacy after"></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/media/language-fix/new-instance-before.png" alt="New vanilla instance before"></td>
    <td width="50%"><img src="docs/media/language-fix/new-instance-after.png" alt="New vanilla instance after"></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/media/language-fix/mod-browser-before.png" alt="Mod browser before"></td>
    <td width="50%"><img src="docs/media/language-fix/mod-browser-after.png" alt="Mod browser after"></td>
  </tr>
</table>

<h2 align="center">Build and license</h2>

Build with the upstream [build guide](docs/native-client.md#run-from-a-checkout), setting `HORIZON_LAUNCHER_VERSION=0.2.110` and `HORIZON_LAUNCHER_TAG=launcher@0.2.110`.

Horizon is licensed under [GNU LGPL v3 or later](LICENSE). Not an official Minecraft product; not approved by or associated with Mojang or Microsoft.