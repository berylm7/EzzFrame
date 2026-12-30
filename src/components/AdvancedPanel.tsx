import { useState } from "react";
import {
  Check,
  ChevronDown,
  ChevronUp,
  FileSearch,
  FolderOpen,
  RefreshCw,
  Trash2,
} from "lucide-react";
import type { Dictionary } from "../i18n";
import type {
  GameAnalysis,
  GameEntry,
  GpuTier,
  IniConfig,
  PackageCapabilities,
} from "../types";

interface AdvancedPanelProps {
  t: Dictionary;
  game: GameEntry;
  analysis: GameAnalysis;
  config: IniConfig;
  caps: PackageCapabilities;
  gpuTier: GpuTier;
  selectedProxy: string;
  allowBackupForeign: boolean;
  busy: boolean;
  onSelectProxy: (name: string) => void;
  onToggleAllowBackup: (val: boolean) => void;
  onSwitchNextProxy: () => void;
  onChangeConfig: (next: IniConfig) => void;
  onChangeExe: (exePath: string) => void;
  onOpenFolder: () => void;
  onInspectLog: () => void;
  onRemoveManualGame: () => void;
}

export function AdvancedPanel({
  t,
  game,
  analysis,
  config,
  caps,
  gpuTier,
  selectedProxy,
  allowBackupForeign,
  busy,
  onSelectProxy,
  onToggleAllowBackup,
  onSwitchNextProxy,
  onChangeConfig,
  onChangeExe,
  onOpenFolder,
  onInspectLog,
  onRemoveManualGame,
}: AdvancedPanelProps) {
  const [open, setOpen] = useState(false);

  const isXess = config.engine.toUpperCase() === "XESS";
  const isRtx40Or50 = gpuTier === "rtx40Ada" || gpuTier === "rtx50Blackwell";
  const srAllowed = caps.hasSr && !isRtx40Or50;
  const rrAllowed = caps.hasRr && !isRtx40Or50;
  const activeCandidate = analysis.recommendation.candidates.find(
    (c) => c.name === selectedProxy
  );
  const isConflictSelected = activeCandidate?.role.kind === "foreignConflict";

  const update = (patch: Partial<IniConfig>) => {
    const next = { ...config, ...patch };
    if (next.engine.toUpperCase() === "XESS" && next.maxGeneratedFrames > 3) {
      next.maxGeneratedFrames = 3;
    }
    onChangeConfig(next);
  };

  return (
    <section className="rounded-xl bg-[#1a1a1c] border border-white/[0.08]">
      <button
        type="button"
        aria-expanded={open}
        onClick={() => setOpen((v) => !v)}
        className="w-full px-5 py-3.5 flex items-center justify-between text-[14px] font-medium text-[#a1a1a6] hover:text-[#ededed] transition-colors cursor-pointer"
      >
        <span>{t.advancedSectionToggle}</span>
        {open ? (
          <ChevronUp className="w-4 h-4" strokeWidth={1.6} />
        ) : (
          <ChevronDown className="w-4 h-4" strokeWidth={1.6} />
        )}
      </button>

      {open && (
        <div className="px-5 pb-5 pt-2 border-t border-white/[0.08] space-y-6">
          {/* Quick tools row */}
          <div className="flex items-center gap-2 flex-wrap">
            {analysis.installed && (
              <button
                type="button"
                onClick={onInspectLog}
                className="h-9 px-3.5 rounded-lg bg-[#222225] hover:bg-[#2a2a2e] border border-white/[0.1] text-[13px] font-medium text-[#ededed] flex items-center gap-2 cursor-pointer"
              >
                <FileSearch className="w-4 h-4 text-[#a1a1a6]" strokeWidth={1.6} />
                <span>{t.checkLogAction}</span>
              </button>
            )}
            <button
              type="button"
              onClick={onOpenFolder}
              className="h-9 px-3.5 rounded-lg bg-[#222225] hover:bg-[#2a2a2e] border border-white/[0.08] text-[13px] font-medium text-[#ededed] flex items-center gap-2 cursor-pointer"
            >
              <FolderOpen className="w-4 h-4 text-[#a1a1a6]" strokeWidth={1.6} />
              <span>{t.openFolder}</span>
            </button>
            {analysis.installed && (
              <button
                type="button"
                disabled={busy}
                onClick={onSwitchNextProxy}
                className="h-9 px-3.5 rounded-lg bg-[#222225] hover:bg-[#2a2a2e] border border-white/[0.08] text-[13px] font-medium text-[#ededed] flex items-center gap-2 disabled:opacity-50 cursor-pointer"
              >
                <RefreshCw className="w-4 h-4 text-[#a1a1a6]" strokeWidth={1.6} />
                <span>{t.switchNextProxy}</span>
              </button>
            )}
            {game.source === "manual" && (
              <button
                type="button"
                disabled={busy}
                onClick={onRemoveManualGame}
                className="h-9 px-3.5 rounded-lg hover:bg-[#e5484d]/15 disabled:opacity-45 border border-[#e5484d]/30 text-[13px] font-medium text-[#f29ca0] flex items-center gap-2 cursor-pointer"
              >
                <Trash2 className="w-4 h-4" strokeWidth={1.6} />
                <span>{t.removeGame}</span>
              </button>
            )}
          </div>

          {/* Proxy selector */}
          <div className="space-y-3">
            <div className="flex items-center justify-between gap-2 flex-wrap">
              <div>
                <div className="text-[14px] font-medium text-[#ededed]">
                  {t.proxySectionTitle}
                </div>
                <div className="text-[13px] text-[#a1a1a6]">
                  {t.proxyReasons[analysis.recommendation.reasonCode] ??
                    analysis.recommendation.reasonCode}
                </div>
              </div>
              <bdi
                dir="ltr"
                className="font-mono-data text-[13px] px-2.5 py-1 rounded-md bg-[#141415] border border-white/[0.1] text-[#ededed]"
              >
                {selectedProxy || "—"}
              </bdi>
            </div>

            <div className="grid grid-cols-2 sm:grid-cols-3 gap-2">
              {analysis.recommendation.candidates.map((c) => {
                const selected = c.name === selectedProxy;
                const disabled = !c.availableInPackage || c.excludedForVulkan;
                const conflict = c.role.kind === "foreignConflict";
                return (
                  <button
                    key={c.name}
                    type="button"
                    disabled={disabled}
                    onClick={() => onSelectProxy(c.name)}
                    className={`text-start px-3 py-2.5 rounded-lg border transition-colors cursor-pointer disabled:opacity-40 disabled:cursor-not-allowed ${
                      selected
                        ? "bg-[#222225] border-[#76b900]"
                        : "bg-[#141415] border-white/[0.08] hover:border-white/[0.16]"
                    }`}
                  >
                    <div className="flex items-center justify-between gap-2">
                      <bdi
                        dir="ltr"
                        className="font-mono-data text-[13px] font-medium text-[#ededed]"
                      >
                        {c.name}
                      </bdi>
                      {selected && (
                        <Check
                          className="w-3.5 h-3.5 text-[#76b900]"
                          strokeWidth={2}
                        />
                      )}
                    </div>
                    <div
                      className={`mt-1 text-[12px] ${
                        conflict
                          ? "text-[#f29ca0]"
                          : c.role.kind === "installedCurrent"
                            ? "text-[#4cc38a]"
                            : "text-[#7e7e85]"
                      }`}
                    >
                      {c.excludedForVulkan
                        ? t.proxyVulkanSkip
                        : c.role.kind === "foreignConflict"
                          ? `${t.proxyConflict} ${c.role.label || "DLL"}`
                          : c.role.kind === "installedCurrent"
                            ? t.proxyActive
                            : c.imported
                              ? t.proxyImported
                              : t.proxyAvailable}
                    </div>
                  </button>
                );
              })}
            </div>

            {isConflictSelected && (
              <label className="flex items-center gap-2.5 p-3 rounded-lg bg-[#e2a03f]/10 border border-[#e2a03f]/35 text-[13px] text-[#f5c77a] cursor-pointer">
                <input
                  type="checkbox"
                  checked={allowBackupForeign}
                  onChange={(e) => onToggleAllowBackup(e.target.checked)}
                  className="accent-[#e2a03f]"
                />
                <span>{t.allowBackupForeign}</span>
              </label>
            )}
          </div>

          {/* Fine-tuning options */}
          <div className="grid grid-cols-1 sm:grid-cols-2 gap-4 pt-4 border-t border-white/[0.08]">
            {!isXess ? (
              <>
                <div className="space-y-1.5">
                  <label className="block text-[13px] text-[#a1a1a6]">
                    {t.dlssTierLabel}
                  </label>
                  <select
                    value={config.dlssgOptimized}
                    onChange={(e) =>
                      update({ dlssgOptimized: Number(e.target.value) })
                    }
                    className="w-full h-9 px-3 rounded-lg bg-[#141415] border border-white/[0.08] text-[13px] text-[#ededed]"
                  >
                    <option value={0}>{t.dlssTier0}</option>
                    <option value={1}>{t.dlssTier1}</option>
                    <option value={2}>{t.dlssTier2}</option>
                    <option value={3}>{t.dlssTier3}</option>
                  </select>
                </div>

                <div className="space-y-1.5">
                  <label className="block text-[13px] text-[#a1a1a6]">
                    {t.presetLabel}
                  </label>
                  <select
                    value={config.dlssgPreset}
                    onChange={(e) => update({ dlssgPreset: e.target.value })}
                    className="w-full h-9 px-3 rounded-lg bg-[#141415] border border-white/[0.08] text-[13px] text-[#ededed]"
                  >
                    <option value="A">{t.presetA}</option>
                    <option value="B">{t.presetB}</option>
                    <option value="C">{t.presetC}</option>
                  </select>
                </div>
              </>
            ) : (
              <div className="space-y-1.5">
                <label className="block text-[13px] text-[#a1a1a6]">
                  {t.flowResLabel}
                </label>
                <select
                  value={config.xefgFlowResolution}
                  onChange={(e) =>
                    update({ xefgFlowResolution: e.target.value })
                  }
                  className="w-full h-9 px-3 rounded-lg bg-[#141415] border border-white/[0.08] text-[13px] text-[#ededed]"
                >
                  <option value="Coarse">Coarse</option>
                  <option value="Middle">Middle</option>
                  <option value="Fine">Fine</option>
                  <option value="CoarseAt4K">CoarseAt4K</option>
                </select>
              </div>
            )}

            <div className="space-y-1.5">
              <label className="block text-[13px] text-[#a1a1a6]">
                {t.srLabel}
              </label>
              <select
                disabled={!srAllowed}
                value={srAllowed ? config.srMode : "Off"}
                onChange={(e) => update({ srMode: e.target.value })}
                className="w-full h-9 px-3 rounded-lg bg-[#141415] border border-white/[0.08] text-[13px] text-[#ededed] disabled:opacity-45"
              >
                <option value="Off">
                  {srAllowed ? "Off" : t.packMissingSr}
                </option>
                <option value="Auto-PERF">Auto-PERF</option>
                <option value="Auto-INT8">Auto-INT8</option>
              </select>
            </div>

            <div className="space-y-1.5">
              <label className="block text-[13px] text-[#a1a1a6]">
                {t.rrLabel}
              </label>
              <select
                disabled={!rrAllowed}
                value={rrAllowed ? config.rrMode : "Off"}
                onChange={(e) => update({ rrMode: e.target.value })}
                className="w-full h-9 px-3 rounded-lg bg-[#141415] border border-white/[0.08] text-[13px] text-[#ededed] disabled:opacity-45"
              >
                <option value="Off">
                  {rrAllowed ? "Off" : t.packMissingRr}
                </option>
                <option value="Performance">Performance</option>
                <option value="Mixed">Mixed</option>
              </select>
            </div>

            <div className="space-y-1.5">
              <label className="block text-[13px] text-[#a1a1a6]">
                {t.logLevelLabel}
              </label>
              <select
                value={config.loggingLevel}
                onChange={(e) =>
                  update({ loggingLevel: Number(e.target.value) })
                }
                className="w-full h-9 px-3 rounded-lg bg-[#141415] border border-white/[0.08] text-[13px] text-[#ededed]"
              >
                <option value={0}>{t.logLevel0}</option>
                <option value={1}>{t.logLevel1}</option>
                <option value={2}>{t.logLevel2}</option>
                <option value={3}>{t.logLevel3}</option>
              </select>
            </div>

            <div className="space-y-1.5">
              <label className="block text-[13px] text-[#a1a1a6]">
                {t.toggleKeyLabel}
              </label>
              <select
                value={config.toggleOfficialKey ?? ""}
                onChange={(e) =>
                  update({
                    toggleOfficialKey: e.target.value ? e.target.value : null,
                  })
                }
                className="w-full h-9 px-3 rounded-lg bg-[#141415] border border-white/[0.08] text-[13px] text-[#ededed]"
              >
                <option value="">Off</option>
                <option value="F8">F8</option>
                <option value="F9">F9</option>
                <option value="F10">F10</option>
                <option value="Insert">Insert</option>
              </select>
            </div>

            <div className="space-y-1.5">
              <label className="block text-[13px] text-[#a1a1a6]">
                {t.spoofArchModeLabel}
              </label>
              <select
                value={config.spoofArchToGame}
                onChange={(e) => update({ spoofArchToGame: e.target.value })}
                className="w-full h-9 px-3 rounded-lg bg-[#141415] border border-white/[0.08] text-[13px] text-[#ededed]"
              >
                <option value="Auto">{t.spoofArchAuto}</option>
                <option value="1">{t.spoofArchForceOn}</option>
                <option value="0">{t.spoofArchForceOff}</option>
              </select>
            </div>

            <div className="space-y-1.5">
              <label className="block text-[13px] text-[#a1a1a6]">
                {t.spoofArchValueLabel}
              </label>
              <select
                value={config.spoofArchValue}
                disabled={busy || config.spoofArchToGame === "0"}
                onChange={(e) => update({ spoofArchValue: e.target.value })}
                className="w-full h-9 px-3 rounded-lg bg-[#141415] border border-white/[0.08] text-[13px] text-[#ededed] disabled:opacity-45"
              >
                <option value="Auto">{t.spoofArchValueAuto}</option>
                <option value="Ada">{t.spoofArchValueAda}</option>
                <option value="Blackwell">{t.spoofArchValueBlackwell}</option>
              </select>
            </div>
          </div>

          {/* Debug HUD toggle */}
          <label className="flex items-center gap-2.5 text-[14px] text-[#ededed] cursor-pointer">
            <input
              type="checkbox"
              checked={config.debugHud}
              onChange={(e) => update({ debugHud: e.target.checked })}
              className="accent-[#76b900] w-4 h-4"
            />
            <span>{t.debugHudLabel}</span>
          </label>

          {/* Detected EXE & optional switcher */}
          <div className="pt-4 border-t border-white/[0.08] space-y-2">
            <div className="flex items-center justify-between gap-2 flex-wrap">
              <span className="text-[13px] text-[#a1a1a6]">{t.exeLabel}</span>
              {game.candidateExes.length > 1 && (
                <select
                  value={game.exePath}
                  onChange={(e) => onChangeExe(e.target.value)}
                  aria-label={t.changeExe}
                  className="h-8 px-2.5 rounded-lg bg-[#141415] border border-white/[0.08] text-[13px] text-[#ededed] max-w-[240px]"
                >
                  {game.candidateExes.map((p) => {
                    const name = p.split(/[\\/]/).pop() ?? p;
                    return (
                      <option key={p} value={p}>
                        {name}
                      </option>
                    );
                  })}
                </select>
              )}
            </div>
            <div className="font-mono-data text-[12px] text-[#7e7e85] break-all">
              {analysis.exePath}
            </div>
          </div>
        </div>
      )}
    </section>
  );
}
