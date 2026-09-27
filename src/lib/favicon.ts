/**
 * Helper to resolve high-resolution website favicons
 * Uses Google Favicon CDN as primary (fast, global cache, reliable 64px)
 * Supports custom domain fallback and DuckDuckGo fallback
 */
export function getFaviconUrl(url?: string, existingFavicon?: string): string | null {
  if (existingFavicon && existingFavicon.trim().length > 0) {
    return existingFavicon;
  }

  if (!url) return null;

  // Local or internal protocols don't have web favicons
  if (
    url.startsWith('aether://') || 
    url.startsWith('about:') || 
    url.startsWith('data:') || 
    url.startsWith('chrome://')
  ) {
    return null;
  }

  try {
    let cleanUrl = url;
    if (!cleanUrl.startsWith('http://') && !cleanUrl.startsWith('https://')) {
      cleanUrl = 'https://' + cleanUrl;
    }
    const parsed = new URL(cleanUrl);
    const domain = parsed.hostname;

    if (!domain || !domain.includes('.')) {
      return null;
    }

    // Google Favicon service delivers crisp 64px icons with low latency
    return `https://www.google.com/s2/favicons?domain=${encodeURIComponent(domain)}&sz=64`;
  } catch {
    return null;
  }
}

/**
 * Extract clean display domain name (e.g. "github.com")
 */
export function getDisplayDomain(url?: string): string {
  if (!url || url === 'aether://newtab' || url === 'about:blank') return 'Startpage';
  try {
    let cleanUrl = url;
    if (!cleanUrl.startsWith('http://') && !cleanUrl.startsWith('https://')) {
      cleanUrl = 'https://' + cleanUrl;
    }
    const parsed = new URL(cleanUrl);
    return parsed.hostname.replace(/^www\./, '');
  } catch {
    return url;
  }
}
