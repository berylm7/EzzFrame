import { Fragment, useEffect } from "react";
import { X } from "lucide-react";
import type { Dictionary } from "../i18n";
import { getReleaseNotesForVersion } from "../releaseNotes";

interface WhatsNewModalProps {
  t: Dictionary;
  lang: "ar" | "en";
  appVersion: string;
  onDismiss: () => void;
}

const LATIN_RUN_RE = /([A-Za-z][A-Za-z0-9._\-/+]*(?:\s+[A-Za-z0-9._\-/+]+)*)/g;

function renderIsolatedBidi(text: string, isArabic: boolean) {
  if (!isArabic) return text;
  const parts = text.split(LATIN_RUN_RE);
  return parts.map((part, idx) =>
    idx % 2 === 1 ? (
      <bdi key={idx} dir="ltr" className="font-mono-data text-[0.94em]">
        {part}
      </bdi>
    ) : (
      <Fragment key={idx}>{part}</Fragment>
    )
  );
}

export function WhatsNewModal({
  t,
  lang,
  appVersion,
  onDismiss,
}: WhatsNewModalProps) {
  const notes = getReleaseNotesForVersion(appVersion);
  const isArabic = lang === "ar";

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onDismiss();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onDismiss]);

  return (
    <div
      className="fixed inset-0 z-50 bg-black/70 flex items-center justify-center p-4"
      role="dialog"
      aria-modal="true"
      aria-labelledby="whats-new-modal-title"
      onClick={onDismiss}
    >
      <div
        className="w-full max-w-[468px] max-h-[75vh] flex flex-col rounded-2xl bg-[#1a1a1c] border border-white/[0.1] overflow-hidden"
        onClick={(e) => e.stopPropagation()}
      >
        {/* Header — fixed, quiet */}
        <div className="px-5 py-4 border-b border-white/[0.08] flex items-center justify-between gap-3 shrink-0">
          <div className="flex items-center gap-2.5 min-w-0">
            <h3
              id="whats-new-modal-title"
              className="text-[16px] font-semibold text-[#ededed]"
            >
              {t.whatsNewTitle}
            </h3>
            <bdi
              dir="ltr"
              className="font-mono-data tabular-nums text-[12px] text-[#a1a1a6] px-2 py-0.5 rounded-md bg-[#141415] border border-white/[0.08] shrink-0"
            >
              v{appVersion}
            </bdi>
          </div>

          <button
            type="button"
            onClick={onDismiss}
            aria-label={t.close}
            className="h-8 w-8 rounded-lg hover:bg-[#222225] text-[#a1a1a6] flex items-center justify-center cursor-pointer shrink-0"
          >
            <X className="w-4 h-4" strokeWidth={1.5} />
          </button>
        </div>

        {/* Highlights — scrollable fixed-height list */}
        <div className="flex-1 min-h-0 overflow-y-auto px-5 py-2">
          <ol className="divide-y divide-white/[0.08]">
            {notes.items.map((item, idx) => {
              const title = isArabic ? item.titleAr : item.titleEn;
              const detail = isArabic ? item.detailAr : item.detailEn;
              return (
                <li key={idx} className="py-3.5 flex items-start gap-3">
                  <span className="w-5 font-mono-data tabular-nums text-[13px] text-[#7e7e85] shrink-0 pt-0.5">
                    {idx + 1}.
                  </span>
                  <div className="space-y-1 min-w-0">
                    <div className="text-[14px] font-medium text-[#ededed] leading-[1.5]">
                      {renderIsolatedBidi(title, isArabic)}
                    </div>
                    <p className="text-[13px] text-[#a1a1a6] leading-[1.7]">
                      {renderIsolatedBidi(detail, isArabic)}
                    </p>
                  </div>
                </li>
              );
            })}
          </ol>
        </div>

        {/* Footer — fixed */}
        <div className="px-5 py-4 border-t border-white/[0.08] shrink-0">
          <button
            type="button"
            onClick={onDismiss}
            className="w-full h-10 px-4 rounded-lg bg-[#ededed] hover:bg-white text-[#141415] font-medium text-[14px] transition-colors cursor-pointer"
          >
            {t.whatsNewDismiss}
          </button>
        </div>
      </div>
    </div>
  );
}
