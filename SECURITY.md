# Security Policy & Transparency (سياسة الأمان والشفافية)

**EzzFrame** is 100% free and open source under the [MIT License](LICENSE). Every line of the frontend (TypeScript/React) and backend (Rust/Tauri) is publicly auditable in this repository.

---

## What EzzFrame Does — and Never Does

- **Zero Telemetry & Zero Tracking:** EzzFrame does not collect analytics, hardware IDs, IP addresses, or personal data.
- **No Background Services or Kernel Drivers:** EzzFrame only runs when you open it and exits completely when closed. It never installs Windows services, scheduled tasks, or kernel drivers.
- **Strict Anti-Cheat Protection:** Online / anti-cheat titles (Easy Anti-Cheat, BattlEye, Vanguard, VAC, Ricochet, etc.) are strictly blocked from DLL injection in both the UI and the Rust backend to protect your accounts.
- **Automatic Backups & Clean Restore:** Before modifying or swapping any game file, EzzFrame creates a local backup and supports 1-click full restoration.
- **Safe Mod & Archive Handling:** Path traversal (`Zip Slip`) is blocked, untrusted `.exe` / `.bat` scripts inside mod archives are rejected, and external Arabic translation installers are scanned via Windows Defender (`MpCmdRun.exe`) before execution (never bypassed).

---

## External Network Connections

EzzFrame only communicates over `HTTPS` with the following public sources:

| Domain | Purpose |
| --- | --- |
| `api.github.com`, `github.com`, `raw.githubusercontent.com`, `objects.githubusercontent.com` | Checking for EzzFrame updates and downloading official open-source engines (`dlssg_for_sm86`, `OptiScaler`, `MFG-Unlocker`, `dlss-swapper` signed DLL manifest, open-source mod loaders, and the `FrameShift-Arabic` / save-file catalogs). |
| `store.steampowered.com`, `shared.akamai.steamstatic.com` | Fetching official HD game cover artwork and hero banners. |

No other servers are contacted.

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
