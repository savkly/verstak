import type { ReactNode } from "react";

const PATHS = {
  today: <path d="M3 8.5 6.5 12 13 4.5" />,
  calendar: (
    <>
      <rect x="2.5" y="3.5" width="11" height="10" rx="1.5" />
      <path d="M2.5 6.5h11M5.5 2v3M10.5 2v3" />
    </>
  ),
  board: (
    <>
      <rect x="2.5" y="2.5" width="4" height="11" rx="1" />
      <rect x="9.5" y="2.5" width="4" height="7" rx="1" />
    </>
  ),
  plus: <path d="M8 3v10M3 8h10" />,
  more: (
    <>
      <circle cx="3.5" cy="8" r="0.6" />
      <circle cx="8" cy="8" r="0.6" />
      <circle cx="12.5" cy="8" r="0.6" />
    </>
  ),
  chevronDown: <path d="m4 6 4 4 4-4" />,
  chevronLeft: <path d="m10 3.5-4.5 4.5 4.5 4.5" />,
  chevronRight: <path d="m6 3.5 4.5 4.5L6 12.5" />,
  arrowLeft: <path d="M13 8H3m4-4L3 8l4 4" />,
  search: (
    <>
      <circle cx="7" cy="7" r="4" />
      <path d="m10 10 3.5 3.5" />
    </>
  ),
  close: <path d="m4 4 8 8M12 4l-8 8" />,
  trash: <path d="M3 4.5h10M6.5 4.5V3h3v1.5M4.5 4.5l.5 8.5h6l.5-8.5M7 7v4M9 7v4" />,
  pencil: <path d="m10.5 3 2.5 2.5L6 12.5l-3 .5.5-3z" />,
  template: (
    <>
      <path d="M4 2.5h5.5L12.5 5.5v8h-8.5z" />
      <path d="M9.5 2.5v3h3M6 8.5h4.5M6 11h4.5" />
    </>
  ),
  sync: (
    <>
      <path d="M13 6.5A5 5 0 0 0 3.7 5M3 9.5A5 5 0 0 0 12.3 11" />
      <path d="M3 2.5V5h2.5M13 13.5V11h-2.5" />
    </>
  ),
  clock: (
    <>
      <circle cx="8" cy="8" r="5.5" />
      <path d="M8 5v3.2l2 1.3" />
    </>
  ),
  check: <path d="m3.5 8.5 3 3 6-7" />,
  link: (
    <path d="M6.5 9.5a2.5 2.5 0 0 0 3.5 0l2-2A2.5 2.5 0 0 0 8.5 4l-.7.7M9.5 6.5a2.5 2.5 0 0 0-3.5 0l-2 2A2.5 2.5 0 0 0 7.5 12l.7-.7" />
  ),
  pin: (
    <>
      <path d="M8 14s4.5-4 4.5-7.5a4.5 4.5 0 0 0-9 0C3.5 10 8 14 8 14z" />
      <circle cx="8" cy="6.5" r="1.5" />
    </>
  ),
  people: (
    <>
      <circle cx="6" cy="5.5" r="2" />
      <path d="M2.5 13c0-2.2 1.6-3.5 3.5-3.5s3.5 1.3 3.5 3.5M10.5 4a2 2 0 0 1 0 3.8M11.5 9.8c1.2.4 2 1.4 2 3.2" />
    </>
  ),
  alert: (
    <>
      <path d="M8 2.5 14 13H2z" />
      <path d="M8 6.5v3M8 11.3v.2" />
    </>
  ),
  left: <path d="M13 8H3m4-4L3 8l4 4" />,
  right: <path d="M3 8h10M9 4l4 4-4 4" />,
} satisfies Record<string, ReactNode>;

export type IconName = keyof typeof PATHS;

interface IconProps {
  name: IconName;
  size?: number;
  className?: string;
}

/** Небольшая линейная иконка, цвет берёт у текста. Декоративная: подпись даёт кнопка вокруг. */
export function Icon({ name, size = 16, className }: IconProps) {
  return (
    <svg
      className={className}
      width={size}
      height={size}
      viewBox="0 0 16 16"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.4"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
      focusable="false"
    >
      {PATHS[name]}
    </svg>
  );
}
