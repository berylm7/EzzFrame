import { useEffect } from "react";
import { RefreshCw, X } from "lucide-react";
import type { Dictionary, Lang } from "../i18n";
import type { LogDiagnostics } from "../types";

interface LogDrawerProps {
  t: Dictionary;
  lang: Lang;
  diag: LogDiagnostics;
  busy?: boolean;
  onRefresh: () => void;
  onSwitchNextProxy: () => void;
  onEnableLevel2: () => void;
  onClose: () => void;
}

export function LogDrawer({
  t,
  lang,
  diag,
  busy = false,
  onRefresh,
  onSwitchNextProxy,
  onEnableLevel2,
  onClose,
}: LogDrawerProps) {
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [onClose]);

  const isOk = diag.verdict === "working";
  const isWarn =
    diag.verdict === "noLogYet" || diag.verdict === "proxyNotLoaded";

  return (
    <div
      className="fixed inset-0 z-50 bg-black/70 flex justify-end"
      role="dialog"
      aria-modal="true"
      aria-labelledby="log-drawer-title"
      onClick={onClose}
    >
      <div
        className="w-full max-w-lg h-full bg-[#1a1a1c] border-s border-white/[0.1] flex flex-col"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="px-5 py-4 border-b border-white/[0.08] flex items-center justify-between gap-2">
          <h3
            id="log-drawer-title"
            className="text-[16px] font-semibold text-[#ededed] truncate"
          >
            {t.logDrawerTitle}
          </h3>
          <div className="flex items-center gap-2">
            <button
              type="button"
              disabled={busy}
              onClick={onRefresh}
              className="h-8 px-3 rounded-lg bg-[#222225] hover:bg-[#2a2a2e] disabled:opacity-45 border border-white/[0.08] text-[13px] text-[#ededed] flex items-center gap-1.5 cursor-pointer"
            >
              <RefreshCw className="w-3.5 h-3.5" strokeWidth={1.6} />
              <span>{t.refreshLog}</span>
            </button>
            <button
              type="button"
              onClick={onClose}
              aria-label={t.close}
              className="h-8 w-8 rounded-lg bg-[#222225] hover:bg-[#2a2a2e] border border-white/[0.08] text-[#a1a1a6] flex items-center justify-center cursor-pointer"
            >
              <X className="w-4 h-4" />
            </button>
          </div>
        </div>

        <div dir="ltr" className="flex-1 overflow-y-auto">
          <div dir={lang === "en" ? "ltr" : "rtl"} className="p-5 space-y-5">
          <div className="pb-4 border-b border-white/[0.08] space-y-1.5">
            <div className="flex items-center gap-2">
              <span
                className={`w-2 h-2 rounded-full shrink-0 ${
                  isOk
                    ? "bg-[#4cc38a]"
                    : isWarn
                      ? "bg-[#e0a346]"
                      : "bg-[#e5484d]"
                }`}
              />
              <span className="text-[15px] font-semibold text-[#ededed]">
                {t.logVerdicts[diag.verdict] ?? diag.verdict}
              </span>
            </div>
            <div className="font-mono-data text-[12px] text-[#7e7e85] break-all">
              {diag.logPath}
            </div>
          </div>

          <dl className="divide-y divide-white/[0.08] border-y border-white/[0.08] text-[14px]">
            <div className="py-2.5 flex items-center justify-between gap-4">
              <dt className="text-[#a1a1a6]">{t.logActiveProxy}</dt>
              <dd className="font-mono-data font-medium text-[#ededed]">
                {diag.activeProxy ?? "—"}
              </dd>
            </div>
            <div className="py-2.5 flex items-center justify-between gap-4">
              <dt className="text-[#a1a1a6]">{t.logRuntimeRedirect}</dt>
              <dd className="font-medium text-[#ededed]">
                {diag.runtimeRedirected ? t.proxyActive : "—"}
              </dd>
            </div>
            <div className="py-2.5 flex items-center justify-between gap-4">
              <dt className="text-[#a1a1a6]">{t.logBackendStatus}</dt>
              <dd className="font-medium text-[#ededed]">
                {diag.backendOk && diag.installActive ? t.proxyActive : "—"}
              </dd>
            </div>
            <div className="py-2.5 flex items-center justify-between gap-4">
              <dt className="text-[#a1a1a6]">{t.logEvaluates}</dt>
              <dd className="font-mono-data font-medium text-[#ededed]">
                {diag.evaluates !== null ? diag.evaluates.toLocaleString() : "—"}
              </dd>
            </div>
          </dl>

          {(diag.verdict === "noLogYet" ||
            diag.verdict === "proxyNotLoaded") && (
            <div className="p-4 rounded-xl bg-[#222225] border border-white/[0.08] space-y-3">
              <p className="text-[14px] text-[#ededed]/90 leading-[1.65]">
                {t.logNotFoundHint}
              </p>
              <div className="flex flex-wrap gap-2">
                <button
                  type="button"
                  disabled={busy}
                  onClick={onEnableLevel2}
                  className="h-9 px-3.5 rounded-lg bg-[#141415] hover:bg-[#2a2a2e] disabled:opacity-45 border border-white/[0.1] text-[13px] font-medium text-[#ededed] cursor-pointer"
                >
                  {t.enableLevel2Hint}
                </button>
                <button
                  type="button"
                  disabled={busy}
                  onClick={onSwitchNextProxy}
                  className="h-9 px-3.5 rounded-lg bg-[#76b900] hover:bg-[#85cf00] disabled:opacity-45 text-[#0c1106] text-[13px] font-semibold cursor-pointer"
                >
                  {t.switchNextProxy}
                </button>
              </div>
            </div>
          )}

          {diag.issues.length > 0 && (
            <div className="space-y-2">
              {diag.issues.map((issue, idx) => (
                <div
                  key={`${issue.code}-${idx}`}
                  className="p-3.5 rounded-xl bg-[#e5484d]/10 border border-[#e5484d]/30 space-y-1"
                >
                  <div className="text-[14px] font-medium text-[#f29ca0]">
                    {t.logIssueMessages[issue.code] ?? issue.code}
                  </div>
                  {issue.detail && (
                    <div className="font-mono-data text-[12px] text-[#a1a1a6] break-all">
                      {issue.detail}
                    </div>
                  )}
                </div>
              ))}
            </div>
          )}

          {diag.recentLines.length > 0 && (
            <pre className="p-3.5 rounded-xl bg-[#141415] border border-white/[0.08] text-[12px] text-[#a1a1a6] overflow-x-auto max-h-60 leading-relaxed">
              {diag.recentLines.join("\n")}
            </pre>
          )}
          </div>
        </div>
      </div>
    </div>
  );
}
