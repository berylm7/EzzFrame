import type { Dictionary } from "../i18n";
import type {
  DownloadProgressEvent,
  GpuFamily,
  OptiScalerConfig,
  OptiScalerGameStatus,
} from "../types";
import { DownloadProgressBar } from "./DownloadProgressBar";

interface OptiScalerTabProps {
  t: Dictionary;
  gpuFamily: GpuFamily;
  status: OptiScalerGameStatus | null;
  config: OptiScalerConfig;
  busy: string | null;
  downloadProgress: DownloadProgressEvent | null;
  onChangeConfig: (next: OptiScalerConfig) => void;
  onInstall: () => void;
  onUninstall: () => void;
  onOpenFolder: () => void;
}

export function OptiScalerTab({
  t,
  gpuFamily,
  status,
  config,
  busy,
  downloadProgress,
  onChangeConfig,
  onInstall,
  onUninstall,
  onOpenFolder,
}: OptiScalerTabProps) {
  const isLegacyOrGtx =
    gpuFamily === "nvidiaGtx16" ||
    gpuFamily === "nvidiaGtx" ||
    gpuFamily === "amdRdna1" ||
    gpuFamily === "amdOther";

  const gpuNote =
    gpuFamily === "amdRdna4"
      ? t.optiGpuNoteRdna4
      : gpuFamily === "amdRdna3" || gpuFamily === "amdRdna2"
        ? t.optiGpuNoteRdna23
        : gpuFamily === "amdRdna1"
          ? t.optiGpuNoteRdna1
          : gpuFamily === "nvidiaGtx16"
            ? t.optiGpuNoteGtx16
            : gpuFamily === "nvidiaGtx"
              ? t.optiGpuNoteGtxLegacy
              : gpuFamily === "nvidiaRtx"
                ? t.optiGpuNoteRtx
                : t.optiGpuNoteLegacy;

  const upscalerOptions = isLegacyOrGtx
    ? ([
        ["fsr31", t.optiFsr31RecTitle, t.optiFsr31Desc],
        ["xess", t.optiXessTitle, t.optiXessDesc],
        ["fsr4", t.optiFsr4ExperimentalTitle, t.optiFsr4Desc],
      ] as const)
    : ([
        ["fsr4", t.optiFsr4Title, t.optiFsr4Desc],
        ["fsr31", t.optiFsr31Title, t.optiFsr31Desc],
        ["xess", t.optiXessTitle, t.optiXessDesc],
      ] as const);

  const isInstalled = Boolean(status?.installed);
  const proxies = status?.availableProxies ?? [
    "dxgi.dll",
    "winmm.dll",
    "version.dll",
    "dbghelp.dll",
    "d3d12.dll",
  ];

  return (
    <div className="grid grid-cols-1 lg:grid-cols-[1fr_290px] gap-8 items-start">
      {/* Main Configuration Column */}
      <div className="space-y-7 min-w-0">
        {/* GPU-specific compatibility note & quick usage guide */}
        <div className="space-y-3 pb-4 border-b border-white/[0.08]">
          <p className="text-[14px] text-[#a1a1a6] leading-[1.7]">{gpuNote}</p>
          {isLegacyOrGtx && (
            <div className="rounded-lg bg-[#1a1a1c] border border-white/[0.08] px-4 py-3 space-y-1">
              <div className="text-[13px] font-medium text-[#ededed]">
                {t.optiGtxGuideTitle}
              </div>
              <p className="text-[13px] text-[#a1a1a6] leading-[1.65]">
                {t.optiGtxGuideSteps}
              </p>
            </div>
          )}
        </div>

        {/* Upscaler radio list (flat hairline rows) */}
        <section className="space-y-3">
          <h2 className="text-[15px] font-medium text-[#ededed]">
            {t.optiUpscalerTitle}
          </h2>
          <div className="divide-y divide-white/[0.08] border-y border-white/[0.08]">
            {upscalerOptions.map(([key, title, desc]) => {
              const selected = config.upscaler === key;
              return (
                <button
                  key={key}
                  type="button"
                  onClick={() => onChangeConfig({ ...config, upscaler: key })}
                  className="w-full py-3.5 text-start flex items-center justify-between gap-4 cursor-pointer group"
                >
                  <div className="space-y-0.5 min-w-0">
                    <div
                      className={`text-[15px] font-medium transition-colors ${
                        selected
                          ? "text-[#ededed]"
                          : "text-[#ededed]/80 group-hover:text-[#ededed]"
                      }`}
                    >
                      {title}
                    </div>
                    <div className="text-[13px] text-[#a1a1a6]">{desc}</div>
                  </div>
                  <span
                    className={`w-4 h-4 rounded-full border shrink-0 flex items-center justify-center ${
                      selected ? "border-[#76b900]" : "border-white/25"
                    }`}
                  >
                    {selected && (
                      <span className="w-2 h-2 rounded-full bg-[#76b900]" />
                    )}
                  </span>
                </button>
              );
            })}
          </div>
        </section>

        {/* FSR 4 INT8 Mode (visible when FSR 4 selected) */}
        {config.upscaler === "fsr4" && (
          <section className="space-y-2.5">
            <div className="text-[14px] font-medium text-[#ededed]">
              {t.optiInt8Title}
            </div>
            <div className="flex items-center gap-2 flex-wrap">
              {(
                [
                  ["auto", t.optiInt8Auto],
                  ["forceLite", t.optiInt8Lite],
                  ["forceFull", t.optiInt8Full],
                ] as const
              ).map(([val, label]) => {
                const active = config.fsr4Int8Mode === val;
                return (
                  <button
                    key={val}
                    type="button"
                    onClick={() =>
                      onChangeConfig({ ...config, fsr4Int8Mode: val })
                    }
                    className={`h-9 px-3.5 rounded-lg border text-[13px] transition-colors cursor-pointer ${
                      active
                        ? "bg-[#2a2a2e] border-white/[0.18] text-[#ededed] font-medium"
                        : "bg-[#1a1a1c] border-white/[0.08] text-[#a1a1a6] hover:text-[#ededed]"
                    }`}
                  >
                    {label}
                  </button>
                );
              })}
            </div>
          </section>
        )}

        {/* Frame Generation Mode */}
        <section className="space-y-2.5">
          <div className="text-[14px] font-medium text-[#ededed]">
            {t.optiFgTitle}
          </div>
          <div className="flex items-center gap-2 flex-wrap">
            {(
              [
                ["fsrfg", t.optiFgFsr],
                ["nukems", t.optiFgNukem],
                ["off", t.optiFgOff],
              ] as const
            ).map(([val, label]) => {
              const active = config.frameGen === val;
              return (
                <button
                  key={val}
                  type="button"
                  onClick={() => onChangeConfig({ ...config, frameGen: val })}
                  className={`h-9 px-3.5 rounded-lg border text-[13px] transition-colors cursor-pointer ${
                    active
                      ? "bg-[#76b900] border-[#76b900] text-[#0c1106] font-semibold"
                      : "bg-[#1a1a1c] border-white/[0.08] text-[#a1a1a6] hover:text-[#ededed]"
                  }`}
                >
                  {label}
                </button>
              );
            })}
          </div>
        </section>

        {/* Clean toggles & Proxy selector */}
        <section className="space-y-3.5 pt-2 border-t border-white/[0.08]">
          <label className="flex items-center gap-2.5 text-[14px] text-[#ededed] cursor-pointer">
            <input
              type="checkbox"
              checked={config.spoofDxgi}
              onChange={(e) =>
                onChangeConfig({ ...config, spoofDxgi: e.target.checked })
              }
              className="accent-[#76b900] w-4 h-4 shrink-0"
            />
            <span>{t.optiSpoofLabel}</span>
          </label>

          <label className="flex items-center gap-2.5 text-[14px] text-[#ededed] cursor-pointer">
            <input
              type="checkbox"
              checked={config.watermark}
              onChange={(e) =>
                onChangeConfig({ ...config, watermark: e.target.checked })
              }
              className="accent-[#76b900] w-4 h-4 shrink-0"
            />
            <span>{t.optiWatermarkLabel}</span>
          </label>

          <div className="flex items-center justify-between gap-4 pt-2 flex-wrap">
            <label className="text-[13px] text-[#a1a1a6]">
              {t.optiProxyLabel}
            </label>
            <select
              value={config.proxyName}
              onChange={(e) =>
                onChangeConfig({ ...config, proxyName: e.target.value })
              }
              className="h-9 px-3 rounded-lg bg-[#1a1a1c] border border-white/[0.1] text-[13px] font-mono-data text-[#ededed] min-w-[160px]"
            >
              {proxies.map((p) => (
                <option key={p} value={p}>
                  {p}
                </option>
              ))}
            </select>
          </div>
        </section>

        <p className="text-[12px] text-[#7e7e85] pt-2 border-t border-white/[0.08]">
          {t.optiCredit}
        </p>
      </div>

      {/* Side Action & Summary Rail */}
      <aside className="rounded-xl bg-[#1a1a1c] border border-white/[0.08] p-5 space-y-5 lg:sticky lg:top-6">
        <div className="space-y-2.5">
          <button
            type="button"
            disabled={busy !== null || !status}
            onClick={onInstall}
            className="w-full h-11 rounded-xl bg-[#76b900] hover:bg-[#85cf00] disabled:opacity-45 text-[#0c1106] font-semibold text-[15px] transition-colors cursor-pointer"
          >
            {busy === "optiInstall"
              ? t.optiInstalling
              : isInstalled
                ? t.applyConfigAction
                : t.optiInstallAction}
          </button>

          {busy === "optiInstall" && downloadProgress && (
            <DownloadProgressBar t={t} progress={downloadProgress} compact />
          )}

          {isInstalled && (
            <button
              type="button"
              disabled={busy !== null}
              onClick={onUninstall}
              className="w-full h-10 rounded-xl bg-transparent hover:bg-[#e5484d]/12 disabled:opacity-45 border border-[#e5484d]/35 text-[14px] font-medium text-[#f29ca0] transition-colors cursor-pointer"
            >
              {busy === "optiUninstall" ? t.uninstalling : t.uninstallAction}
            </button>
          )}

          <button
            type="button"
            onClick={onOpenFolder}
            className="w-full h-9 rounded-lg bg-[#222225] hover:bg-[#2a2a2e] border border-white/[0.08] text-[13px] font-medium text-[#ededed] transition-colors cursor-pointer"
          >
            {t.openFolder}
          </button>
        </div>

        <div className="pt-4 border-t border-white/[0.08] space-y-3 text-[13px]">
          <div className="flex items-center justify-between gap-2">
            <span className="text-[#7e7e85]">{t.summaryProxy}</span>
            <bdi dir="ltr" className="font-mono-data text-[#ededed]">
              {config.proxyName}
            </bdi>
          </div>
          <div className="flex items-center justify-between gap-2">
            <span className="text-[#7e7e85]">OptiScaler</span>
            <bdi dir="ltr" className="font-mono-data text-[#ededed]">
              {status?.installedVersion
                ? `v${status.installedVersion}`
                : status?.engineVersion
                  ? `v${status.engineVersion}`
                  : "Auto"}
            </bdi>
          </div>
          <div className="flex items-center justify-between gap-2">
            <span className="text-[#7e7e85]">Upscaler</span>
            <bdi dir="ltr" className="font-mono-data text-[#a1a1a6]">
              {config.upscaler.toUpperCase()}
            </bdi>
          </div>
        </div>
      </aside>
    </div>
  );
}
