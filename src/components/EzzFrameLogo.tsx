export function EzzFrameLogo({ size = 26 }: { size?: number }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 32 32"
      fill="none"
      xmlns="http://www.w3.org/2000/svg"
      aria-hidden="true"
    >
      <rect
        x="1"
        y="1"
        width="30"
        height="30"
        rx="7"
        fill="#141619"
        stroke="rgba(237,237,237,0.18)"
        strokeWidth="1.2"
      />
      {/* Back frame */}
      <rect
        x="6.2"
        y="6.2"
        width="13.6"
        height="13.6"
        rx="1.8"
        stroke="#e8eaef"
        strokeOpacity="0.9"
        strokeWidth="2.35"
      />
      {/* Shifted E-frame */}
      <path
        d="M25 12.2H12.6V25H25M12.6 18.6H22.2"
        stroke="#76b900"
        strokeWidth="2.65"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </svg>
  );
}
