export function FrameShiftLogo({ size = 26 }: { size?: number }) {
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
        fill="#1a1a1c"
        stroke="rgba(237,237,237,0.14)"
        strokeWidth="1.2"
      />
      {/* Back frame */}
      <rect
        x="6.5"
        y="7"
        width="13.5"
        height="13.5"
        rx="1.5"
        stroke="#ededed"
        strokeOpacity="0.88"
        strokeWidth="2.3"
      />
      {/* Shifted front frame */}
      <rect
        x="12"
        y="11.5"
        width="13.5"
        height="13.5"
        rx="1.5"
        stroke="#76b900"
        strokeWidth="2.3"
      />
      <rect x="17" y="16.5" width="3.5" height="3.5" rx="0.5" fill="#76b900" />
    </svg>
  );
}
