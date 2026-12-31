import type { Dictionary } from "../i18n";
import type { DownloadProgressEvent } from "../types";

function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 KB";
  const kb = bytes / 1024;
  if (kb < 1024) return `${kb.toFixed(kb < 100 ? 1 : 0)} KB`;
  const mb = kb / 1024;
  if (mb < 1024) return `${mb.toFixed(1)} MB`;
  return `${(mb / 1024).toFixed(2)} GB`;
}

function formatSpeed(bps: number): string {
  if (!Number.isFinite(bps) || bps <= 0) return "";
  const kbps = bps / 1024;
  if (kbps < 1024) return `${kbps.toFixed(0)} KB/s`;
  return `${(kbps / 1024).toFixed(2)} MB/s`;
}

interface DownloadProgressBarProps {
  t: Dictionary;
  progress: DownloadProgressEvent;
  compact?: boolean;
}

export function DownloadProgressBar({
  t,
  progress,
  compact = false,
}: DownloadProgressBarProps) {
  const stageText =
    progress.stage === "connecting"
      ? t.dlStageConnecting
      : progress.stage === "retrying"
        ? `${t.dlStageRetrying} (${progress.attempt}/${progress.maxAttempts})`
        : progress.stage === "verifying"
          ? t.dlStageVerifying
          : progress.stage === "extracting"
            ? t.dlStageExtracting
            : t.dlStageDownloading;

  const hasPercent =
    progress.stage === "downloading" &&
    progress.percent !== null &&
    Number.isFinite(progress.percent);
  const clampedPercent = hasPercent
    ? Math.max(0, Math.min(100, progress.percent!))
    : progress.stage === "verifying" || progress.stage === "extracting"
      ? 100
      : null;

  const speedText =
    progress.stage === "downloading" ? formatSpeed(progress.speedBps) : "";

  const sizeText =
    progress.stage === "downloading" && progress.downloadedBytes > 0
      ? progress.totalBytes && progress.totalBytes > 0
        ? `${formatBytes(progress.downloadedBytes)} / ${formatBytes(progress.totalBytes)}`
        : formatBytes(progress.downloadedBytes)
      : "";

  return (
    <div
      className={`rounded-lg bg-[#141415] border border-white/[0.08] ${
        compact ? "px-3 py-2 space-y-1.5" : "p-3 space-y-2"
      }`}
    >
      <div className="flex items-center justify-between gap-2 text-[12px]">
        <span className="text-[#ededed] truncate">{stageText}</span>
        {clampedPercent !== null && (
          <bdi
            dir="ltr"
            className="font-mono-data tabular-nums text-[#76b900] font-medium shrink-0"
          >
            {Math.round(clampedPercent)}%
          </bdi>
        )}
      </div>

      {/* Progress track */}
      <div className="h-1.5 w-full rounded-full bg-white/[0.08] overflow-hidden">
        {clampedPercent !== null ? (
          <div
            className={`h-full rounded-full bg-[#76b900] transition-[width] duration-150 ${
              progress.stage === "verifying" || progress.stage === "extracting"
                ? "animate-pulse"
                : ""
            }`}
            style={{ width: `${clampedPercent}%` }}
          />
        ) : (
          <div className="h-full w-2/5 rounded-full bg-[#76b900]/80 animate-pulse" />
        )}
      </div>

      {(sizeText || speedText) && (
        <div className="flex items-center justify-between gap-2 text-[11px] text-[#a1a1a6] font-mono-data tabular-nums">
          <bdi dir="ltr">{sizeText || "\u00A0"}</bdi>
          <bdi dir="ltr" className="text-[#ededed]">
            {speedText}
          </bdi>
        </div>
      )}
    </div>
  );
}
