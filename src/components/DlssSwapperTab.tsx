import { useEffect, useState } from "react";
import { RefreshCw } from "lucide-react";
import type { Dictionary } from "../i18n";
import type {
  DlssManifestSummary,
  DlssPresetOverride,
  DlssPresetStatus,
  DownloadProgressEvent,
  GameSwappableDll,
  ManifestDllRecord,
  SwappableDllKind,
} from "../types";
import { DownloadProgressBar } from "./DownloadProgressBar";

interface DlssSwapperTabProps {
  t: Dictionary;
  gameRoot?: string;
  dlls: GameSwappableDll[];
  manifest: DlssManifestSummary | null;
  loadingManifest: boolean;
  busyDllOp: {
    kind: SwappableDllKind;
    path: string;
    op: "swap" | "restore";
  } | null;
  downloadsByTask: Record<string, DownloadProgressEvent>;
  dlssPreset: DlssPresetStatus | null;
  savingPreset: boolean;
  onRefreshManifest: () => void;
  onSwap: (targetPath: string, record: ManifestDllRecord) => void;
  onRestore: (kind: SwappableDllKind, targetPath: string) => void;
  onChangeDlssPreset: (preset: DlssPresetOverride) => void;
}

function recordsForKind(
  manifest: DlssManifestSummary | null,
  kind: SwappableDllKind
): ManifestDllRecord[] {
  if (!manifest) return [];
  switch (kind) {
    case "dlss":
      return manifest.dlss;
    case "dlssG":
      return manifest.dlssG;
    case "dlssD":
      return manifest.dlssD;
    case "xess":
      return manifest.xess;
    case "fsr31Dx12":
      return manifest.fsr31Dx12;
  }
}

function formatRelativeDllPath(dllPath: string, gameRoot?: string): string {
  const normDll = dllPath.replace(/\//g, "\\");
  if (gameRoot) {
    const normRoot = gameRoot.replace(/\//g, "\\").replace(/\\+$/, "");
    if (normDll.toLowerCase().startsWith(normRoot.toLowerCase() + "\\")) {
      return normDll.slice(normRoot.length + 1);
    }
  }
  const parts = normDll.split("\\").filter(Boolean);
  return parts.length > 3 ? parts.slice(-3).join("\\") : normDll;
}

export function DlssSwapperTab({
  t,
  gameRoot,
  dlls,
  manifest,
  loadingManifest,
  busyDllOp,
  downloadsByTask,
  dlssPreset,
  savingPreset,
  onRefreshManifest,
  onSwap,
  onRestore,
  onChangeDlssPreset,
}: DlssSwapperTabProps) {
  const [selectedByPath, setSelectedByPath] = useState<Record<string, string>>(
    {}
  );

  // Auto-select latest official version for each detected DLL copy (and re-validate on manifest refresh)
  useEffect(() => {
    if (!manifest) return;
    setSelectedByPath((prev) => {
      const next = { ...prev };
      for (const dll of dlls) {
        const list = recordsForKind(manifest, dll.kind).slice(0, 40);
        if (list.length === 0) continue;
        const current = next[dll.path];
        const stillValid =
          current &&
          list.some((r) => `${r.version}::${r.md5Hash}` === current);
        if (!stillValid) {
          next[dll.path] = `${list[0].version}::${list[0].md5Hash}`;
        }
      }
      return next;
    });
  }, [manifest, dlls]);

  const kindCounts = dlls.reduce<Record<string, number>>((acc, d) => {
    acc[d.kind] = (acc[d.kind] ?? 0) + 1;
    return acc;
  }, {});

  return (
    <div className="space-y-6">
      {/* Header row */}
      <div className="flex items-start justify-between gap-4 flex-wrap">
        <div className="space-y-1.5 max-w-2xl">
          <h2 className="text-[18px] font-medium text-[#ededed]">
            {t.swapperTitle}
          </h2>
          <p className="text-[14px] text-[#a1a1a6] leading-[1.65]">
            {t.swapperSubtitle}
          </p>
          <p className="text-[13px] text-[#7e7e85] leading-[1.65]">
            {t.swapperBenefitNote}
          </p>
        </div>

        <button
          type="button"
          disabled={loadingManifest}
          onClick={onRefreshManifest}
          className="h-9 px-3.5 rounded-lg bg-[#1a1a1c] hover:bg-[#222225] border border-white/[0.1] text-[13px] font-medium text-[#ededed] flex items-center gap-2 transition-colors cursor-pointer disabled:opacity-50 shrink-0"
        >
          <RefreshCw
            className={`w-3.5 h-3.5 text-[#a1a1a6] ${
              loadingManifest ? "animate-spin" : ""
            }`}
            strokeWidth={1.6}
          />
          <span>{t.swapperRefreshList}</span>
        </button>
      </div>

      {/* DLSS 4 NVIDIA Driver Model Preset Override (shown on NVIDIA GPUs) */}
      {dlssPreset?.supported && (
        <section className="rounded-xl bg-[#1a1a1c] border border-white/[0.08] p-4 space-y-3">
          <div className="space-y-0.5">
            <div className="text-[14px] font-medium text-[#ededed]">
              {t.dlss4PresetTitle}
            </div>
            <p className="text-[13px] text-[#a1a1a6]">
              {t.dlss4PresetSubtitle}
            </p>
          </div>
          <div className="flex items-center gap-2 flex-wrap">
            {(
              [
                ["default", t.dlss4PresetDefault],
                ["latest", t.dlss4PresetLatest],
                ["presetK", t.dlss4PresetK],
                ["presetJ", t.dlss4PresetJ],
                ["presetE", t.dlss4PresetE],
              ] as const
            ).map(([value, label]) => {
              const active = dlssPreset.preset === value;
              return (
                <button
                  key={value}
                  type="button"
                  disabled={savingPreset}
                  onClick={() => onChangeDlssPreset(value)}
                  className={`h-8 px-3 rounded-lg border text-[13px] transition-colors cursor-pointer disabled:opacity-50 ${
                    active
                      ? "bg-[#2a2a2e] border-white/[0.18] text-[#ededed] font-medium"
                      : "bg-[#141415] border-white/[0.08] text-[#a1a1a6] hover:text-[#ededed] hover:border-white/[0.18]"
                  }`}
                >
                  {label}
                </button>
              );
            })}
          </div>
        </section>
      )}

      {loadingManifest && !manifest ? (
        <div className="py-12 text-[14px] text-[#a1a1a6]">
          {t.swapperLoadingManifest}...
        </div>
      ) : dlls.length === 0 ? (
        <div className="py-12 border-t border-white/[0.08] text-[14px] text-[#a1a1a6]">
          {t.swapperNoDllsFound}
        </div>
      ) : (
        /* Clean hairline-separated list (no uniform boxed grid) */
        <div className="divide-y divide-white/[0.08] border-y border-white/[0.08]">
          {dlls.map((dll) => {
            const options = recordsForKind(manifest, dll.kind);
            const selectedKey = selectedByPath[dll.path] ?? "";
            const chosenRecord =
              options.find((r) => `${r.version}::${r.md5Hash}` === selectedKey) ??
              options[0];
            const anyBusy = busyDllOp !== null;
            const isSwappingThis =
              busyDllOp?.path === dll.path && busyDllOp.op === "swap";
            const isRestoringThis =
              busyDllOp?.path === dll.path && busyDllOp.op === "restore";
            const isSameAsCurrent =
              chosenRecord &&
              dll.md5Hash &&
              chosenRecord.md5Hash.toUpperCase() === dll.md5Hash.toUpperCase();
            const rowProgress = isSwappingThis
              ? downloadsByTask[`dlssSwap:${dll.kind}`] ?? null
              : null;
            const hasMultipleOfKind = (kindCounts[dll.kind] ?? 0) > 1;

            return (
              <div key={dll.path} className="py-5 space-y-3">
                <div className="flex flex-col md:flex-row md:items-center justify-between gap-4">
                <div className="space-y-1 min-w-0">
                  <div className="flex items-center gap-2.5 flex-wrap">
                    <span className="text-[15px] font-medium text-[#ededed]">
                      {t.swapperKindLabels[dll.kind] ?? dll.filename}
                    </span>
                    <bdi
                      dir="ltr"
                      className="font-mono-data text-[12px] text-[#7e7e85]"
                    >
                      {hasMultipleOfKind
                        ? formatRelativeDllPath(dll.path, gameRoot)
                        : dll.filename}
                    </bdi>
                  </div>

                  <div className="flex items-center gap-3 text-[13px] text-[#a1a1a6] flex-wrap">
                    <span>
                      {t.swapperCurrentVer}:{" "}
                      <bdi
                        dir="ltr"
                        className="font-mono-data text-[#ededed]"
                      >
                        {dll.currentVersion ?? "—"}
                      </bdi>
                    </span>
                    {dll.hasBackup && (
                      <>
                        <span className="text-white/15">•</span>
                        <span>
                          {t.swapperOriginalVer}:{" "}
                          <bdi
                            dir="ltr"
                            className="font-mono-data text-[#a1a1a6]"
                          >
                            {dll.originalVersion ?? t.swapperOriginalVer}
                          </bdi>
                        </span>
                      </>
                    )}
                  </div>
                </div>

                {/* Version dropdown + Swap / Restore actions */}
                <div className="flex items-center gap-2.5 flex-wrap shrink-0">
                  <select
                    aria-label={t.swapperChooseVer}
                    value={selectedKey}
                    disabled={options.length === 0 || anyBusy}
                    onChange={(e) =>
                      setSelectedByPath((prev) => ({
                        ...prev,
                        [dll.path]: e.target.value,
                      }))
                    }
                    className="h-9 px-3 rounded-lg bg-[#1a1a1c] border border-white/[0.1] text-[13px] font-mono-data text-[#ededed] min-w-[185px] disabled:opacity-45"
                  >
                    {options.length === 0 ? (
                      <option value="">—</option>
                    ) : (
                      options.slice(0, 40).map((r) => (
                        <option
                          key={`${r.version}::${r.md5Hash}`}
                          value={`${r.version}::${r.md5Hash}`}
                        >
                          v{r.version}
                          {r.isCached ? ` (${t.swapperCached})` : ""}
                        </option>
                      ))
                    )}
                  </select>

                  <button
                    type="button"
                    disabled={
                      !chosenRecord || anyBusy || Boolean(isSameAsCurrent)
                    }
                    onClick={() =>
                      chosenRecord && onSwap(dll.path, chosenRecord)
                    }
                    className="h-9 px-4 rounded-lg bg-[#ededed] hover:bg-white disabled:opacity-40 text-[#141415] text-[13px] font-medium transition-colors cursor-pointer"
                  >
                    {isSwappingThis ? t.swapperSwapping : t.swapperApply}
                  </button>

                  {dll.hasBackup && (
                    <button
                      type="button"
                      disabled={anyBusy}
                      onClick={() => onRestore(dll.kind, dll.path)}
                      className="h-9 px-3.5 rounded-lg bg-transparent hover:bg-white/[0.06] disabled:opacity-40 border border-white/[0.12] text-[13px] font-medium text-[#ededed] transition-colors cursor-pointer"
                    >
                      {isRestoringThis ? t.swapperRestoring : t.swapperRestore}
                    </button>
                  )}
                </div>
                </div>

                {rowProgress && (
                  <DownloadProgressBar t={t} progress={rowProgress} compact />
                )}
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
}
