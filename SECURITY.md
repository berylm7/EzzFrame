# Security Policy & Transparency (سياسة الأمان والشفافية)

**EzzFrame** is 100% free and open source under the [MIT License](LICENSE). Every line of the frontend (TypeScript/React) and backend (Rust/Tauri) is publicly auditable in this repository.

---

## What EzzFrame Does — and Never Does

- **Zero Telemetry & Zero Tracking:** EzzFrame does not collect analytics, hardware IDs, IP addresses, or personal data.
- **No Background Services or Kernel Drivers:** EzzFrame only runs when you open it and exits completely when closed. It never installs Windows services, scheduled tasks, or kernel drivers.
- **Strict Anti-Cheat Protection:** Online / anti-cheat titles (Easy Anti-Cheat, BattlEye, Vanguard, VAC, Ricochet, etc.) are strictly blocked from DLL injection in both the UI and the Rust backend to protect your accounts.
- **Automatic Backups & Clean Restore:** Before modifying or swapping any game file, EzzFrame creates a local backup and supports 1-click full restoration.
- **Safe Mod & Archive Handling:** Path traversal (`Zip Slip`) is blocked, untrusted executables and scripts (`.exe`, `.msi`, `.bat`, `.cmd`, `.ps1`, `.vbs`, `.js`, etc.) inside mod, save-file, and direct Arabic patch archives are rejected prior to extraction, self-update installers are cryptographically verified against official `SHA256SUMS.txt` before execution, and external Arabic translation installers are scanned via Windows Defender (`MpCmdRun.exe`) before execution (never bypassed).

---

## External Network Connections

EzzFrame only communicates over `HTTPS` with the following public sources:

| Domain | Purpose |
| --- | --- |
| `api.github.com`, `github.com`, `raw.githubusercontent.com`, `objects.githubusercontent.com` | Checking for EzzFrame updates (`SHA256SUMS.txt` verified), reading optional developer announcements (`announcements.json`), and downloading user-requested open-source engines (`dlssg_for_sm86`, `OptiScaler`, `MFG-Unlocker`), the `dlss-swapper` signed DLL manifest, open-source mod loaders, and the `FrameShift-Arabic` / `SaveFile` catalogs. |
| `store.steampowered.com`, `shared.akamai.steamstatic.com` | Fetching official HD game cover artwork and hero banners. |
| `dlss-swapper-downloads.beeradmoore.com` | Downloading official NVIDIA, AMD, and Intel digitally signed upscaler / frame-generation DLL archives explicitly selected by the user in **DLSS Swapper** (verified against MD5 checksums and Authenticode signature metadata). |
| `ta3reebat.net` | Downloading community Arabic game translation archives explicitly selected by the user from the **Arabic Patches** catalog (verified via SHA-256 and scanned with Windows Defender `MpCmdRun.exe` before running any external installer). |

No other servers are contacted directly by EzzFrame. External reference links (such as Nexus Mods pages, translator websites, Discord, or Ko-fi) are never fetched in the background and only open in your default web browser when you explicitly click them.

---

## How to Verify Every Release

1. **GitHub Build Provenance (Automated Cloud Builds):**
   Official installers built by `.github/workflows/release.yml` run directly on GitHub's clean `windows-latest` runners and include cryptographic **GitHub Build Provenance Attestations**. You can verify any downloaded installer using the GitHub CLI:
   ```powershell
   gh attestation verify EzzFrame_<version>_x64-setup.exe --repo berylm7/EzzFrame
   ```
2. **SHA-256 Checksum:**
   Compare the hash published on the [Releases page](https://github.com/berylm7/EzzFrame/releases) (`SHA256SUMS.txt`) against your downloaded file:
   ```powershell
   Get-FileHash .\EzzFrame_<version>_x64-setup.exe -Algorithm SHA256
   ```
3. **Build It Yourself From Source:**
   See the **Build from Source** section in [README.md](README.md) to compile EzzFrame directly from this repository on your own machine.

---

## Why Windows SmartScreen May Show a Warning

Windows SmartScreen warns on unsigned `.exe` installers from independent open-source developers until the binary builds reputation or is signed with a trusted code-signing certificate. This does **not** mean the installer contains malware — you can verify the SHA-256 hash, check GitHub Build Provenance, scan it on [VirusTotal](https://www.virustotal.com/), or compile from source.

---

## Code Signing Policy

Free code signing provided by [SignPath.io](https://about.signpath.io/), certificate by [SignPath Foundation](https://signpath.org/) *(application submitted / pending approval for official Windows release installers)*.

### Team Roles

- **Committers and reviewers:** [berylm7](https://github.com/berylm7) (Bashar Aldoss)
- **Approvers:** [berylm7](https://github.com/berylm7) (Bashar Aldoss)

### Privacy Policy

This program will not transfer any information to other networked systems unless specifically requested by the user or the person installing or operating it. EzzFrame collects zero telemetry, zero analytics, and zero personal data — all HTTPS requests listed above are strictly initiated for checking updates, fetching official game cover artwork, or downloading user-requested open-source engines, mods, translations, and save files.

---

## Code Transparency: Process, Registry & `unsafe` Win32 FFI

For independent security reviewers and automated audits, every potentially sensitive API usage in `src-tauri/src/` is documented below:

| File | API / Pattern | Exact Purpose |
| --- | --- | --- |
| `arabic_patches.rs` | `Command::new` (`MpCmdRun.exe`, `CREATE_NO_WINDOW`) | Scans downloaded Arabic translation installers with **Windows Defender** before execution (never bypassed). |
| `arabic_patches.rs` | `Command::new` (user-selected installer) | Launches the scanned translation installer only when explicitly requested by the user. |
| `game_mods.rs` | `Command::new` (`7z`, `unrar`, `tar.exe`, `CREATE_NO_WINDOW`) | Extracts user-downloaded mod archives into a temp folder after Zip-Slip validation. |
| `game_mods.rs` | `Command::new` (user-selected mod tool / `cmd`) | Launches a mod manager tool explicitly clicked by the user. |
| `installer.rs` | `unsafe` (`ShellExecuteExW` with `runas`, `WaitForSingleObject`, `CloseHandle`) | Prompts Windows UAC elevation only when modifying a game installed inside a protected folder (e.g., `C:\Program Files`) for user-requested engine, DLL swapper, mod, or Arabic patch operations. |
| `lib.rs` | `Command::new` (`explorer.exe`, app/game launch) | Opens a game folder in Windows Explorer, launches a user-selected game, or runs the `SHA256SUMS.txt`-verified EzzFrame update installer. |
| `lib.rs` | `unsafe` (`ShellExecuteW`) | Opens validated `https://` links in the user's default browser. |
| `nvapi_drs.rs` | `unsafe` (`LoadLibrary` / `GetProcAddress` on NVIDIA `nvapi64.dll`) | Reads/applies official NVIDIA Driver Settings (DRS) for RTX 5000 native MFG and DLSS 4 preset overrides — zero DLL injection. |
| `http.rs`, `save_files.rs`, `scanner.rs`, `system.rs` | `winreg::RegKey` (**read-only**) | Reads system proxy settings, installed game library paths (Steam/Epic/GOG/Xbox), and Windows HAGS status. **EzzFrame performs zero registry writes** (`set_value` / `delete_value` are never called). |
| `scanner.rs` | `unsafe` (`GetDriveTypeW`) | Filters for fixed local drives when scanning for installed games. |

All download helpers (`arabic_patches.rs`, `dlss_swapper.rs`, `http.rs`, `lib.rs`, `save_files.rs`) explicitly reject non-`https://` URLs.

---

## Reporting a Security Vulnerability (الإبلاغ عن ثغرة أمنية)

If you discover a security vulnerability in EzzFrame, please report it responsibly:

- **Preferred:** Use [GitHub Private Security Advisories](https://github.com/berylm7/EzzFrame/security/advisories/new) on this repository.
- **Community & Bug Reports:** Join our [Discord server](https://discord.gg/nyAgMRwxbq).

---

## ملخص سريع بالعربية

تطبيق **EzzFrame** مجاني ومفتوح المصدر بالكامل تحت رخصة **MIT**:
- لا يجمع أي بيانات شخصية أو تتبّع (Zero Telemetry) ولا يعمل في الخلفية بعد إغلاقه.
- لا يلمس ألعاب الأونلاين المحمية بأنظمة مكافحة الغش (Anti-Cheat).
- يمكنك التحقق من كل إصدار عبر **إثبات البناء الرسمي من GitHub (Build Provenance)** أو بصمة **SHA-256** أو فحصه على **VirusTotal** أو بنائه بنفسك مباشرة من الكود المصدري.
- للتبليغ عن أي مشكلة أو استفسار، تواصل معنا عبر [سيرفر الديسكورد الرسمي](https://discord.gg/nyAgMRwxbq).
