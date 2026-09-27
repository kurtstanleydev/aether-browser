use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlockedEvent {
    pub domain: String,
    pub category: String, // "Ad" | "Tracker" | "Analytics" | "Malware"
    pub timestamp: String,
    pub tab_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShieldStatusResponse {
    pub enabled: bool,
    pub total_blocked: u64,
    pub tab_blocked_count: u64,
    pub recent_blocked: Vec<BlockedEvent>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TabShieldStats {
    pub tab_id: String,
    pub blocked_count: u64,
    pub blocked_domains: Vec<String>,
}

pub struct ShieldManager {
    pub enabled: AtomicBool,
    pub total_blocked: AtomicU64,
    pub tab_blocked: Mutex<HashMap<String, u64>>,
    pub tab_domains: Mutex<HashMap<String, Vec<String>>>,
    pub recent_events: Mutex<VecDeque<BlockedEvent>>,
    blocked_domains_set: HashSet<&'static str>,
}

impl ShieldManager {
    pub fn new() -> Self {
        let mut set = HashSet::with_capacity(300);

        // Core Ad Exchanges & Networks (EasyList compiled rules)
        let ad_domains = [
            "doubleclick.net",
            "googleadservices.com",
            "googlesyndication.com",
            "adservice.google.com",
            "pagead2.googlesyndication.com",
            "adclick.g.doubleclick.net",
            "adnxs.com",
            "ib.adnxs.com",
            "criteo.com",
            "criteo.net",
            "static.criteo.net",
            "outbrain.com",
            "taboola.com",
            "trc.taboola.com",
            "rubiconproject.com",
            "pubmatic.com",
            "casalemedia.com",
            "openx.net",
            "smartadserver.com",
            "sovrn.com",
            "lijit.com",
            "revcontent.com",
            "mgid.com",
            "bidswitch.net",
            "sharethrough.com",
            "moatads.com",
            "adroll.com",
            "d16fk4ms6rqz1v.cloudfront.net",
            "amazon-adsystem.com",
            "aax.amazon-adsystem.com",
            "zedo.com",
            "popads.net",
            "adsterra.com",
            "propellerads.com",
            "clickadu.com",
            "infolinks.com",
            "exponential.com",
            "yieldmo.com",
            "triplelift.com",
            "contextweb.com",
            "adblade.com",
            "adcolony.com",
            "applovin.com",
            "unityads.unity3d.com",
            "trafficfactory.biz",
            "exoclick.com",
            "juicyads.com",
            "ero-advertising.com",
            "admob.com",
            "media.net",
            "buysellads.com",
            "carbonads.net",
            "srv.buysellads.com",
            "advertising.com",
            "adtech.de",
            "adtechus.com",
            "turn.com",
            "ad-delivery.net",
            "zergnet.com",
            "adtrue.com",
            "monetag.com",
            "richaudience.com",
            "teads.tv",
            "unruly.co",
            "undertone.com",
            "vungle.com",
        ];

        // Trackers, Telemetry & Behavioral Profiling (EasyPrivacy compiled rules)
        let tracker_domains = [
            "google-analytics.com",
            "googletagmanager.com",
            "analytics.google.com",
            "connect.facebook.net",
            "pixel.facebook.com",
            "an.facebook.com",
            "scorecardresearch.com",
            "b.scorecardresearch.com",
            "quantserve.com",
            "quantcount.com",
            "hotjar.com",
            "static.hotjar.com",
            "clarity.ms",
            "c.clarity.ms",
            "mixpanel.com",
            "api.mixpanel.com",
            "segment.io",
            "api.segment.io",
            "chartbeat.com",
            "static.chartbeat.com",
            "statcounter.com",
            "mc.yandex.ru",
            "metrika.yandex.ru",
            "newrelic.com",
            "bam.nr-data.net",
            "sentry.io",
            "crazyegg.com",
            "fullstory.com",
            "heapanalytics.com",
            "logentries.com",
            "branch.io",
            "appsflyer.com",
            "adjust.com",
            "kochava.com",
            "singular.net",
            "mouseflow.com",
            "inspectlet.com",
            "luckyorange.com",
            "optimizely.com",
            "loggly.com",
            "kissmetrics.com",
            "clicky.com",
            "woopra.com",
            "intercom.io",
            "drift.com",
            "hubspot.com",
            "trackcmp.net",
            "leadfeeder.com",
        ];

        for d in ad_domains {
            set.insert(d);
        }
        for d in tracker_domains {
            set.insert(d);
        }

        Self {
            enabled: AtomicBool::new(true),
            total_blocked: AtomicU64::new(0),
            tab_blocked: Mutex::new(HashMap::new()),
            tab_domains: Mutex::new(HashMap::new()),
            recent_events: Mutex::new(VecDeque::with_capacity(100)),
            blocked_domains_set: set,
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled.load(Ordering::Relaxed)
    }

    pub fn set_enabled(&self, state: bool) {
        self.enabled.store(state, Ordering::Relaxed);
    }

    /// Evaluates if a given host or URL matches any known ad/tracking network
    pub fn is_domain_blocked(&self, host: &str) -> bool {
        if !self.is_enabled() {
            return false;
        }

        let clean_host = host
            .trim()
            .to_lowercase()
            .trim_start_matches("http://")
            .trim_start_matches("https://")
            .split('/')
            .next()
            .unwrap_or("")
            .split(':')
            .next()
            .unwrap_or("")
            .to_string();

        if clean_host.is_empty() {
            return false;
        }

        // Direct exact match
        if self.blocked_domains_set.contains(clean_host.as_str()) {
            return true;
        }

        // Subdomain suffix match (e.g., "adserver.doubleclick.net" -> "doubleclick.net")
        for blocked in &self.blocked_domains_set {
            if clean_host.ends_with(&format!(".{}", blocked)) {
                return true;
            }
        }

        false
    }

    pub fn record_blocked(&self, tab_id: &str, domain: &str, category: &str) -> u64 {
        if !self.is_enabled() {
            return self.total_blocked.load(Ordering::Relaxed);
        }

        let total = self.total_blocked.fetch_add(1, Ordering::Relaxed) + 1;

        // Record per-tab blocked count
        if let Ok(mut map) = self.tab_blocked.lock() {
            let count = map.entry(tab_id.to_string()).or_insert(0);
            *count += 1;
        }

        // Record tab-specific domain
        if let Ok(mut domains_map) = self.tab_domains.lock() {
            let list = domains_map.entry(tab_id.to_string()).or_default();
            if !list.contains(&domain.to_string()) && list.len() < 50 {
                list.push(domain.to_string());
            }
        }

        // Add to recent events buffer (capped at 50)
        if let Ok(mut events) = self.recent_events.lock() {
            if events.len() >= 50 {
                events.pop_back();
            }
            events.push_front(BlockedEvent {
                domain: domain.to_string(),
                category: category.to_string(),
                timestamp: Utc::now().format("%H:%M:%S").to_string(),
                tab_id: tab_id.to_string(),
            });
        }

        total
    }

    pub fn get_status(&self, active_tab_id: &str) -> ShieldStatusResponse {
        let tab_blocked_count = self
            .tab_blocked
            .lock()
            .ok()
            .and_then(|m| m.get(active_tab_id).copied())
            .unwrap_or(0);

        let recent = self
            .recent_events
            .lock()
            .ok()
            .map(|e| e.iter().cloned().collect())
            .unwrap_or_default();

        ShieldStatusResponse {
            enabled: self.is_enabled(),
            total_blocked: self.total_blocked.load(Ordering::Relaxed),
            tab_blocked_count,
            recent_blocked: recent,
        }
    }

    pub fn get_tab_stats(&self, tab_id: &str) -> TabShieldStats {
        let blocked_count = self
            .tab_blocked
            .lock()
            .ok()
            .and_then(|m| m.get(tab_id).copied())
            .unwrap_or(0);

        let domains = self
            .tab_domains
            .lock()
            .ok()
            .and_then(|m| m.get(tab_id).cloned())
            .unwrap_or_default();

        TabShieldStats {
            tab_id: tab_id.to_string(),
            blocked_count,
            blocked_domains: domains,
        }
    }

    pub fn clear_tab_stats(&self, tab_id: &str) {
        if let Ok(mut map) = self.tab_blocked.lock() {
            map.remove(tab_id);
        }
        if let Ok(mut map) = self.tab_domains.lock() {
            map.remove(tab_id);
        }
    }

    /// Generates high-efficiency JavaScript code injected into WebView2
    /// Intercepts ad/tracker fetches, blocks script tags, and applies cosmetic ad element hiding
    pub fn generate_shield_injection_script(&self, tab_id: &str) -> String {
        format!(
            r#"
(function() {{
    const currentTabId = "{tab_id}";

    // Blocklist patterns for fast client-side checking
    const blockedSuffixes = [
        "doubleclick.net", "googleadservices.com", "googlesyndication.com",
        "adservice.google.com", "adnxs.com", "criteo.com", "criteo.net",
        "outbrain.com", "taboola.com", "rubiconproject.com", "pubmatic.com",
        "casalemedia.com", "openx.net", "smartadserver.com", "sovrn.com",
        "lijit.com", "revcontent.com", "mgid.com", "bidswitch.net",
        "sharethrough.com", "moatads.com", "adroll.com", "amazon-adsystem.com",
        "zedo.com", "popads.net", "adsterra.com", "propellerads.com",
        "clickadu.com", "google-analytics.com", "googletagmanager.com",
        "connect.facebook.net", "pixel.facebook.com", "scorecardresearch.com",
        "quantserve.com", "hotjar.com", "clarity.ms", "mixpanel.com",
        "segment.io", "chartbeat.com", "statcounter.com", "mc.yandex.ru"
    ];

    function isBlockedUrl(rawUrl) {{
        if (!rawUrl || typeof rawUrl !== 'string') return false;
        try {{
            const parsed = new URL(rawUrl, window.location.href);
            const host = parsed.hostname.toLowerCase();
            for (let i = 0; i < blockedSuffixes.length; i++) {{
                const s = blockedSuffixes[i];
                if (host === s || host.endsWith('.' + s)) {{
                    return host;
                }}
            }}
        }} catch(e) {{}}
        return false;
    }}

    function reportBlocked(domain, cat) {{
        try {{
            if (window.__TAURI_INTERNALS__) {{
                window.__TAURI_INTERNALS__.invoke('report_shield_blocked', {{
                    tabId: currentTabId,
                    domain: domain,
                    category: cat || 'Tracker'
                }});
            }}
        }} catch(e) {{}}
    }}

    // 1. Intercept fetch()
    const origFetch = window.fetch;
    window.fetch = function(resource, init) {{
        let url = typeof resource === 'string' ? resource : (resource && resource.url ? resource.url : '');
        const blockedHost = isBlockedUrl(url);
        if (blockedHost) {{
            reportBlocked(blockedHost, 'Network Request');
            return Promise.resolve(new Response(null, {{ status: 204, statusText: 'Blocked by Aether Shield' }}));
        }}
        return origFetch.apply(this, arguments);
    }};

    // 2. Intercept XMLHttpRequest.prototype.open
    const origOpen = XMLHttpRequest.prototype.open;
    XMLHttpRequest.prototype.open = function(method, url) {{
        const blockedHost = isBlockedUrl(url);
        if (blockedHost) {{
            reportBlocked(blockedHost, 'XHR');
            this._isShieldBlocked = true;
        }}
        return origOpen.apply(this, arguments);
    }};

    const origSend = XMLHttpRequest.prototype.send;
    XMLHttpRequest.prototype.send = function() {{
        if (this._isShieldBlocked) {{
            return;
        }}
        return origSend.apply(this, arguments);
    }};

    // 3. Block window.open ad popups
    const origOpenWindow = window.open;
    window.open = function(url) {{
        const blockedHost = isBlockedUrl(url);
        if (blockedHost) {{
            reportBlocked(blockedHost, 'Popup Window');
            return null;
        }}
        return origOpenWindow.apply(this, arguments);
    }};

    // 4. Injected Cosmetic CSS Rules (Element Hiding)
    function injectCosmeticShield() {{
        try {{
            if (document.getElementById('aether-shield-css')) return;
            const style = document.createElement('style');
            style.id = 'aether-shield-css';
            style.textContent = `
                .adsbygoogle,
                [id^="google_ads_"],
                [id^="ad-banner"],
                [id^="ad_banner"],
                [class*="ad-banner"],
                [class*="ad_banner"],
                [class*="sponsor"],
                [class*="advertisement"],
                [aria-label*="advertisement" i],
                [aria-label*="sponsored" i],
                .ad-container,
                .ad-wrapper,
                .ad-slot,
                .adbox,
                #sidebar-ads,
                #header-ad,
                #footer-ad,
                .video-ads,
                .ytp-ad-module,
                .ytp-ad-overlay-container,
                ytd-ad-slot-renderer,
                ytd-in-feed-ad-layout-renderer,
                ytd-banner-promo-renderer {{
                    display: none !important;
                    visibility: hidden !important;
                    height: 0 !important;
                    min-height: 0 !important;
                    opacity: 0 !important;
                    pointer-events: none !important;
                }}
            `;
            (document.head || document.documentElement).appendChild(style);
        }} catch(e) {{}}
    }}

    if (document.readyState === 'loading') {{
        document.addEventListener('DOMContentLoaded', injectCosmeticShield);
    }} else {{
        injectCosmeticShield();
    }}
    setInterval(injectCosmeticShield, 2500);
}})();
"#,
            tab_id = tab_id
        )
    }
}
