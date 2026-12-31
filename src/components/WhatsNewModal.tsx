import { useEffect } from "react";
import { Sparkles, X } from "lucide-react";
import type { Dictionary } from "../i18n";
import { getReleaseNotesForVersion } from "../releaseNotes";

interface WhatsNewModalProps {
  t: Dictionary;
  lang: "ar" | "en";
  appVersion: string;
  onDismiss: () => void;
}

export function WhatsNewModal({
  t,
  lang,
  appVersion,
  onDismiss,
}: WhatsNewModalProps) {
  const notes = getReleaseNotesForVersion(appVersion);
  const items = lang === "ar" ? notes.itemsAr : notes.itemsEn;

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
        className="w-full max-w-lg rounded-2xl bg-[#1a1a1c] border border-white/[0.1] overflow-hidden shadow-2xl"
        onClick={(e) => e.stopPropagation()}
      >
        {/* Header */}
        <div className="px-5 py-4 border-b border-white/[0.08] flex items-center justify-between gap-3">
          <div className="flex items-center gap-2.5 min-w-0">
            <span className="h-8 w-8 rounded-lg bg-[#76b900]/15 border border-[#76b900]/30 text-[#76b900] flex items-center justify-center shrink-0">
              <Sparkles className="w-4 h-4" strokeWidth={1.75} />
            </span>
            <div className="min-w-0">
              <h3
                id="whats-new-modal-title"
                className="text-[16px] font-semibold text-[#ededed] leading-tight"
              >
                {t.whatsNewTitle}
              </h3>
              <p className="text-[12px] text-[#a1a1a6] mt-0.5">
                {t.whatsNewSubtitle}{" "}
                <bdi dir="ltr" className="font-mono-data text-[#76b900]">
                  v{appVersion}
                </bdi>
              </p>
            </div>
          </div>

          <button
            type="button"
            onClick={onDismiss}
            aria-label={t.close}
            className="h-8 w-8 rounded-lg hover:bg-[#222225] text-[#a1a1a6] flex items-center justify-center cursor-pointer shrink-0"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        {/* Highlights list */}
        <div className="p-5 space-y-5">
          <ul className="divide-y divide-white/[0.08] border-y border-white/[0.08]">
            {items.map((item, idx) => (
              <li
                key={idx}
                className="py-3 flex items-start gap-3 text-[13.5px] text-[#ededed] leading-[1.65]"
              >
                <span className="mt-2 h-1.5 w-1.5 rounded-full bg-[#76b900] shrink-0" />
                <span>{item}</span>
              </li>
            ))}
          </ul>

          <button
            type="button"
            onClick={onDismiss}
            className="w-full h-10 px-4 rounded-xl bg-[#76b900] hover:bg-[#85cf00] text-[#0c1106] font-semibold text-[14px] transition-colors cursor-pointer"
          >
            {t.whatsNewDismiss}
          </button>
        </div>
      </div>
    </div>
  );
}
