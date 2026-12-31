export interface ReleaseNoteItem {
  titleAr: string;
  detailAr: string;
  titleEn: string;
  detailEn: string;
}

export interface ReleaseNoteEntry {
  version: string;
  items: ReleaseNoteItem[];
}

/**
 * Add a new entry at the TOP of this list whenever you bump the app version.
 * The "What's New" modal automatically displays the matching version once after updating.
 */
export const RELEASE_NOTES: ReleaseNoteEntry[] = [
  {
    version: "1.5.8",
    items: [
      {
        titleAr: "إصلاح عاجل لاتصال HTTPS وتحديثات التطبيق",
        detailAr:
          "ربط محرك شهادات الويندوز (native-tls) صراحةً مع ureq لإصلاح فشل التحميل والتحديث التلقائي الذي ظهر في 1.5.6 و 1.5.7",
        titleEn: "Critical HTTPS and auto-update fix",
        detailEn:
          "Explicitly attached the Windows native-tls connector to ureq, fixing HTTPS downloads and update checks broken in 1.5.6 and 1.5.7",
      },
      {
        titleAr: "شريط تحميل مباشر مع سرعة الإنترنت",
        detailAr:
          "يعرض النسبة المئوية والحجم المحمّل والسرعة اللحظية في Frame Gen و DLSS Swapper و OptiScaler و RTX 40 MFG",
        titleEn: "Live download progress and speed",
        detailEn:
          "Shows percentage, downloaded size, and real-time speed across Frame Gen, DLSS Swapper, OptiScaler, and RTX 40 MFG",
      },
      {
        titleAr: "استقرار أفضل للاتصال بالشبكة",
        detailAr:
          "دعم شهادات الويندوز لحل تعارض برامج الحماية مثل Kaspersky و ESET مع قراءة إعدادات Proxy الويندوز تلقائياً",
        titleEn: "More reliable networking",
        detailEn:
          "Uses Windows native TLS certificates to avoid antivirus HTTPS conflicts and detects Windows System Proxy automatically",
      },
      {
        titleAr: "إصلاح تعليق زر «جاري التفعيل»",
        detailAr:
          "منع تشغيل تنزيلين لحزمة المحرك بالتوازي مع إعادة محاولة تلقائية حتى 3 مرات عند تقطيع الإنترنت",
        titleEn: "Fixed stuck activation state",
        detailEn:
          "Serializes concurrent engine downloads and retries automatically up to 3 times on unstable connections",
      },
      {
        titleAr: "إصلاح أخطاء DLSS Swapper",
        detailAr:
          "حذف الكاش التالف تلقائياً، إضافة User-Agent سليم لتجنب رفض السيرفر، وتجاوز ملفات DLL المقيدة للقراءة فقط",
        titleEn: "DLSS Swapper reliability fixes",
        detailEn:
          "Automatically purges corrupt cached archives, sends a proper User-Agent header, and clears Read-Only DLL flags",
      },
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
