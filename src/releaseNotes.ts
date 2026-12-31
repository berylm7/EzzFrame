export interface ReleaseNoteEntry {
  version: string;
  itemsAr: string[];
  itemsEn: string[];
}

/**
 * Add a new entry at the TOP of this list whenever you bump the app version.
 * The "What's New" modal automatically displays the matching version once after updating.
 */
export const RELEASE_NOTES: ReleaseNoteEntry[] = [
  {
    version: "1.5.6",
    itemsAr: [
      "إضافة شريط تقدم مباشر للتحميل يعرض النسبة المئوية، الحجم المحمّل، وسرعة الإنترنت اللحظية في Frame Gen وDLSS Swapper وOptiScaler وRTX 40 MFG.",
      "تحسين محرك الشبكة لدعم شهادات الويندوز (حل تعارض برامج الحماية مثل Kaspersky وESET) وقراءة إعدادات Proxy الويندوز تلقائياً.",
      "إصلاح تعليق زر «جاري التفعيل» ومنع تشغيل تنزيلين لحزمة المحرك بالتوازي مع إعادة محاولة تلقائية حتى 3 مرات عند تقطيع النت.",
      "إصلاح أخطاء DLSS Swapper (خصوصاً Frame Generation) عبر تنظيف الكاش التالف تلقائياً، إضافة User-Agent سليم، وتجاوز ملفات الـ DLL للقراءة فقط.",
      "إظهار نافذة «ما الجديد» لمرة واحدة بعد كل تحديث لعرض أبرز التغييرات بسرعة.",
    ],
    itemsEn: [
      "Added live download progress bars showing percentage, downloaded size, and real-time speed across Frame Gen, DLSS Swapper, OptiScaler, and RTX 40 MFG.",
      "Upgraded networking to use Windows native TLS certificates (fixing antivirus HTTPS inspection conflicts) and automatic Windows System Proxy detection.",
      "Fixed the stuck 'Enabling' state by serializing engine downloads, removing rigid total timeouts, and adding automatic 3x retries for unstable connections.",
      "Fixed intermittent DLSS Swapper errors (especially Frame Generation) with automatic corrupt-cache cleanup, proper User-Agent headers, and Read-Only DLL handling.",
      "Added this one-time 'What's New' summary after each update.",
    ],
  },
];

export function getReleaseNotesForVersion(appVersion: string): ReleaseNoteEntry {
  const clean = appVersion.trim().replace(/^v/i, "");
  return (
    RELEASE_NOTES.find((r) => r.version.toLowerCase() === clean.toLowerCase()) ??
    RELEASE_NOTES[0]
  );
}
