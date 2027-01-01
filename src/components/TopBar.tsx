import { ArrowDownToLine, Coffee, RefreshCw } from "lucide-react";
import { EzzFrameLogo } from "./EzzFrameLogo";
import type { Dictionary, Lang } from "../i18n";
import type { AppUpdateInfo, SystemReadiness } from "../types";

interface TopBarProps {
  t: Dictionary;
  lang: Lang;
  system: SystemReadiness;
  appVersion: string;
  appUpdate: AppUpdateInfo | null;
  checkingUpdate: boolean;
  updatingApp: boolean;
  activeSection: "library" | "arabic" | "saves" | "mods";
  onSelectSection: (section: "library" | "arabic" | "saves" | "mods") => void;
  onCheckAppUpdate: () => void;
  onInstallAppUpdate: () => void;
  onOpenDiscord: () => void;
  onOpenSupport: () => void;
  onToggleLang: () => void;
}

export function TopBar({
  t,
  lang,
  system,
  appVersion,
  appUpdate,
  checkingUpdate,
  updatingApp,
  activeSection,
  onSelectSection,
  onCheckAppUpdate,
  onInstallAppUpdate,
  onOpenDiscord,
  onOpenSupport,
  onToggleLang,
}: TopBarProps) {
  const isRtx = system.gpuFamily === "nvidiaRtx";
  const isKnownNonRtx =
    system.gpuFamily === "amdRdna4" ||
    system.gpuFamily === "amdRdna3" ||
    system.gpuFamily === "amdRdna2" ||
    system.gpuFamily === "amdRdna1" ||
    system.gpuFamily === "amdOther" ||
    system.gpuFamily === "intelArc" ||
    system.gpuFamily === "nvidiaGtx16" ||
    system.gpuFamily === "nvidiaGtx";
  const allReady = isRtx
    ? system.driverMeetsFloor && system.hags === "enabled"
    : isKnownNonRtx;
  const attentionLabel =
    isRtx && system.driverMeetsFloor && system.hags !== "enabled"
      ? t.hagsOff
      : t.systemAttention;

  const statusTooltip = [
    system.gpuName,
    ...(isRtx
      ? [
          `${t.driver}: ${system.driverVersion ? system.driverVersion.toFixed(2) : "—"}`,
          system.hags === "enabled"
            ? t.hagsOn
            : system.hags === "disabled"
              ? t.hagsOff
              : t.hagsUnknown,
        ]
      : []),
  ].join(" • ");

  return (
    <header className="h-14 shrink-0 border-b border-white/[0.08] bg-[#0f0f10] px-6 flex items-center justify-between gap-4">
      <div className="flex items-center gap-6 min-w-0">
        <button
          type="button"
          onClick={() => onSelectSection("library")}
          className="flex items-center gap-2.5 cursor-pointer shrink-0"
        >
          <EzzFrameLogo size={26} />
          <bdi
            dir="ltr"
            className="text-[17px] font-semibold text-[#ededed] leading-none"
          >
            {t.appName}
          </bdi>
        </button>

        <nav className="flex items-center gap-1">
          <button
            type="button"
            onClick={() => onSelectSection("library")}
            className={`h-8 px-3 rounded-lg text-[14px] transition-colors cursor-pointer ${
              activeSection === "library"
                ? "bg-white/[0.08] text-[#ededed] font-medium"
                : "text-[#a1a1a6] hover:text-[#ededed] hover:bg-white/[0.04]"
            }`}
          >
            {t.navLibrary}
          </button>
          <button
            type="button"
            onClick={() => onSelectSection("arabic")}
            className={`h-8 px-3 rounded-lg text-[14px] transition-colors cursor-pointer ${
              activeSection === "arabic"
                ? "bg-white/[0.08] text-[#ededed] font-medium"
                : "text-[#a1a1a6] hover:text-[#ededed] hover:bg-white/[0.04]"
            }`}
          >
            {t.navArabic}
          </button>
          <button
            type="button"
            onClick={() => onSelectSection("saves")}
            className={`h-8 px-3 rounded-lg text-[14px] transition-colors cursor-pointer ${
              activeSection === "saves"
                ? "bg-white/[0.08] text-[#ededed] font-medium"
                : "text-[#a1a1a6] hover:text-[#ededed] hover:bg-white/[0.04]"
            }`}
          >
            {t.navSaves}
          </button>
          <button
            type="button"
            onClick={() => onSelectSection("mods")}
            className={`h-8 px-3 rounded-lg text-[14px] transition-colors cursor-pointer ${
              activeSection === "mods"
                ? "bg-white/[0.08] text-[#ededed] font-medium"
                : "text-[#a1a1a6] hover:text-[#ededed] hover:bg-white/[0.04]"
            }`}
          >
            {t.navMods}
          </button>
        </nav>
      </div>

      <div className="flex items-center gap-3 shrink-0">
        <div
          title={statusTooltip}
          className="hidden md:flex items-center gap-2 text-[13px] text-[#a1a1a6] me-1"
        >
          <span
            className={`w-2 h-2 rounded-full shrink-0 ${
              allReady ? "bg-[#4cc38a]" : "bg-[#e0a346]"
            }`}
          />
          <bdi dir="ltr" className="text-[#ededed]/90">
            {system.gpuName.replace(/^NVIDIA GeForce\s+/i, "")}
          </bdi>
          <span className="text-white/15">•</span>
          <span>{allReady ? t.systemReady : attentionLabel}</span>
        </div>

        <button
          type="button"
          onClick={onOpenDiscord}
          title={t.discordTooltip}
          className="h-8 px-3 rounded-lg border border-white/[0.1] hover:bg-[#5865F2]/15 hover:border-[#5865F2]/40 text-[13px] font-medium text-[#a1a1a6] hover:text-[#ededed] inline-flex items-center gap-1.5 transition-colors cursor-pointer"
        >
          <svg
            viewBox="0 0 24 24"
            fill="currentColor"
            aria-hidden="true"
            className="w-3.5 h-3.5 text-[#7984f5] shrink-0"
          >
            <path d="M20.317 4.37a19.791 19.791 0 0 0-4.885-1.515.074.074 0 0 0-.079.037c-.21.375-.444.864-.608 1.25a18.27 18.27 0 0 0-5.487 0 12.64 12.64 0 0 0-.617-1.25.077.077 0 0 0-.079-.037A19.736 19.736 0 0 0 3.677 4.37a.07.07 0 0 0-.032.027C.533 9.046-.32 13.58.099 18.057a.082.082 0 0 0 .031.057 19.9 19.9 0 0 0 5.993 3.03.078.078 0 0 0 .084-.028c.462-.63.874-1.295 1.226-1.994a.076.076 0 0 0-.041-.106 13.107 13.107 0 0 1-1.872-.892.077.077 0 0 1-.008-.128 10.2 10.2 0 0 0 .372-.292.074.074 0 0 1 .077-.01c3.928 1.793 8.18 1.793 12.062 0a.074.074 0 0 1 .078.01c.12.098.246.198.373.292a.077.077 0 0 1-.006.127 12.299 12.299 0 0 1-1.873.892.077.077 0 0 0-.041.107c.36.698.772 1.362 1.225 1.993a.076.076 0 0 0 .084.028 19.839 19.839 0 0 0 6.002-3.03.077.077 0 0 0 .032-.054c.5-5.177-.838-9.674-3.549-13.66a.061.061 0 0 0-.031-.028zM8.02 15.33c-1.183 0-2.157-1.085-2.157-2.419 0-1.333.956-2.419 2.157-2.419 1.21 0 2.176 1.096 2.157 2.42 0 1.333-.956 2.418-2.157 2.418zm7.975 0c-1.183 0-2.157-1.085-2.157-2.419 0-1.333.955-2.419 2.157-2.419 1.21 0 2.176 1.096 2.157 2.42 0 1.333-.946 2.418-2.157 2.418z" />
          </svg>
          <span>{t.discordButton}</span>
        </button>

        <button
          type="button"
          onClick={onOpenSupport}
          className="h-8 px-3 rounded-lg border border-white/[0.1] hover:bg-white/[0.06] text-[13px] font-medium text-[#a1a1a6] hover:text-[#ededed] inline-flex items-center gap-1.5 transition-colors cursor-pointer"
        >
          <Coffee
            className="w-3.5 h-3.5 text-[#e0a346] shrink-0"
            strokeWidth={1.8}
          />
          <span>{t.supportButton}</span>
        </button>

        <button
          type="button"
          disabled={checkingUpdate || updatingApp}
          onClick={appUpdate?.available ? onInstallAppUpdate : onCheckAppUpdate}
          title={
            appUpdate?.available && appUpdate.latestVersion
              ? `${t.appUpdateAvailable} (v${appUpdate.latestVersion})`
              : `${t.checkUpdatesButton}${appVersion ? ` • v${appVersion}` : ""}`
          }
          className={`h-8 px-3 rounded-lg border text-[13px] font-medium inline-flex items-center gap-1.5 transition-colors cursor-pointer disabled:opacity-50 ${
            appUpdate?.available
              ? "border-[#76b900]/45 hover:bg-[#76b900]/12 text-[#ededed]"
              : "border-white/[0.1] hover:bg-white/[0.06] text-[#a1a1a6] hover:text-[#ededed]"
          }`}
        >
          {checkingUpdate ? (
            <RefreshCw className="w-3.5 h-3.5 animate-spin shrink-0" strokeWidth={1.6} />
          ) : (
            <ArrowDownToLine className="w-3.5 h-3.5 shrink-0" strokeWidth={1.6} />
          )}
          <span>
            {checkingUpdate
              ? t.checkingUpdatesButton
              : appUpdate?.available && appUpdate.latestVersion
                ? `${t.updateAvailableButton} v${appUpdate.latestVersion}`
                : t.checkUpdatesButton}
          </span>
        </button>

        <button
          type="button"
          onClick={onToggleLang}
          className="h-8 px-3 rounded-lg border border-white/[0.1] hover:bg-white/[0.06] text-[13px] font-medium text-[#ededed] transition-colors cursor-pointer"
        >
          {lang === "ar" ? "EN" : "العربية"}
        </button>
      </div>
    </header>
  );
}
