const OPENABLE = new Set(["http:", "https:", "mailto:", "tel:"]);

/** Ссылка, которую можно отдать системе; всё остальное (`javascript:`, `file:` …) — `null`. */
export function externalUrl(href: string | null): string | null {
  if (!href) return null;
  try {
    const url = new URL(href.trim());
    return OPENABLE.has(url.protocol) ? url.href : null;
  } catch {
    return null;
  }
}
