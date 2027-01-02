import { useEffect } from "react";
import { X } from "lucide-react";

export interface CatalogNoticeRow {
  title: string;
  detail?: string;
}

interface CatalogUpdatesModalProps {
  title: string;
  countBadge?: string;
  body?: string;
  rows: CatalogNoticeRow[];
  dismissLabel: string;
  closeAriaLabel: string;
  actionLabel?: string | null;
  actionUrl?: string | null;
  onOpenExternal?: (url: string) => void;
  onDismiss: () => void;
}

/**
 * Compact, fixed-height scrollable notice modal used for:
 * 1) Automatic section additions (Arabic patches, Save files, Game mods) without app updates
 * 2) Manual developer/community messages hosted in GitHub announcements.json
 */
export function CatalogUpdatesModal({
  title,
  countBadge,
  body,
  rows,
  dismissLabel,
  closeAriaLabel,
  actionLabel,
  actionUrl,
  onOpenExternal,
  onDismiss,
}: CatalogUpdatesModalProps) {
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onDismiss();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onDismiss]);

  const safeActionUrl =
    actionUrl && actionUrl.trim().startsWith("https://")
      ? actionUrl.trim()
      : null;

  return (
    <div
      className="fixed inset-0 z-50 bg-black/70 flex items-center justify-center p-4"
      role="dialog"
      aria-modal="true"
      aria-labelledby="catalog-updates-modal-title"
      onClick={onDismiss}
    >
      <div
        className="w-full max-w-[440px] max-h-[430px] flex flex-col rounded-2xl bg-[#1a1a1c] border border-white/[0.1] overflow-hidden"
        onClick={(e) => e.stopPropagation()}
      >
        {/* Fixed Header */}
        <div className="px-5 py-4 border-b border-white/[0.08] flex items-center justify-between gap-3 shrink-0">
          <div className="flex items-center gap-2.5 min-w-0">
            <h3
              id="catalog-updates-modal-title"
              className="text-[15px] font-semibold text-[#ededed] truncate"
            >
              {title}
            </h3>
            {countBadge && (
              <bdi
                dir="ltr"
                className="font-mono-data tabular-nums text-[12px] text-[#a1a1a6] px-2 py-0.5 rounded-md bg-[#141415] border border-white/[0.08] shrink-0"
              >
                {countBadge}
              </bdi>
            )}
          </div>

          <button
            type="button"
            onClick={onDismiss}
            aria-label={closeAriaLabel}
            className="h-8 w-8 rounded-lg hover:bg-[#222225] text-[#a1a1a6] flex items-center justify-center cursor-pointer shrink-0"
          >
            <X className="w-4 h-4" strokeWidth={1.5} />
          </button>
        </div>

        {/* Scrollable Content */}
        <div className="flex-1 min-h-0 overflow-y-auto px-5 py-3 space-y-3">
          {body && (
            <p className="text-[13px] text-[#a1a1a6] leading-[1.7] whitespace-pre-line">
              {body}
            </p>
          )}

          {rows.length > 0 && (
            <ul className="divide-y divide-white/[0.08]">
              {rows.map((row, idx) => (
                <li key={`${row.title}-${idx}`} className="py-2.5 space-y-0.5">
                  <div className="text-[14px] font-medium text-[#ededed] leading-[1.45]">
                    <bdi>{row.title}</bdi>
                  </div>
                  {row.detail && (
                    <div className="text-[12px] text-[#a1a1a6] leading-[1.6]">
                      <bdi>{row.detail}</bdi>
                    </div>
                  )}
                </li>
              ))}
            </ul>
          )}
        </div>

        {/* Fixed Footer */}
        <div className="px-5 py-3.5 border-t border-white/[0.08] flex items-center gap-2.5 shrink-0">
          {safeActionUrl && actionLabel && onOpenExternal && (
            <button
              type="button"
              onClick={() => {
                onOpenExternal(safeActionUrl);
                onDismiss();
              }}
              className="flex-1 h-9 px-3.5 rounded-lg bg-[#ededed] hover:bg-white text-[#141415] font-medium text-[13px] transition-colors cursor-pointer"
            >
              {actionLabel}
            </button>
          )}
          <button
            type="button"
            onClick={onDismiss}
            className={`${
              safeActionUrl && actionLabel ? "px-4 bg-[#222225] hover:bg-[#2a2a2e] border border-white/[0.1] text-[#ededed]" : "w-full bg-[#ededed] hover:bg-white text-[#141415]"
            } h-9 rounded-lg font-medium text-[13px] transition-colors cursor-pointer`}
          >
            {dismissLabel}
          </button>
        </div>
      </div>
    </div>
  );
}
