//! Tab governor: anggaran tab hidup dan RAM yang lunak tetapi tegas.
//!
//! Kunci keringanan Ompong bukan flag proses, melainkan jumlah renderer yang
//! hidup. Tab melewati tiga tingkat: Live -> Suspended (skrip/timer beku,
//! memori diminta lepas) -> Discarded (controller ditutup, hanya metadata sesi
//! yang tinggal, nyaris nol RAM). Restore sesi selalu lazy: daftar tab tampil,
//! hanya tab aktif yang benar-benar dimuat.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabState {
    Live,
    Suspended,
    Discarded,
}

#[derive(Debug, Clone)]
pub struct Tab {
    pub id: u64,
    pub state: TabState,
    /// Detik monoton terakhir tab dilihat/dipakai.
    pub last_used: u64,
    pub pinned: bool,
    pub audible: bool,
    pub downloading: bool,
    /// Isian formulir belum terkirim: jangan discard tanpa peringatan.
    pub form_dirty: bool,
    /// Perkiraan RAM renderer (MB) dari pengukuran platform; 0 bila tak diketahui.
    pub estimated_mb: u64,
}

impl Tab {
    pub fn new(id: u64, now: u64) -> Self {
        Self {
            id,
            state: TabState::Discarded,
            last_used: now,
            pinned: false,
            audible: false,
            downloading: false,
            form_dirty: false,
            estimated_mb: 0,
        }
    }
    /// Tab yang tidak boleh ditidurkan/dibuang diam-diam.
    pub fn protected(&self, active_id: u64) -> bool {
        self.id == active_id || self.pinned || self.audible || self.downloading
    }
}

#[derive(Debug, Clone, Copy)]
pub struct GovernorConfig {
    /// Maksimum renderer hidup (Live+Suspended yang belum discard dihitung terpisah).
    pub max_live: usize,
    /// Anggaran RAM lunak total renderer (MB). 0 = tanpa anggaran.
    pub ram_budget_mb: u64,
    /// Detik tidak dilihat sebelum suspend.
    pub suspend_after_secs: u64,
    /// Detik tidak dilihat sebelum discard penuh. 0 = tidak pernah discard otomatis.
    pub discard_after_secs: u64,
}

impl Default for GovernorConfig {
    /// Mode Hemat bawaan: lebih agresif dari Madify (tidur 30 detik) pada jumlah
    /// renderer hidup, tetapi discard menunggu cukup lama agar formulir aman.
    fn default() -> Self {
        Self {
            max_live: 8,
            ram_budget_mb: 900,
            suspend_after_secs: 30,
            discard_after_secs: 600,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Suspend(u64),
    Discard(u64),
}

/// Putuskan tindakan governor pada waktu `now`. Urutan hasil: discard dulu
/// (paling membebaskan), lalu suspend; di dalam tiap kelompok yang paling lama
/// tidak dipakai (LRU) lebih dulu. Fungsi murni: platform yang mengeksekusi.
pub fn decide(tabs: &[Tab], active_id: u64, now: u64, cfg: &GovernorConfig) -> Vec<Action> {
    let mut discard: Vec<&Tab> = Vec::new();
    let mut suspend: Vec<&Tab> = Vec::new();

    // Kandidat bebas urut LRU.
    let mut free: Vec<&Tab> = tabs
        .iter()
        .filter(|t| t.state != TabState::Discarded && !t.protected(active_id))
        .collect();
    free.sort_by_key(|t| t.last_used);

    let live_count = tabs.iter().filter(|t| t.state == TabState::Live).count();
    let total_mb: u64 = tabs
        .iter()
        .filter(|t| t.state != TabState::Discarded)
        .map(|t| t.estimated_mb)
        .sum();
    let over_live = live_count.saturating_sub(cfg.max_live);
    let mut over_mb = if cfg.ram_budget_mb == 0 {
        0
    } else {
        total_mb.saturating_sub(cfg.ram_budget_mb)
    };

    for t in &free {
        let idle = now.saturating_sub(t.last_used);
        let expired = cfg.discard_after_secs > 0 && idle >= cfg.discard_after_secs;
        if expired && !t.form_dirty {
            discard.push(t);
            over_mb = over_mb.saturating_sub(t.estimated_mb);
        }
    }

    // Kelebihan renderer hidup / anggaran RAM: discard LRU yang aman,
    // sisanya cukup disuspend (formulir kotor tidak pernah discard diam-diam).
    let mut need_discard = over_live;
    for t in &free {
        if discard.iter().any(|d| d.id == t.id) {
            continue;
        }
        if (need_discard > 0 || over_mb > 0) && !t.form_dirty {
            discard.push(t);
            need_discard = need_discard.saturating_sub(1);
            over_mb = over_mb.saturating_sub(t.estimated_mb);
        }
    }
    for t in &free {
        if discard.iter().any(|d| d.id == t.id) || t.state != TabState::Live {
            continue;
        }
        let idle = now.saturating_sub(t.last_used);
        if idle >= cfg.suspend_after_secs || over_live > 0 || over_mb > 0 {
            suspend.push(t);
        }
    }

    discard.sort_by_key(|t| t.last_used);
    suspend.sort_by_key(|t| t.last_used);
    discard
        .iter()
        .map(|t| Action::Discard(t.id))
        .chain(suspend.iter().map(|t| Action::Suspend(t.id)))
        .collect()
}

/// Terapkan tindakan ke daftar tab (dipakai platform dan tes).
pub fn apply(tabs: &mut [Tab], actions: &[Action]) {
    for a in actions {
        let (id, state) = match a {
            Action::Suspend(id) => (*id, TabState::Suspended),
            Action::Discard(id) => (*id, TabState::Discarded),
        };
        if let Some(t) = tabs.iter_mut().find(|t| t.id == id) {
            t.state = state;
            if state == TabState::Discarded {
                t.estimated_mb = 0;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn live(id: u64, last: u64, mb: u64) -> Tab {
        Tab {
            state: TabState::Live,
            estimated_mb: mb,
            ..Tab::new(id, last)
        }
    }

    #[test]
    fn five_hundred_tabs_lazy_restore_stays_discarded() {
        // 500 tab hasil restore: hanya tab aktif yang Live, governor tidak
        // menghidupkan apa pun dan tidak perlu membuang apa pun.
        let mut tabs: Vec<Tab> = (0..500).map(|i| Tab::new(i, 0)).collect();
        tabs[0].state = TabState::Live;
        let acts = decide(&tabs, 0, 10, &GovernorConfig::default());
        assert!(acts.is_empty(), "{acts:?}");
    }

    #[test]
    fn over_live_discards_lru_first_and_protects() {
        let cfg = GovernorConfig {
            max_live: 3,
            ram_budget_mb: 0,
            suspend_after_secs: 30,
            discard_after_secs: 0,
        };
        let mut tabs = vec![
            live(1, 100, 100),
            live(2, 10, 100),
            live(3, 20, 100),
            live(4, 30, 100),
            live(5, 5, 100),
        ];
        tabs[4].pinned = true; // paling lama tetapi disematkan
        tabs[1].audible = true; // bersuara: dilindungi
        let acts = decide(&tabs, 1, 100, &cfg);
        // 5 live, batas 3 -> buang 2 LRU bebas: id3 (20) lalu id4 (30).
        assert_eq!(acts, vec![Action::Discard(3), Action::Discard(4)]);
    }

    #[test]
    fn ram_budget_discards_until_under_budget() {
        let cfg = GovernorConfig {
            max_live: 100,
            ram_budget_mb: 500,
            suspend_after_secs: 10_000,
            discard_after_secs: 0,
        };
        let tabs = vec![live(1, 100, 200), live(2, 10, 300), live(3, 20, 300)];
        let acts = decide(&tabs, 1, 100, &cfg);
        assert_eq!(acts, vec![Action::Discard(2)]); // 800-300=500 pas anggaran
    }

    #[test]
    fn dirty_form_suspends_but_never_discards() {
        let cfg = GovernorConfig {
            max_live: 1,
            ram_budget_mb: 0,
            suspend_after_secs: 0,
            discard_after_secs: 0,
        };
        let mut tabs = vec![live(1, 100, 100), live(2, 10, 100)];
        tabs[1].form_dirty = true;
        let acts = decide(&tabs, 1, 100, &cfg);
        assert_eq!(acts, vec![Action::Suspend(2)]);
    }

    #[test]
    fn idle_suspend_then_expire_discard() {
        let cfg = GovernorConfig::default();
        let tabs = vec![live(1, 1000, 100), live(2, 900, 100), live(3, 0, 100)];
        let acts = decide(&tabs, 1, 1000, &cfg);
        assert!(acts.contains(&Action::Suspend(2)));
        assert!(acts.contains(&Action::Discard(3))); // idle 1000 >= 600
    }

    #[test]
    fn apply_zeroes_discarded_memory() {
        let mut tabs = vec![live(1, 0, 250)];
        apply(&mut tabs, &[Action::Discard(1)]);
        assert_eq!(tabs[0].state, TabState::Discarded);
        assert_eq!(tabs[0].estimated_mb, 0);
    }
}
