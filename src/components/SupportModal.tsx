import { useEffect, useState } from "react";
import { X } from "lucide-react";
import type { Dictionary } from "../i18n";

const KOFI_URL = "https://ko-fi.com/berylm7";
const DISCORD_URL = "https://discord.gg/nyAgMRwxbq";
const DIRECT_METHODS = [
  {
    id: "redotpay" as const,
    name: "RedotPay",
    label: "UID",
    value: "1458954306",
  },
  {
    id: "binance" as const,
    name: "Binance",
    label: "UID",
    value: "1279468529",
  },
];

interface SupportModalProps {
  t: Dictionary;
  onOpenExternal: (url: string) => void;
  onClose: () => void;
}

export function SupportModal({
  t,
  onOpenExternal,
  onClose,
}: SupportModalProps) {
  const [copiedId, setCopiedId] = useState<string | null>(null);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  const handleCopy = async (id: string, value: string) => {
    try {
      await navigator.clipboard.writeText(value);
    } catch {
      const ta = document.createElement("textarea");
      ta.value = value;
      ta.style.position = "fixed";
      ta.style.opacity = "0";
      document.body.appendChild(ta);
      ta.select();
      document.execCommand("copy");
      document.body.removeChild(ta);
    }
    setCopiedId(id);
    window.setTimeout(() => {
      setCopiedId((prev) => (prev === id ? null : prev));
    }, 2000);
  };

  return (
    <div
      className="fixed inset-0 z-50 bg-black/70 flex items-center justify-center p-4"
      role="dialog"
      aria-modal="true"
      aria-labelledby="support-modal-title"
      onClick={onClose}
    >
      <div
        className="w-full max-w-md rounded-2xl bg-[#1a1a1c] border border-white/[0.1] overflow-hidden"
        onClick={(e) => e.stopPropagation()}
      >
        {/* Header */}
        <div className="px-5 py-4 border-b border-white/[0.08] flex items-center justify-between gap-3">
          <h3
            id="support-modal-title"
            className="text-[16px] font-semibold text-[#ededed]"
          >
            {t.supportTitle}
          </h3>
          <button
            type="button"
            onClick={onClose}
            aria-label={t.close}
            className="h-8 w-8 rounded-lg hover:bg-[#222225] text-[#a1a1a6] flex items-center justify-center cursor-pointer"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="p-5 space-y-5">
          <p className="text-[14px] text-[#a1a1a6] leading-[1.7]">
            {t.supportSubtitle}
          </p>

          {/* Primary Ko-fi Button */}
          <div className="space-y-1.5">
            <button
              type="button"
              onClick={() => onOpenExternal(KOFI_URL)}
              className="w-full h-10 px-4 rounded-lg bg-[#ededed] hover:bg-white text-[#141415] font-medium text-[14px] transition-colors cursor-pointer"
            >
              {t.supportKofiAction}
            </button>
            <div className="flex items-center justify-between text-[12px] text-[#7e7e85] px-0.5">
              <span>{t.supportKofiHint}</span>
              <bdi dir="ltr" className="font-mono-data">
                ko-fi.com/berylm7
              </bdi>
            </div>
          </div>

          {/* Direct Zero-Fee UIDs */}
          <div className="space-y-2.5 pt-2">
            <div className="text-[13px] font-medium text-[#a1a1a6]">
              {t.supportDirectTransfers}
            </div>

            <div className="divide-y divide-white/[0.08] border-y border-white/[0.08]">
              {DIRECT_METHODS.map((m) => {
                const isCopied = copiedId === m.id;
                return (
                  <div
                    key={m.id}
                    className="py-3.5 flex items-center justify-between gap-3"
                  >
                    <div className="min-w-0 space-y-0.5">
                      <div className="flex items-center gap-2">
                        <bdi
                          dir="ltr"
                          className="text-[14px] font-semibold text-[#ededed]"
                        >
                          {m.name}
                        </bdi>
                        <span className="text-[12px] text-[#7e7e85]">
                          {m.label}
                        </span>
                      </div>
                      <div className="text-[12px] text-[#7e7e85]">
                        {m.id === "redotpay"
                          ? t.supportRedotNote
                          : t.supportBinanceNote}
                      </div>
                    </div>

                    <div className="flex items-center gap-2 shrink-0">
                      <bdi
                        dir="ltr"
                        className="font-mono-data text-[13px] text-[#ededed] px-2.5 py-1 rounded-md bg-[#141415] border border-white/[0.08]"
                      >
                        {m.value}
                      </bdi>
                      <button
                        type="button"
                        onClick={() => void handleCopy(m.id, m.value)}
                        className={`h-8 px-3 rounded-lg border text-[12px] font-medium transition-colors cursor-pointer ${
                          isCopied
                            ? "bg-[#222225] border-white/[0.18] text-[#4cc38a]"
                            : "bg-[#222225] hover:bg-[#2a2a2e] border-white/[0.08] text-[#ededed]"
                        }`}
                      >
                        {isCopied ? t.supportCopied : t.supportCopy}
                      </button>
                    </div>
                  </div>
                );
              })}
            </div>
          </div>

          {/* Discord Support & Feedback */}
          <div className="pt-2 space-y-2">
            <div className="space-y-0.5">
              <div className="text-[13px] font-medium text-[#ededed]">
                {t.discordModalHeading}
              </div>
              <p className="text-[12px] text-[#7e7e85] leading-[1.6]">
                {t.discordModalDesc}
              </p>
            </div>
            <button
              type="button"
              onClick={() => onOpenExternal(DISCORD_URL)}
              className="w-full h-9 px-4 rounded-lg bg-[#5865F2]/15 hover:bg-[#5865F2]/25 border border-[#5865F2]/40 text-[#c9cdfb] hover:text-white font-medium text-[13px] transition-colors cursor-pointer"
            >
              {t.discordModalAction}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
