import { Coffee } from "lucide-react";
import { EzzFrameLogo } from "./EzzFrameLogo";
import type { Dictionary, Lang } from "../i18n";
import type { SystemReadiness } from "../types";

interface TopBarProps {
  t: Dictionary;
  lang: Lang;
  system: SystemReadiness;
  activeSection: "library" | "arabic" | "saves" | "mods";
  onSelectSection: (section: "library" | "arabic" | "saves" | "mods") => void;
  onOpenSupport: () => void;
  onToggleLang: () => void;
}

export function TopBar({
  t,
  lang,
  system,
  activeSection,
  onSelectSection,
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
          onClick={onToggleLang}
          className="h-8 px-3 rounded-lg border border-white/[0.1] hover:bg-white/[0.06] text-[13px] font-medium text-[#ededed] transition-colors cursor-pointer"
        >
          {lang === "ar" ? "EN" : "العربية"}
        </button>
      </div>
    </header>
  );
}
