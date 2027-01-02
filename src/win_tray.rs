//! SPDX-License-Identifier: GPL-3.0-or-later
//! Native notification-area preview. No Explorer injection or taskbar overlay.
use crate::win_icons as icons;
use quotahub::i18n::{self,tr,Language};
use quotahub::provider::{Provider, Slots};

// State kept for the provider that is not currently displayed.
#[derive(Default)]
struct Parked {
    snapshot: Option<Snapshot>,
    history: quotahub::history::History,
    scope: Option<String>,
    status: String,
    last_success: Option<Instant>,
    failures: u32,
    history_error: bool,
}
use quotahub::{model::{Snapshot, Window}, rpc, settings::Settings, alerts::{self,Notice}};
use std::{cell::RefCell, path::PathBuf, sync::mpsc::{self, Receiver, TryRecvError}, time::{Duration, Instant}};
use windows::{core::{w, PCWSTR}, Win32::{
    Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, POINT, WPARAM},
    System::{LibraryLoader::GetModuleHandleW, Threading::CreateMutexW},
    UI::{HiDpi::{GetDpiForSystem, GetSystemMetricsForDpi, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2},
        Shell::{Shell_NotifyIconW, NOTIFYICONDATAW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIF_SHOWTIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NIF_INFO, NIIF_INFO, NIIF_WARNING, NOTIFY_ICON_INFOTIP_FLAGS},
    Controls::Dialogs::{GetOpenFileNameW, OPENFILENAMEW, OFN_FILEMUSTEXIST, OFN_PATHMUSTEXIST},
        WindowsAndMessaging::*}}};

static MENU_OPEN: std::sync::atomic::AtomicBool=std::sync::atomic::AtomicBool::new(false);
const WM_TRAY: u32 = WM_APP + 1;
const TIMER: usize = 1;
const NOTIFY_UID:u32=103;
const NOTIFY_TIMER:usize=33;
const WM_UPDATE_PREPARED:u32=WM_APP+31;
const UIDS: [u32; 2] = [101, 102];
fn instance_mutex_name() -> windows::core::HSTRING {
    let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    let default = std::env::var_os("USERPROFILE").map(PathBuf::from).map(|p| p.join("AppData/Local"));
    if local.as_deref() == default.as_deref() {
        return windows::core::HSTRING::from("Local\\QuotaHub.Tray.Preview");
    }
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    local.unwrap_or_default().to_string_lossy().to_lowercase().hash(&mut hasher);
    windows::core::HSTRING::from(format!("Local\\QuotaHub.Tray.Preview.{:016x}", hasher.finish()))
}
/// Claude refreshes on a fixed 5-minute cadence. Codex keeps the user's refresh interval.
fn base_interval(settings: Settings) -> u64 {
    match settings.provider {
        Provider::Claude => quotahub::claude::REFRESH_SECS,
        Provider::Codex => settings.interval_secs,
    }
}

/// Codex keeps its existing retry curve. Claude retries from its refresh interval and doubles up to 30 minutes.
fn backoff_secs(provider: Provider, failures: u32) -> u64 {
    match provider {
        Provider::Codex => (60u64 * (1 << failures.min(4))).min(900),
        Provider::Claude => (quotahub::claude::REFRESH_SECS << failures.min(2)).min(quotahub::claude::MAX_BACKOFF_SECS),
    }
}

struct App {
    reset_config: quotahub::reset_alerts::Config,
    reset_next: Instant,
    reset_pending: Option<Receiver<(Vec<(usize,Vec<quotahub::reset_alerts::Message>)>,bool,Option<i64>)>>,
    reset_seen: quotahub::reset_alerts::Seen,
    local_resets: quotahub::local_reset::Tracker,
    reminder_sent: [Option<i64>;2],
    exe: Option<PathBuf>,
    pending: Option<Receiver<Result<Snapshot, String>>>,
    snapshot: Option<Snapshot>,
    history: quotahub::history::History,
    settings: Settings,
    scope: Option<String>,
    history_error: bool,
    notify_icon: Option<HICON>,
    last_success: Option<Instant>,
    panel_updated: Instant,
    next: Instant,
    failures: u32,
    poll_interval: u64,
    sample_cadence: u64,
    status: String,
    stale: bool,
    taskbar_created: u32,
    light: bool,
    #[cfg(feature="experimental-xaml")] bridge: crate::win_xaml::Bridge,
    xaml_ready: bool,
    startup: crate::win_startup::Context,
    startup_pending: Option<Receiver<bool>>,
    startup_error: bool,
    parked: Slots<Parked>,
    secondary_pending: Option<(Provider,Receiver<Result<Snapshot,String>>)>,
    secondary_next: Instant,
}
impl App {
    fn new(taskbar_created: u32) -> Self {
        let settings=Settings::load();
        i18n::set(settings.language);
        Self { reset_config:quotahub::reset_alerts::Config::load(), reset_next:Instant::now(), reset_pending:None, reset_seen:quotahub::reset_alerts::Seen::load(), local_resets:quotahub::local_reset::Tracker::load(), reminder_sent:[None;2], exe: rpc::find_codex(), pending: None, snapshot: None, history: Default::default(), settings,scope:None,history_error:false,notify_icon:None,last_success: None, panel_updated: Instant::now(),
            next: Instant::now(), failures: 0, poll_interval:base_interval(settings), sample_cadence:base_interval(settings), status: "Connecting...".into(), stale: false,
            taskbar_created, light: icons::taskbar_is_light(),
            #[cfg(feature="experimental-xaml")] bridge: crate::win_xaml::Bridge::new(), xaml_ready:false, startup:crate::win_startup::Context::new(), startup_pending:None, startup_error:false, parked:Default::default(), secondary_pending:None, secondary_next:Instant::now() }
    }
    fn seed_design_preview(&mut self) {
        let now=chrono::Utc::now().timestamp();
        let sample=|provider:Provider,five:i32,weekly:i32,credits:Option<u64>| Snapshot{scope:Some(format!("preview-{}",provider.name().to_lowercase())),fetched_at_unix:now,plan:Some(if provider==Provider::Codex{"ChatGPT Plus"}else{"Claude Pro"}.into()),five_hour:Some(Window{used_percent:100-five,remaining_percent:five,duration_minutes:300,reset_at_unix:Some(now+4*3600)}),weekly:Some(Window{used_percent:100-weekly,remaining_percent:weekly,duration_minutes:10080,reset_at_unix:Some(now+5*86400)}),available_reset_credits:credits};
        let variant=std::env::var("QUOTAHUB_PREVIEW_VARIANT").unwrap_or_default();
        let language=if std::env::var("QUOTAHUB_PREVIEW_LANGUAGE").is_ok_and(|value|value=="es"){i18n::Language::Spanish}else{i18n::Language::English};
        let mut settings=Settings{language,provider_widget:true,unified_hover:true,hover:true,hover_graphs:true,hover_resets:true,widget_visible:[true;2],green_indicator:false,red_indicator:true,widget_modes:if variant=="complete"||variant=="vertical"{[3;2]}else{[0;2]},..Settings::default()};
        i18n::set(settings.language);
        if std::env::args().any(|arg|arg=="--preview-graphs=off"){settings.hover_graphs=false;}
        if variant=="vertical"{settings.layout.set_grouped(true);}
        self.settings=settings;
        let codex=sample(Provider::Codex,8,52,Some(2));self.snapshot=Some(codex.clone());self.scope=codex.scope.clone();self.status="Connected".into();self.last_success=Some(Instant::now());
        // A full week of five-minute synthetic readings gives previews realistic
        // connected charts without touching the user's history or providers.
        for step in (0i64..=7*24*12).rev(){let age=step*300;let remaining=(52.0+age as f32/(7.*86400.)*48.).round().clamp(0.,100.)as i32;let snap=Snapshot{fetched_at_unix:now-age,weekly:Some(Window{used_percent:100-remaining,remaining_percent:remaining,duration_minutes:10080,reset_at_unix:Some(now+5*86400)}),..codex.clone()};self.history.record_with_cadence(&snap,300);}
        let claude=sample(Provider::Claude,31,84,None);let mut slot=Parked{snapshot:Some(claude.clone()),scope:claude.scope.clone(),status:"Connected".into(),..Default::default()};
        for step in (0i64..=7*24*12).rev(){let age=step*300;let remaining=(84.0+age as f32/(7.*86400.)*16.).round().clamp(0.,100.)as i32;let snap=Snapshot{fetched_at_unix:now-age,weekly:Some(Window{used_percent:100-remaining,remaining_percent:remaining,duration_minutes:10080,reset_at_unix:Some(now+5*86400)}),..claude.clone()};slot.history.record_with_cadence(&snap,300);}
        self.parked.park(Provider::Claude,slot);self.next=Instant::now()+Duration::from_secs(86400);
        if quotahub::reset_alerts::view().entries.is_empty(){let _=quotahub::reset_alerts::record_local(quotahub::reset_alerts::Entry{provider:0,message:"Reset anunciado\nCodex weekly window".into(),observed:now-3600});let _=quotahub::reset_alerts::record_local(quotahub::reset_alerts::Entry{provider:1,message:"Reset aplicado públicamente\nClaude weekly window".into(),observed:now-1800});}
        let _=quotahub::reset_alerts::record_local(quotahub::reset_alerts::Entry{provider:0,message:"Reset anunciado\nCodex weekly window".into(),observed:now-3600});
        let _=quotahub::reset_alerts::record_local(quotahub::reset_alerts::Entry{provider:1,message:"Reset aplicado públicamente\nClaude weekly window".into(),observed:now-1800});
    }
    fn start(&mut self) {
        if std::env::var_os("QUOTAHUB_DESIGN_PREVIEW").is_some(){return;}
        if self.pending.is_some() { return; }
        let (tx, rx) = mpsc::channel();
        match self.settings.provider {
            Provider::Codex => {
                self.exe = rpc::find_codex();
                let Some(exe) = self.exe.clone() else {
                    self.status = "Codex CLI not found. Set QUOTAHUB_CODEX_EXE to its full path.".into();
                    self.next = Instant::now() + Duration::from_secs(60);
                    return;
                };
                self.pending = Some(rx);
                std::thread::spawn(move || { let _ = tx.send(rpc::fetch(&exe)); });
            }
            Provider::Claude => {
                let exe = quotahub::claude::find_exe();
                self.pending = Some(rx);
                std::thread::spawn(move || { let _ = tx.send(quotahub::claude::fetch(exe.as_deref())); });
            }
        }
    }
    /// Switches the displayed provider. Each provider keeps its own cached state; the
    /// in-flight read of the previous provider is discarded so its result cannot land here.
    fn switch_provider(&mut self, to: Provider) {
        let from = self.settings.provider;
        if from == to { return; }
        let current_pending=self.pending.take();
        let other_pending=self.secondary_pending.take();
        self.pending=other_pending.filter(|(provider,_)|*provider==to).map(|(_,rx)|rx);
        self.secondary_pending=current_pending.map(|rx|(from,rx));
        self.secondary_next=if self.secondary_pending.is_some(){Instant::now()+Duration::from_secs(base_interval(Settings{provider:from,..self.settings}))}else{Instant::now()};
        self.parked.park(from, Parked {
            snapshot: self.snapshot.take(),
            history: std::mem::take(&mut self.history),
            scope: self.scope.take(),
            status: std::mem::take(&mut self.status),
            last_success: self.last_success.take(),
            failures: std::mem::take(&mut self.failures),
            history_error: std::mem::take(&mut self.history_error),
        });
        let restored = self.parked.restore(to).unwrap_or_default();
        self.snapshot = restored.snapshot;
        self.history = restored.history;
        self.scope = restored.scope;
        self.status = if restored.status.is_empty() { "Connecting...".into() } else { restored.status };
        self.last_success = restored.last_success;
        self.failures = restored.failures;
        self.history_error = restored.history_error;
        self.pending = None;
        self.stale = false;
        self.settings.provider = to;
        self.next = Instant::now();
    }
    fn provider_snapshot(&self,i:usize)->Option<&Snapshot> {
        let provider=if i==0 {Provider::Codex} else {Provider::Claude};
        if self.settings.provider==provider {self.snapshot.as_ref()} else {self.parked.get(provider)?.snapshot.as_ref()}
    }
    fn widget_values(&self)->Option<[[i32;2];2]> {
        if !self.settings.provider_widget {return None;}
        Some(std::array::from_fn(|i| {
            if !self.settings.widget_visible[i] {return [-2;2];}
            let Some(s)=self.provider_snapshot(i) else{return [-1;2]};
            if chrono::Utc::now().timestamp().saturating_sub(s.fetched_at_unix)>self.settings.interval_secs.max(300) as i64*3 {return [-1;2];}
            [s.five_hour.as_ref().map_or(-1,|w|w.remaining_percent),s.weekly.as_ref().map_or(-1,|w|w.remaining_percent)]
        }))
    }
    fn reset_indicator(&self)->[bool;2] {
        std::array::from_fn(|i| self.settings.provider_widget && self.settings.widget_reset_indicator &&
            quotahub::reset_alerts::view().entries.iter().any(|e| e.provider==i && crate::win_card::upcoming(e,chrono::Utc::now().timestamp())))
    }
    fn secondary_tick(&mut self,hwnd:HWND)->bool {
        let other=if self.settings.provider==Provider::Codex {Provider::Claude} else {Provider::Codex};
        let i=other.index();
        let needed=(self.settings.provider_widget && self.settings.widget_visible[i]) ||
            (self.settings.unified_hover && self.settings.hover_providers[i]) || self.reset_config.enabled || crate::win_panel::is_open();
        if !needed {self.secondary_pending=None;self.secondary_next=Instant::now();return false;}
        let result=self.secondary_pending.as_ref().and_then(|(_,rx)| match rx.try_recv(){
            Ok(r)=>Some(r),Err(TryRecvError::Disconnected)=>Some(Err("Quota worker stopped".into())),Err(TryRecvError::Empty)=>None});
        let mut changed=false;
        if let Some(result)=result {
            self.secondary_pending=None;
            let slot=self.parked.restore(other).unwrap_or_default();
            let mut slot=slot;
            let delay=match result {
                Ok(snapshot)=>{
                    self.record_local_resets(hwnd,other.index(),&snapshot);
                    if slot.scope!=snapshot.scope {
                        slot.history=if self.settings.keep_history {snapshot.scope.as_deref().map(|scope|quotahub::history::History::load(scope,snapshot.fetched_at_unix)).unwrap_or_default()}else{Default::default()};
                        slot.scope=snapshot.scope.clone();
                    }
                    slot.history.record_with_cadence(&snapshot,base_interval(Settings{provider:other,..self.settings}));
                    if self.settings.keep_history {if let Some(scope)=slot.scope.as_deref(){slot.history_error=slot.history.save(scope).is_err();}}
                    slot.snapshot=Some(snapshot);slot.failures=0;slot.status="Connected".into();
                    base_interval(Settings{provider:other,..self.settings})
                },
                Err(e)=>{if e.starts_with("Not signed in")||e.starts_with("ChatGPT account required"){slot.snapshot=None;slot.history=Default::default();slot.scope=None;}slot.status=e;slot.failures=slot.failures.saturating_add(1);backoff_secs(other,slot.failures)}
            };
            self.parked.park(other,slot);self.secondary_next=Instant::now()+Duration::from_secs(delay);changed=true;
        }
        if self.secondary_pending.is_none() && Instant::now()>=self.secondary_next {
            let (tx,rx)=mpsc::channel();
            self.secondary_pending=Some((other,rx));
            std::thread::spawn(move||{
                let result=match other {
                    Provider::Codex=>rpc::find_codex().ok_or_else(||"Codex CLI not found".to_owned()).and_then(|p|rpc::fetch(&p)),
                    Provider::Claude=>{let exe=quotahub::claude::find_exe();quotahub::claude::fetch(exe.as_deref())}
                };let _=tx.send(result);
            });
        }
        changed
    }
    fn window(&self, index: usize) -> Option<&Window> {
        // Claude keeps its last valid values visible and marks them stale; Codex hides them as before.
        if self.stale && self.settings.provider != Provider::Claude { return None; }
        let s = self.snapshot.as_ref()?;
        let w = if index == 0 { s.five_hour.as_ref() } else { s.weekly.as_ref() };
        if self.settings.provider == Provider::Claude {
            quotahub::claude::current_window(w, chrono::Utc::now().timestamp())
        } else { w }
    }
    fn tick(&mut self, hwnd: HWND) {
        if std::env::var_os("QUOTAHUB_DESIGN_PREVIEW").is_some(){return;}
        self.reset_tick(hwnd);
        let mut changed = self.secondary_tick(hwnd);
        if let Some(result)=self.startup_pending.as_ref().and_then(|rx|match rx.try_recv(){Ok(v)=>Some(v),Err(TryRecvError::Disconnected)=>Some(false),Err(TryRecvError::Empty)=>None}){self.startup_pending=None;self.startup_error=!result;changed=true;}
        let result = self.pending.as_ref().and_then(|rx| match rx.try_recv() {
            Ok(r) => Some(r), Err(TryRecvError::Disconnected) => Some(Err("Quota worker stopped".into())),
            Err(TryRecvError::Empty) => None,
        });
        let completed=result.is_some();
        if let Some(result) = result {
            self.pending = None;
            match result {
                Ok(s) => {
                    let same = s.scope.is_some() && self.scope == s.scope;
                    if !same { self.history=if self.settings.keep_history {s.scope.as_deref().map(|scope|quotahub::history::History::load(scope,s.fetched_at_unix)).unwrap_or_default()}else{Default::default()};self.scope=s.scope.clone(); }
                    if same { if let Some(old)=self.snapshot.as_ref() {let notices=alerts::compare(old,&s,self.settings);self.notify(hwnd,&notices,&s);} }
                    self.record_local_resets(hwnd,self.settings.provider.index(),&s);
                    self.history.record_with_cadence(&s,self.sample_cadence);
                    self.sample_cadence=self.poll_interval;
                    self.history_error=self.settings.keep_history&&self.scope.as_deref().is_some_and(|scope|self.history.save(scope).is_err());
                    self.snapshot = Some(s); self.last_success = Some(Instant::now());
                    self.status = "Connected".into(); self.failures = 0; self.next = Instant::now() + Duration::from_secs(self.poll_interval); }
                Err(e) => { if e.starts_with("Not signed in")||e.starts_with("ChatGPT account required"){self.snapshot=None;self.scope=None;self.history=Default::default();self.last_success=None;} self.status = e; self.failures = self.failures.saturating_add(1);
                    self.next = Instant::now() + Duration::from_secs(backoff_secs(self.settings.provider, self.failures)); }
            }
            changed = true;
        }
        let now=Instant::now();
        let unix=chrono::Utc::now().timestamp();
        let near_reset=self.snapshot.as_ref().is_some_and(|s|[s.five_hour.as_ref(),s.weekly.as_ref()].into_iter().flatten().any(|w|w.reset_at_unix.is_some_and(|r|(0..=300).contains(&r.saturating_sub(unix)))));
        let target=quotahub::polling::interval(base_interval(self.settings),self.settings.adaptive_refresh,
            if self.settings.adaptive_refresh{idle_ms()}else{None},crate::win_panel::is_open(),near_reset);
        if target!=self.poll_interval {
            let blocked=self.pending.is_some()||self.failures>0;
            self.next=if completed && !blocked && self.next>now {now+Duration::from_secs(target)} else {
                quotahub::polling::deadline(now,self.next,self.last_success,self.poll_interval,target,blocked)
            };
            self.poll_interval=target;
            self.sample_cadence=self.sample_cadence.max(target);
            changed=true;
        }
        if self.pending.is_none() && Instant::now() >= self.next {
            self.start(); changed = true;
        }
        let stale = self.last_success.is_some_and(|t| t.elapsed() >= Duration::from_secs(((if self.failures>0{self.settings.interval_secs}else{self.poll_interval})*3).max(180)));
        let light = icons::taskbar_is_light();
        if stale != self.stale || light != self.light { changed = true; }
        self.stale = stale; self.light = light;
        #[cfg(feature="experimental-xaml")]
        {
            let levels=[self.window(0).map_or(-1,|w|w.remaining_percent),self.window(1).map_or(-1,|w|w.remaining_percent)];
            let ready={let values=self.widget_values();let indicator=self.reset_indicator();self.bridge.ready(hwnd,levels,self.light,self.settings,values,indicator)};
            if ready != self.xaml_ready { self.xaml_ready=ready; changed=true; if !ready { self.bridge.set_hover(None); crate::win_panel::hide_hover(hwnd); } }
        }
        if changed { self.sync_icons(hwnd); }
        if crate::win_panel::is_open() && (changed || self.panel_updated.elapsed() >= Duration::from_secs(15)) {
            self.update_panel();
            self.panel_updated=Instant::now();
        }
    }
    #[cfg(feature="experimental-xaml")]
    fn refresh_surface(&mut self, hwnd:HWND) {
        let levels=[self.window(0).map_or(-1,|w|w.remaining_percent),self.window(1).map_or(-1,|w|w.remaining_percent)];
        let ready={let values=self.widget_values();let indicator=self.reset_indicator();self.bridge.ready(hwnd,levels,self.light,self.settings,values,indicator)};
        if self.xaml_ready!=ready{self.xaml_ready=ready;self.sync_icons(hwnd);if !ready{self.bridge.set_hover(None);crate::win_panel::hide_hover(hwnd);}}
    }
    #[cfg(feature="experimental-xaml")]
    fn input_hover(&mut self,hwnd:HWND,item:usize,center:Option<i32>){
        if !self.xaml_ready||self.bridge.animating()||item>=2||MENU_OPEN.load(std::sync::atomic::Ordering::Relaxed){return;}
        let target=self.bridge.target_rect(item,center);
        if self.bridge.set_hover(Some(item)){self.refresh_surface(hwnd);}
        let index=self.settings.layout.order()[item];if (self.settings.provider_widget || self.settings.unified_hover) && self.settings.hover || (!self.settings.provider_widget && !self.settings.unified_hover && self.settings.hover_for(index)){if let Some(r)=target{if crate::win_panel::hover_enter(hwnd,index,r){self.update_panel();}}}else{crate::win_panel::hide_hover(hwnd);}
    }
    #[cfg(feature="experimental-xaml")]
    fn clear_plate(&mut self,hwnd:HWND){if self.bridge.set_hover(None){self.refresh_surface(hwnd);}}
    #[cfg(feature="experimental-xaml")]
    fn save_layout(&mut self,hwnd:HWND){crate::win_panel::hide_hover(hwnd);self.bridge.set_hover(None);if self.settings.save().is_err(){self.history_error=true;}self.refresh_surface(hwnd);self.update_panel();}
    fn tip(&self, i: usize) -> String {
        let provider = self.settings.provider.name();
        let label = if i == 0 { format!("{provider} 5h") } else { format!("{provider} 7d") };
        match self.window(i) {
            Some(w) => format!("{label}: {}% {}\n{} {}{}", if self.settings.used_for(i){w.used_percent}else{w.remaining_percent},tr(if self.settings.used_for(i){"used"}else{"left"}), tr("Resets:"), w.reset_local(),
                if self.stale { format!("\n{}",tr("Data stale; refresh needed")) } else if self.status == "Connected" { String::new() } else { format!("\n{}",tr("Last known value")) }),
            None => format!("{label}: {}\n{}",tr("unavailable"),tr(if self.stale { "Data stale; refresh needed" } else { &self.status })),
        }
    }
    fn sync_icons(&self, hwnd: HWND) {
        if self.xaml_ready {
            unsafe { for uid in UIDS { let _=Shell_NotifyIconW(NIM_DELETE,&data(hwnd,uid)); } }
            return;
        }
        let size = unsafe { GetSystemMetricsForDpi(SM_CXSMICON, GetDpiForSystem()) }.clamp(16, 64);
        for (i, uid) in UIDS.iter().copied().enumerate() {
            let values=self.widget_values();
            if values.is_some_and(|v|v[i]==[-2;2]) {unsafe{let _=Shell_NotifyIconW(NIM_DELETE,&data(hwnd,uid));}continue;}
            let level = if let Some(v)=values {v[i].into_iter().filter(|n|*n>=0).min().unwrap_or(-1)} else {self.window(i).map(|w| w.remaining_percent).unwrap_or(-1)};
            let text = if let Some(v)=values {
                let fmt=|n:i32|if n<0 {"-".to_owned()}else{n.to_string()};
                let label=if i==0 {"C"}else{"Cl"};
                let value=match self.settings.widget_modes[i] {0=>fmt(v[i][0]),1=>fmt(v[i][1]),2=>fmt(level),_=>format!("{}/{}",fmt(v[i][0]),fmt(v[i][1]))};
                format!("{label} {value}")
            } else if level < 0 { "-".into() } else if self.settings.used_for(i) {(100-level).to_string()} else { level.to_string() };
            let thresholds=[self.settings.threshold_for(0),self.settings.threshold_for(1)];
            let color=values.map(|v|crate::win_card::widget_value_color(v[i],self.settings.widget_modes[i],self.light,thresholds,self.settings.green_indicator,self.settings.red_indicator))
                .unwrap_or_else(||crate::win_card::taskbar_value_color(level,self.light,self.settings.threshold_for(i),self.settings.green_indicator,self.settings.red_indicator));
            let Some(icon) = icons::number_icon(&text, color, if level>=0&&self.settings.used_for(i){100-level}else{level}, size, self.light) else { continue; };
            let mut d = data(hwnd, uid);
            d.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP;
            d.hIcon = icon; d.uCallbackMessage = WM_TRAY;
            let tip=if let Some(v)=values {
                let name=if i==0 {"Codex"}else{"Claude"};
                format!("{name} · 5h: {} · 7d: {}",if v[i][0]<0 {"-".into()}else{format!("{}%",v[i][0])},if v[i][1]<0 {"-".into()}else{format!("{}%",v[i][1])})
            }else{self.tip(i)};
            icons::fill_wide(&mut d.szTip, &tip);
            unsafe {
                if !Shell_NotifyIconW(NIM_MODIFY, &d).as_bool() { let _ = Shell_NotifyIconW(NIM_ADD, &d); }
                let _ = DestroyIcon(icon);
            }
        }
    }
    fn update_panel(&self) {
        let snapshots=std::array::from_fn(|i|self.provider_snapshot(i).cloned());
        let points=std::array::from_fn(|i|{
            let p=if i==0 {Provider::Codex}else{Provider::Claude};
            if p==self.settings.provider {self.history.shared_points()} else {self.parked.get(p).map(|s|s.history.shared_points()).unwrap_or_default()}
        });
        crate::win_panel::provider_data(snapshots,points);
        crate::win_panel::update(self.snapshot.clone(), self.status.clone(), self.stale, self.pending.is_some(), self.xaml_ready, self.history.shared_points(),self.settings,self.scope.is_some(),self.history_error,self.startup.view(self.startup_pending.is_some(),self.startup_error));
    }

    fn reset_tick(&mut self, hwnd:HWND) {
        use quotahub::reset_alerts::{messages,valid_topic};

        if let Some(result)=self.reset_pending.as_ref().and_then(|r| match r.try_recv() {
            Ok(v)=>Some(v),Err(TryRecvError::Disconnected)=>Some((Vec::new(),false,None)),Err(TryRecvError::Empty)=>None
        }) {
            self.reset_pending=None;
            let (result,connected,heartbeat)=result;
            quotahub::reset_alerts::checked(connected,heartbeat,&result);
            self.update_panel();
            for (provider, batch) in result {
                for message in self.reset_seen.accept(provider,batch) {
                    if message.is_local_delivery_echo(){continue;}
                    let Some(kind)=message.notification_kind() else {continue;};
                    let local_already_notified=message.is_public_applied() && quotahub::reset_alerts::view().entries.iter().any(|e|e.provider==provider&&e.observed>0&&e.observed.saturating_add(6*3600)>=chrono::Utc::now().timestamp()&&e.is_local_account_event());
                    let event_key=format!("relay:{provider}:{}",message.id);
                    if self.reset_config.enabled && !self.reset_config.disabled[provider] && !message.is_local_account_event() && !local_already_notified && self.settings.notifications.allows(kind,quotahub::notification::Channel::Windows) && self.reset_seen.claim_delivery(&event_key,quotahub::reset_alerts::DeliveryChannel::Windows) && self.reset_seen.save().is_ok() {
                        self.reset_balloon(hwnd,provider,message.message.as_deref().unwrap_or("Reset announcement"));
                    }
                }
                let _=self.reset_seen.save();
            }
        }
        if self.reset_config.reminders {
            if let Some(s)=self.snapshot.as_ref() {
                let now=chrono::Utc::now().timestamp();
                let times=[s.five_hour.as_ref().and_then(|w|w.reset_at_unix),s.weekly.as_ref().and_then(|w|w.reset_at_unix)];
                for (i,reset) in times.into_iter().enumerate() {
                    if let Some(t)=reset.filter(|t|(1..=60).contains(&t.saturating_sub(now))) {
                        if self.reminder_sent[i]!=Some(t) {
                            self.reminder_sent[i]=Some(t);
                            let provider=if self.settings.provider==Provider::Codex{0}else{1};
                            self.reset_balloon(hwnd,provider,if i==0{"5-hour limit resets in less than a minute"}else{"Weekly limit resets in less than a minute"});
                        }
                    }
                }
            }
        }
        if !self.reset_config.enabled || self.reset_pending.is_some() || Instant::now()<self.reset_next {return;}
        self.reset_next=Instant::now()+Duration::from_secs(300);
        let cfg=self.reset_config.clone();
        let (tx,rx)=mpsc::channel();
        self.reset_pending=Some(rx);
        std::thread::spawn(move||{
            let mut batches=Vec::new();
            let mut connected=false;
            let mut heartbeat=None;
            if cfg.public_feed {
                for i in 0..2 {
                    if let Ok(data)=quotahub::update::public_status(i) {
                        batches.push((i,quotahub::reset_alerts::status_messages(&data,i)));
                    }
                }
            }
            for (i,topic) in cfg.topics.iter().enumerate() {
                if let Some(topic)=topic.as_deref().filter(|s|valid_topic(s)) {
                    let url=format!("https://ntfy.sh/{topic}/json?poll=1&since=all");
                    if let Ok(data)=quotahub::update::reset_feed_get(&url) {connected=true;batches.push((i,messages(&data)));}
                }
            }
            if let Some(topic)=cfg.heartbeat_topic.as_deref().filter(|s|valid_topic(s)) {
                let url=format!("https://ntfy.sh/{topic}/json?poll=1&since=15m");
                if let Ok(data)=quotahub::update::reset_feed_get(&url) {
                    heartbeat=String::from_utf8_lossy(&data).lines().filter_map(|line|
                        serde_json::from_str::<serde_json::Value>(line).ok()).filter(|v|v["event"]=="message")
                        .filter_map(|v|v["time"].as_i64()).max();
                }
            }
            let mut merged=[Vec::new(),Vec::new()];
            for (provider,mut messages) in batches {
                for message in &mut messages {
                    if !message.id.starts_with("status:") {message.id=format!("ntfy:{}",message.id);}
                }
                merged[provider].extend(messages);
            }
            let _=tx.send((merged.into_iter().enumerate().map(|(i,m)|(i,m)).collect(),connected,heartbeat));
        });
    }
    fn reset_balloon(&mut self,hwnd:HWND,provider:usize,message:&str) {
        play_reset_sound(provider);
        let entry=quotahub::reset_alerts::Entry{provider,message:message.into(),observed:0};
        if let Err(error)=reset_toast(provider,message,entry.url(),entry.announced_at()) {
            eprintln!("Reset toast failed: {error}");
        }
        let _=hwnd;
    }
    fn record_local_resets(&mut self,hwnd:HWND,provider:usize,snapshot:&Snapshot) {
        let public=quotahub::reset_alerts::view().entries;
        let events=self.local_resets.observe(provider,snapshot,&public);
        for event in events {
            let message=quotahub::local_reset::event_message(&event);
            let entry=quotahub::reset_alerts::Entry{provider,message:message.clone(),observed:event.detected_at};
            if quotahub::reset_alerts::record_local(entry).is_err(){self.history_error=true;}
            let public_already_notified=event.classification==quotahub::local_reset::Classification::ExtraordinaryApplied &&
                quotahub::local_reset::public_application_already_notified(&public,provider,event.detected_at);
            let kind=match event.classification {
                quotahub::local_reset::Classification::ExtraordinaryApplied=>Some(quotahub::notification::EventKind::ExtraordinaryApplied),
                quotahub::local_reset::Classification::ManualReset|quotahub::local_reset::Classification::BankedResetAccumulated=>Some(quotahub::notification::EventKind::BankedReset),
                _=>None,
            };
            if let Some(kind)=kind {
                let suppress=event.classification==quotahub::local_reset::Classification::ExtraordinaryApplied&&public_already_notified;
                let windows=self.settings.notifications.allows(kind,quotahub::notification::Channel::Windows)&&!suppress&&self.reset_seen.claim_delivery(&event.id,quotahub::reset_alerts::DeliveryChannel::Windows);
                let mobile=self.settings.notifications.allows(kind,quotahub::notification::Channel::Mobile)&&!suppress&&self.reset_config.enabled&&!self.reset_config.disabled[provider]&&self.reset_config.topics[provider].as_deref().is_some_and(quotahub::reset_alerts::valid_topic)&&self.reset_seen.claim_delivery(&event.id,quotahub::reset_alerts::DeliveryChannel::Mobile);
                if (windows||mobile)&&self.reset_seen.save().is_err(){self.history_error=true;}else{
                    if windows{self.reset_balloon(hwnd,provider,&message);}
                    if mobile {if let (Some(topic),Some((_,body)))=(self.reset_config.topics[provider].as_deref(),quotahub::local_reset::notification_content(&event)){let topic=topic.to_owned();let title=format!("{} - {}",if provider==0{"Codex"}else{"Claude"},if event.classification==quotahub::local_reset::Classification::ManualReset{"Banked reset used"}else if event.classification==quotahub::local_reset::Classification::BankedResetAccumulated{"Banked reset credit available"}else{"Extraordinary reset applied"});std::thread::spawn(move||{if let Err(error)=quotahub::update::publish_reset_ntfy(&topic,&title,&body,provider){eprintln!("Mobile reset notification failed: {error}");}});}}
                }
            }
        }
        if self.local_resets.save().is_err(){self.history_error=true;}
    }
    fn end_notify(&mut self,hwnd:HWND){unsafe{let _=KillTimer(Some(hwnd),NOTIFY_TIMER);let _=Shell_NotifyIconW(NIM_DELETE,&data(hwnd,NOTIFY_UID));if let Some(icon)=self.notify_icon.take(){let _=DestroyIcon(icon);}}}
    fn notify(&mut self,hwnd:HWND,notices:&[Notice],snapshot:&Snapshot){
        if notices.is_empty(){return;}
        let provider=self.settings.provider.index();let brand=self.settings.provider.name();
        let mut windows_lines=Vec::new();let mut mobile=Vec::<(String,String,String)>::new();let mut warning=false;let mut renewed=false;let mut claimed=false;
        for n in notices {let (i,value,is_renewal)=match *n{Notice::Low(i,v)=>(i,v,false),Notice::Renewed(i)=>(i,0,true)};
            let event=if is_renewal{if i==0{quotahub::notification::EventKind::OrdinaryFiveHour}else{quotahub::notification::EventKind::OrdinaryWeekly}}else{quotahub::notification::EventKind::LowQuota};
            let window=if i==0{snapshot.five_hour.as_ref()}else{snapshot.weekly.as_ref()};let reset_at=window.and_then(|w|w.reset_at_unix).unwrap_or_default();
            let line=if is_renewal{format!("{} · {} · {}",tr(if i==0{"5-hour limit"}else{"Weekly limit"}),tr("Ordinary renewal"),tr("Confirmed in account"))}else{format!("{}: {value}% {}",tr(if i==0{"5-hour limit"}else{"Weekly limit"}),tr("remaining"))};
            let event_key=format!("account:{provider}:{}:{i}:{reset_at}",snapshot.scope.as_deref().unwrap_or(""));
            if self.settings.notifications.allows(event,quotahub::notification::Channel::Windows)&&self.reset_seen.claim_delivery(&event_key,quotahub::reset_alerts::DeliveryChannel::Windows){windows_lines.push(line.clone());claimed=true;warning|=!is_renewal;renewed|=is_renewal;}
            if self.settings.notifications.allows(event,quotahub::notification::Channel::Mobile)&&self.reset_config.enabled&&!self.reset_config.disabled[provider] {
                if let Some(topic)=self.reset_config.topics[provider].as_deref().filter(|s|quotahub::reset_alerts::valid_topic(s)) {
                    if self.reset_seen.claim_delivery(&event_key,quotahub::reset_alerts::DeliveryChannel::Mobile){let state=if is_renewal{tr("Ordinary renewal")}else{tr("Low quota warning")};mobile.push((topic.to_owned(),format!("{brand} - {state}"),line));claimed=true;}
                }
            }
        }
        if claimed&&self.reset_seen.save().is_err(){eprintln!("Could not persist notification deduplication state");return;}
        if !windows_lines.is_empty(){
            let state=if renewed&&!warning{tr("Ordinary renewal")}else if warning&&!renewed{tr("Low quota warning")}else{tr("Quota update")};
            let message=format!("{brand} — {state}.\n{}",windows_lines.join("\n"));
            if reset_toast(provider,&message,None,None).is_ok(){self.end_notify(hwnd);}else{
                let level=notices.iter().filter_map(|n|if let Notice::Low(_,v)=n{Some(*v)}else{None}).min().unwrap_or(100);
                let flags:NOTIFY_ICON_INFOTIP_FLAGS=if warning{NIIF_WARNING}else{NIIF_INFO};
                if let Some(icon)=icons::number_icon(&level.to_string(),icons::rgb(100,180,240),level,24,self.light){self.end_notify(hwnd);let mut d=data(hwnd,NOTIFY_UID);d.uFlags=NIF_ICON|NIF_MESSAGE|NIF_TIP|NIF_INFO;d.uCallbackMessage=WM_TRAY;d.hIcon=icon;d.dwInfoFlags=flags;icons::fill_wide(&mut d.szTip,"QuotaHub");icons::fill_wide(&mut d.szInfoTitle,&format!("QuotaHub · {brand}"));icons::fill_wide(&mut d.szInfo,&windows_lines.join("\n"));unsafe{if Shell_NotifyIconW(NIM_ADD,&d).as_bool(){self.notify_icon=Some(icon);SetTimer(Some(hwnd),NOTIFY_TIMER,60000,None);}else{let _=DestroyIcon(icon);}}}
            }
        }
        for (topic,title,body) in mobile{std::thread::spawn(move||{if let Err(error)=quotahub::update::publish_reset_ntfy(&topic,&title,&body,provider){eprintln!("Mobile quota notification failed: {error}");}});}
    }
    fn change_setting(&mut self,hwnd:HWND,cmd:u32){
    if (200..=501).contains(&cmd) {
        use quotahub::reset_alerts::Config;
        let mut cfg=Config::load();
        match cmd {
            300..=400=>cfg.volumes[0]=Some((cmd-300)as u8),
            401..=501=>cfg.volumes[1]=Some((cmd-401)as u8),
            208|209=>cfg.disabled[(cmd-208)as usize]=!cfg.disabled[(cmd-208)as usize],
            213|214=>{quotahub::reset_alerts::history_page(if cmd==213{1}else{-1});self.update_panel();return;},
            210..=212=>{
                let v=quotahub::reset_alerts::view();
                if let Some(url)=v.entries.iter().rev().nth(v.page*3+(cmd-210)as usize).and_then(|e|e.url()) {
                    let wide:Vec<u16>=url.encode_utf16().chain(Some(0)).collect();
                    unsafe {let _=windows::Win32::UI::Shell::ShellExecuteW(Some(hwnd),w!("open"),windows::core::PCWSTR(wide.as_ptr()),None,None,SW_SHOWNORMAL);}
                }
                return;
            }
            207=>cfg.public_feed=!cfg.public_feed,
            200=>cfg.enabled=!cfg.enabled,
            201=>cfg.reminders=!cfg.reminders,
            202|203=>{if let Some(path)=browse_reset_file(hwnd,false){cfg.sounds[(cmd-202)as usize]=Some(path.to_string_lossy().into_owned());}},
            204|205=>{self.reset_balloon(hwnd,(cmd-204)as usize,"Test notification from QuotaHub");return;},
            206=>{if let Some(path)=browse_reset_file(hwnd,true){
                if let Some(import)=quotahub::settings::read_json::<Config>(&path) {
                    if import.topics.iter().flatten().all(|s|quotahub::reset_alerts::valid_topic(s)) && import.topics.iter().any(Option::is_some) {cfg.topics=import.topics;}
                    else {unsafe{let _=MessageBoxW(Some(hwnd),w!("Invalid relay topics"),w!("QuotaHub"),MB_OK|MB_ICONERROR);}}
                }
            }},
            _=>{}
        }
        if cfg.save().is_err(){unsafe{let _=MessageBoxW(Some(hwnd),w!("Could not save reset settings"),w!("QuotaHub"),MB_OK|MB_ICONERROR);}}
        self.reset_config=cfg;self.reset_next=Instant::now();self.update_panel();return;
    }if (540..=559).contains(&cmd) {
        match cmd {
            540=>self.settings.provider_widget=!self.settings.provider_widget,
            541=>self.settings.unified_hover=!self.settings.unified_hover,
            542=>self.settings.toggle_hover_graphs(),
            543=>self.settings.hover_resets=!self.settings.hover_resets,
            544=>self.settings.widget_reset_indicator=!self.settings.widget_reset_indicator,
            545..=546=>{let i=(cmd-545)as usize;self.settings.widget_visible[i]=!self.settings.widget_visible[i];},
            547..=548=>{let i=(cmd-547)as usize;self.settings.hover_providers[i]=!self.settings.hover_providers[i];},
            550..=557=>{let i=((cmd-550)/4)as usize;self.settings.widget_modes[i]=((cmd-550)%4)as u8;},
            558=>self.settings.green_indicator=!self.settings.green_indicator,
            559=>self.settings.red_indicator=!self.settings.red_indicator,
            _=>return
        }
        crate::win_panel::hide_hover(hwnd);
        #[cfg(feature="experimental-xaml")] {self.bridge.set_hover(None);self.refresh_surface(hwnd);}
        if self.settings.save().is_err(){self.history_error=true;}self.sync_icons(hwnd);self.tick(hwnd);self.update_panel();return;
    }if cmd==quotahub::monitor::COMMAND{if let Some(next)=crate::win_monitor::next(self.settings.dashboard_display){self.settings.dashboard_display=next;if self.settings.save().is_err(){self.history_error=true;}self.update_panel();}return;}if cmd==quotahub::startup::COMMAND{let Some(desired)=self.startup.view(self.startup_pending.is_some(),false).desired()else{return;};let context=self.startup.clone();let (tx,rx)=mpsc::channel();self.startup_pending=Some(rx);self.startup_error=false;std::thread::spawn(move||{let _=tx.send(context.set(desired));});self.update_panel();return;}match cmd{80|81=>self.switch_provider(if cmd==80{Provider::Codex}else{Provider::Claude}),70|71=>{self.settings.language=if cmd==70{Language::English}else{Language::Spanish};i18n::set(self.settings.language);crate::win_panel::hide_hover(hwnd);},10=>self.settings.show_used=!self.settings.show_used,11=>{self.settings.hover=!self.settings.hover;if !self.settings.hover{crate::win_panel::hide_hover(hwnd);}},12=>{self.settings.keep_history=!self.settings.keep_history;if self.settings.keep_history{if let Some(scope)=self.scope.as_deref(){self.history_error=self.history.save(scope).is_err();}}},13=>self.settings.alerts=!self.settings.alerts,14=>self.settings.reset_alerts=!self.settings.reset_alerts,15=>{self.settings.animations=!self.settings.animations;crate::win_panel::hide_hover(hwnd);},20..=23=>{self.settings.interval_secs=[30,60,120,300][(cmd-20)as usize];},24=>{self.settings.adaptive_refresh=!self.settings.adaptive_refresh;},25..=27=>self.settings.threshold=[5,10,25][(cmd-25)as usize],30=>{self.history=Default::default();self.history_error=quotahub::history::History::clear_saved().is_err();},40=>self.settings.layout.set_grouped(false),41=>self.settings.layout.set_grouped(true),42=>self.settings.layout.set_individual(),43=>self.settings.layout.icons=!self.settings.layout.icons,44=>self.settings.layout.reverse=!self.settings.layout.reverse,45=>self.settings.layout.unlocked=!self.settings.layout.unlocked,52=>self.settings.layout.toggle_central_position(),46=>self.settings.layout.reset_position(),47=>{self.settings.layout.central_position=false;self.settings.layout.after_batteryhub();},53=>self.settings.layout.after_tray_chevron(),48=>self.settings.layout.icons=true,49=>self.settings.layout.icons=false,50=>self.settings.show_used=false,51=>self.settings.show_used=true,600..=613=>{if !self.settings.notifications.toggle(cmd){return;}},1001..=1201=>{let n=cmd-1000;let(i,value)=if n<=100{(0,n)}else if (102..=201).contains(&n){(1,n-101)}else{return;};if !(1..=100).contains(&value){return;}self.settings.counters[i].threshold=Some(value as i32);},100..=131=>{if !self.settings.counter_command(cmd){return;}},_=>return}if (40..=53).contains(&cmd)||(100..=131).contains(&cmd){crate::win_panel::hide_hover(hwnd);#[cfg(feature="experimental-xaml")] {self.bridge.set_hover(None);}}if self.settings.save().is_err(){self.history_error=true;}self.sync_icons(hwnd);self.tick(hwnd);self.update_panel();}
}
// Only the elapsed time since session input is read, never keys or mouse contents.
fn idle_ms()->Option<u32>{
    use windows::Win32::{UI::Input::KeyboardAndMouse::{GetLastInputInfo,LASTINPUTINFO},System::SystemInformation::GetTickCount};
    let mut info=LASTINPUTINFO{cbSize:size_of::<LASTINPUTINFO>() as u32,dwTime:0};
    unsafe { if !GetLastInputInfo(&mut info).as_bool(){return None;} let elapsed=GetTickCount().wrapping_sub(info.dwTime); (elapsed<0x8000_0000).then_some(elapsed) }
}
fn data(hwnd: HWND, uid: u32) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: hwnd, uID: uid, ..Default::default() }
}
thread_local! { static APP: RefCell<Option<App>> = const { RefCell::new(None) }; }
fn with_app(f: impl FnOnce(&mut App)) { APP.with(|a| { if let Ok(mut slot) = a.try_borrow_mut() { if let Some(app) = slot.as_mut() { f(app); } } }); }
fn open_usage(hwnd:HWND){unsafe{
 let mut provider=Provider::Codex;with_app(|a|provider=a.settings.provider);
 let (url,msg)=if provider==Provider::Claude{(w!("https://claude.ai/settings/usage"),"Could not open the usage page. Visit claude.ai/settings/usage in your browser.")}else{(w!("https://chatgpt.com/settings/usage?tab=overview"),"Could not open the usage page. Visit chatgpt.com/settings/usage in your browser.")};
 let r=windows::Win32::UI::Shell::ShellExecuteW(Some(hwnd),w!("open"),url,None,None,SW_SHOWNORMAL);
 if r.0 as isize<=32{let _=MessageBoxW(Some(hwnd),&windows::core::HSTRING::from(tr(msg)),w!("QuotaHub"),MB_OK|MB_ICONWARNING);}
}}
fn show_panel(hwnd: HWND) {
    crate::win_panel::show(hwnd);
    with_app(|a| a.update_panel());
}
const CONTEXT_MENU_ITEMS:[(u32,&str,char);5]=[
    (1,"Dashboard",crate::win_menu::glyph::DASHBOARD),
    (2,"Refresh quotas",crate::win_menu::glyph::REFRESH),
    (69,"Reset Alerts",crate::win_menu::glyph::BELL),
    (66,"Settings",crate::win_menu::glyph::SETTINGS),
    (3,"Exit QuotaHub",crate::win_menu::glyph::EXIT),
];
fn context_settings_page(id:u32)->Option<usize>{match id{66=>Some(3),69=>Some(6),_=>None}}
fn menu(hwnd: HWND) {
    use crate::win_menu as m;
    unsafe {
        crate::win_panel::hide_hover(hwnd);
        #[cfg(feature="experimental-xaml")] with_app(|a|a.clear_plate(hwnd));
        if MENU_OPEN.swap(true,std::sync::atomic::Ordering::Relaxed){return;}
        let Ok(menu)=CreatePopupMenu() else{MENU_OPEN.store(false,std::sync::atomic::Ordering::Relaxed);return;};
        let dark=!icons::taskbar_is_light();
        let mut art=m::MenuIcons::new(hwnd,dark);
        m::MenuIcons::check_or_icon(menu);
        for &(id,label,glyph) in &CONTEXT_MENU_ITEMS {
            let label=windows::core::HSTRING::from(tr(label));
            let _=AppendMenuW(menu,MF_STRING|MF_ENABLED,id as usize,PCWSTR(label.as_ptr()));
            art.set(menu,id as u32,false,glyph);
        }
        let mut pt=POINT::default();let _=GetCursorPos(&mut pt);let _=SetForegroundWindow(hwnd);
        m::set_menu_theme(hwnd,dark);
        let modern=m::ModernMenu::apply(menu,&art,hwnd,dark);
        let cmd=TrackPopupMenu(menu,TPM_RETURNCMD|TPM_RIGHTBUTTON|TPM_BOTTOMALIGN,pt.x,pt.y,None,hwnd,None);
        let _=DestroyMenu(menu);drop(modern);drop(art);MENU_OPEN.store(false,std::sync::atomic::Ordering::Relaxed);
        let _=PostMessageW(Some(hwnd),WM_NULL,WPARAM(0),LPARAM(0));
        match cmd.0 {
            1=>show_panel(hwnd),
            2=>with_app(|a|{a.next=Instant::now();a.tick(hwnd);}),
            3=>{let _=DestroyWindow(hwnd);},
            66|69=>{if let Some(page)=context_settings_page(cmd.0 as u32){crate::win_panel::show_settings_page(hwnd,page);with_app(|a|a.update_panel());}},
            _=>{}
        }
    }
}
fn install_toast_icons() {
    let Some(root)=quotahub::settings::root() else{return};
    let dir=root.join("icons");
    if std::fs::create_dir_all(&dir).is_err(){return;}
    for (name,bytes) in [("openai.png",include_bytes!("../res/reset-openai.png").as_slice()),("claude.png",include_bytes!("../res/reset-claude.png").as_slice())] {
        let path=dir.join(name);
        if std::fs::read(&path).ok().as_deref()!=Some(bytes) {let _=std::fs::write(path,bytes);}
    }
}
fn register_toasts() {
    install_toast_icons();
    unsafe { let _=windows::Win32::System::WinRT::RoInitialize(windows::Win32::System::WinRT::RO_INIT_MULTITHREADED); }
    use windows::Win32::System::Registry::*;
    use windows::core::PCWSTR;
    unsafe {
        let mut key=HKEY::default();
        if RegCreateKeyExW(HKEY_CURRENT_USER,w!("Software\\Classes\\AppUserModelId\\QuotaHub.ResetAlerts"),None,PCWSTR::null(),REG_OPTION_NON_VOLATILE,KEY_SET_VALUE,None,&mut key,None).is_ok() {
            let name:Vec<u8>="QuotaHub Reset Alerts\0".encode_utf16().flat_map(u16::to_le_bytes).collect();
            let _=RegSetValueExW(key,w!("DisplayName"),None,REG_SZ,Some(&name));
            let _=RegCloseKey(key);
        }
    }
}
/// Title, quota changes and detection line for a reset observed in the user's own account.
fn local_toast_lines(provider:usize,message:&str)->Option<[String;3]> {
    let entry=quotahub::reset_alerts::Entry{provider,message:message.into(),observed:0};
    let lower=message.to_lowercase();
    let state=if lower.contains("extraordinary reset applied")||entry.is_local_account_event(){"Extraordinary reset applied"}
        else if lower.contains("banked reset used"){"Banked reset used"}
        else if lower.contains("ordinary renewal"){"Ordinary renewal"}
        else{return None;};
    let changes=message.lines().filter(|line|line.contains('→')).collect::<Vec<_>>().join(" · ");
    if changes.is_empty(){return None;}
    let context=message.lines().skip(1).filter(|line|!line.contains('→')&&!line.trim().is_empty()).collect::<Vec<_>>().join(" · ");
    Some([format!("{} · {} · {}",if provider==0{"Codex"}else{"Claude"},tr(state),tr("Confirmed in account")),changes,context])
}
fn reset_toast(provider:usize,message:&str,url:Option<&str>,at:Option<i64>)->windows::core::Result<()> {
    use windows::{core::HSTRING,Data::Xml::Dom::XmlDocument,UI::Notifications::{ToastNotification,ToastNotificationManager}};
    fn escape(s:&str)->String {s.replace('&',"&amp;").replace('<',"&lt;").replace('>',"&gt;").replace('"',"&quot;").replace('\'',"&apos;")}
    let spanish=i18n::current()==Language::Spanish;
    let lower=message.to_lowercase();
    let entry=quotahub::reset_alerts::Entry{provider,message:message.into(),observed:0};
    let state=if entry.is_local_account_event()||lower.contains("extraordinary reset applied") {if spanish{"Reinicio extraordinario aplicado"}else{"Extraordinary reset applied"}}
        else if lower.contains("banked reset used"){if spanish{"Crédito de reset utilizado"}else{"Banked reset used"}}
        else if lower.contains("ordinary renewal"){if spanish{"Renovación ordinaria"}else{"Ordinary renewal"}}
        else if entry.is_public_application(){if spanish{"Aplicado públicamente"}else{"Applied publicly"}}
        else if lower.contains("changed:") || lower.contains("rescheduled") {if spanish{"Horario modificado"}else{"Time changed"}}
        else if lower.contains("reported announcement") || lower.contains("community lead") {if spanish{"Anuncio de fuente secundaria"}else{"Reported announcement"}}
        else if entry.is_announcement(){if spanish{"Anuncio público"}else{"Public announcement"}}
        else if lower.contains("low quota warning"){if spanish{"Aviso de cuota baja"}else{"Low quota warning"}}
        else {if spanish{"Actualización pública"}else{"Public update"}};
    let account_confirmed=entry.is_local_account_event()||lower.contains("banked reset used")||lower.contains("ordinary renewal");
    let title=format!("{} · {state}{}{}",if provider==0{"Codex"}else{"Claude"},if account_confirmed{" · Confirmed in account"}else{""},if message.starts_with("SIMULATION"){" · TEST"}else{""});
    let date=at.and_then(quotahub::reset_alerts::local_datetime);
    let remaining=at.and_then(|t|t.checked_sub(chrono::Utc::now().timestamp())).filter(|s|*s>0).map(|s|format!("{} {}h {}m",if spanish{"Tiempo restante"}else{"Time remaining"},s/3600,(s%3600)/60));
    let description=message.lines().find(|line|!line.starts_with("https://")).unwrap_or("");
    let icon=std::env::var_os("LOCALAPPDATA").map(|p|std::path::PathBuf::from(p).join("QuotaHub").join("icons").join(if provider==0{"openai.png"}else{"claude.png"})).filter(|p|p.is_file()).map(|p|format!(r#"<image placement="appLogoOverride" src="file:///{}" />"#,escape(&p.to_string_lossy().replace('\\',"/").replace(' ',"%20")))).unwrap_or_default();
    let source=url.map(|u|format!(r#"<action content="{}" activationType="protocol" arguments="{}" />"#,if spanish{"Ver anuncio"}else{"View source"},escape(u))).unwrap_or_default();
    let action=format!(r#"<actions>{source}<action content="{}" activationType="system" arguments="dismiss" /></actions>"#,if spanish{"Descartar"}else{"Dismiss"});
    let detail=if entry.is_public_application(){description.to_string()}
        else if entry.is_announcement(){date.map(|d|if spanish{format!("Programado para {d} · anuncio, no aplicación confirmada")}else{format!("Scheduled for {d} · announcement only; not confirmed applied")}).unwrap_or_else(||description.to_string())}
        else if let Some(line)=message.lines().nth(1){line.to_string()}
        else{description.to_string()};
    let [title,detail,remaining]=local_toast_lines(provider,message).unwrap_or_else(||[title,detail,remaining.unwrap_or_default()]);
    let xml=format!(r#"<toast scenario="reminder"><visual><binding template="ToastGeneric">{icon}<text>{}</text><text>{}</text><text>{}</text></binding></visual><audio silent="true"/>{action}</toast>"#,escape(&title),escape(&detail),escape(&remaining));
    let doc=XmlDocument::new()?; doc.LoadXml(&HSTRING::from(xml))?;
    let toast=ToastNotification::CreateToastNotification(&doc)?;
    ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from("QuotaHub.ResetAlerts"))?.Show(&toast)
}
#[link(name="winmm")]
unsafe extern "system" { fn PlaySoundW(sound:*const u16, module:*mut std::ffi::c_void, flags:u32)->i32; }
thread_local! { static SOUND:RefCell<Vec<u8>>=const {RefCell::new(Vec::new())}; }
fn play_reset_sound(provider:usize) {
    let cfg=quotahub::reset_alerts::Config::load();
    let volume=cfg.volume(provider);
    SOUND.with(|buf|{
        let mut buf=buf.borrow_mut();
        unsafe {PlaySoundW(std::ptr::null(),std::ptr::null_mut(),0);}
        buf.clear();
        if volume==0{return;}
        if cfg.sounds[provider].is_none() {
            let alias=if provider==0 {"SystemAsterisk"} else {"SystemExclamation"};
            let wide:Vec<u16>=alias.encode_utf16().chain(Some(0)).collect();
            unsafe {PlaySoundW(wide.as_ptr(),std::ptr::null_mut(),0x00010001);}
            return;
        }
        if let Some(wav)=cfg.sounds[provider].as_ref().and_then(|p|std::fs::read(p).ok())
            .and_then(|w|quotahub::reset_alerts::scale_wav(w,volume)) {
            *buf=wav;
            unsafe {PlaySoundW(buf.as_ptr().cast(),std::ptr::null_mut(),0x0004|0x0001|0x0002);}
        }
    });
}
fn browse_reset_file(owner:HWND,json:bool)->Option<PathBuf> {
    let filter:Vec<u16>=if json{"JSON\0*.json\0\0"}else{"Wave audio\0*.wav\0\0"}.encode_utf16().collect();
    let mut file=vec![0u16;32768];
    let mut ofn=OPENFILENAMEW{lStructSize:std::mem::size_of::<OPENFILENAMEW>()as u32,hwndOwner:owner,
        lpstrFilter:PCWSTR(filter.as_ptr()),lpstrFile:windows::core::PWSTR(file.as_mut_ptr()),nMaxFile:file.len()as u32,
        Flags:OFN_FILEMUSTEXIST|OFN_PATHMUSTEXIST,..Default::default()};
    if !unsafe{GetOpenFileNameW(&mut ofn)}.as_bool(){return None;}
    let end=file.iter().position(|c|*c==0).unwrap_or(file.len());
    Some(PathBuf::from(String::from_utf16_lossy(&file[..end])))
}
fn browse_update_manifest(owner: HWND) -> Option<PathBuf> {
    let filter: Vec<u16> = "QuotaHub signed update manifest\0*.manifest\0All files\0*.*\0\0".encode_utf16().collect();
    let title = windows::core::HSTRING::from("Select a signed QuotaHub update manifest");
    let mut file = vec![0u16; 32768];
    let mut ofn = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner,
        lpstrFilter: PCWSTR(filter.as_ptr()),
        lpstrFile: windows::core::PWSTR(file.as_mut_ptr()),
        nMaxFile: file.len() as u32,
        lpstrTitle: PCWSTR(title.as_ptr()),
        Flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST,
        ..Default::default()
    };
    if !unsafe { GetOpenFileNameW(&mut ofn) }.as_bool() { return None; }
    let end = file.iter().position(|c| *c == 0).unwrap_or(file.len());
    Some(PathBuf::from(String::from_utf16_lossy(&file[..end])))
}

fn install_local_update(hwnd: HWND) {
    let Some(manifest) = browse_update_manifest(hwnd) else { return; };
    let install_root = std::env::var_os("QUOTAHUB_INSTALL_ROOT").map(PathBuf::from)
        .filter(|p| p.is_absolute() && p.join("QuotaHub.exe").is_file())
        .or_else(|| std::env::current_exe().ok()?.ancestors().find(|p| p.join("QuotaHub.exe").is_file() && p.join("package.json").is_file()).map(PathBuf::from));
    let Some(install_root) = install_root else {
        unsafe { let _ = MessageBoxW(Some(hwnd), &windows::core::HSTRING::from("Could not resolve the installed QuotaHub folder. The update was not applied."), w!("QuotaHub update"), MB_OK | MB_ICONWARNING); }
        return;
    };
    let Some(system_root) = std::env::var_os("SystemRoot").map(PathBuf::from).filter(|p| p.is_absolute()) else { return; };
    let powershell = system_root.join("System32/WindowsPowerShell/v1.0/powershell.exe");
    let script = install_root.join("Prepare-QuotaHub-Update.ps1");
    if !script.is_file() || !powershell.is_file() {
        unsafe { let _ = MessageBoxW(Some(hwnd), &windows::core::HSTRING::from("This installation does not contain the signed updater components. Reinstall from a current QuotaHub package."), w!("QuotaHub update"), MB_OK | MB_ICONWARNING); }
        return;
    }
    let owner = hwnd.0 as usize;
    std::thread::spawn(move || {
        use std::os::windows::process::CommandExt;
        let result = (|| -> Result<(), String> {
            let verified = quotahub::update::verify_local_manifest(&manifest)?;
            let prompt = windows::core::HSTRING::from(format!("Verified QuotaHub {} ({})\nSHA-256: {}\n\nQuotaHub will close safely while the update is activated. Continue?", verified.version, verified.channel, verified.sha256));
            let answer = unsafe { MessageBoxW(Some(HWND(owner as *mut _)), &prompt, w!("QuotaHub update"), MB_YESNO | MB_ICONQUESTION) };
            if answer != IDYES { return Err("cancelled by user".into()); }
            let output = std::process::Command::new(powershell)
                .args(["-NoProfile", "-NonInteractive", "-File"])
                .arg(script)
                .args(["-Package"])
                .arg(&verified.path)
                .args(["-ExpectedSha256", &verified.sha256, "-Activate", "-InstallRoot"])
                .arg(&install_root)
                .args(["-ProcessId", &std::process::id().to_string()])
                .creation_flags(0x08000000).output().map_err(|e| format!("could not run update preparation: {e}"))?;
            if !output.status.success() {
                let detail = String::from_utf8_lossy(&output.stderr);
                return Err(if detail.trim().is_empty() { "package validation or staging failed".into() } else { detail.chars().take(1200).collect() });
            }
            Ok(())
        })();
        let ptr = Box::into_raw(Box::new(result));
        unsafe { let _ = PostMessageW(Some(HWND(owner as *mut _)), WM_UPDATE_PREPARED, WPARAM(0), LPARAM(ptr as isize)); }
    });
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let explorer_restarted = APP.with(|a| a.try_borrow().ok().is_some_and(|a| a.as_ref().is_some_and(|a| a.taskbar_created != 0 && a.taskbar_created == msg)));
    if explorer_restarted { with_app(|a| a.sync_icons(hwnd)); return LRESULT(0); }
    match msg {
        WM_UPDATE_PREPARED => {
            if lp.0 != 0 {
                let result = unsafe { *Box::from_raw(lp.0 as *mut Result<(), String>) };
                match result {
                    Ok(()) => { unsafe { let _ = MessageBoxW(Some(hwnd), &windows::core::HSTRING::from("The signed package is staged. QuotaHub is closing so the detached updater can safely activate it."), w!("QuotaHub update"), MB_OK | MB_ICONINFORMATION); let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)); } }
                    Err(error) if error == "cancelled by user" => {}
                    Err(error) => { unsafe { let _ = MessageBoxW(Some(hwnd), &windows::core::HSTRING::from(format!("Update was not started:\n\n{error}")), w!("QuotaHub update"), MB_OK | MB_ICONWARNING); } }
                }
            }
            LRESULT(0)
        }
        WM_MEASUREITEM if crate::win_menu::measure_menu_item(lp) => LRESULT(1),
        WM_DRAWITEM if crate::win_menu::draw_menu_item(lp) => LRESULT(1),
        crate::win_panel::MANAGE_USAGE => {open_usage(hwnd); LRESULT(0)}
        crate::win_panel::INSTALL_UPDATE => {install_local_update(hwnd); LRESULT(0)}
        crate::win_panel::PREFERENCE => { with_app(|a|a.change_setting(hwnd,wp.0 as u32)); LRESULT(0) }
        crate::win_panel::REFRESH => { with_app(|a| {a.next=Instant::now();a.tick(hwnd);}); LRESULT(0) }
        WM_TIMER if wp.0 == crate::win_panel::HOVER_TIMER => { crate::win_panel::hover_tick(hwnd); LRESULT(0) }
        WM_TIMER if wp.0 == NOTIFY_TIMER => { with_app(|a|a.end_notify(hwnd)); LRESULT(0) }
        #[cfg(feature="experimental-xaml")]
        WM_TIMER if wp.0 == crate::win_xaml::STRIP_TIMER => { with_app(|a|a.refresh_surface(hwnd)); LRESULT(0) }
        WM_TIMER if wp.0 == TIMER => { with_app(|a| a.tick(hwnd)); LRESULT(0) }
        #[cfg(feature="experimental-xaml")]
        crate::win_xaml::INPUT => {
            let item=(wp.0>>16)&0xffff;
            match wp.0 & 0xffff {
                1|2 if item<2 => with_app(|a|a.input_hover(hwnd,item,None)),
                12 if item<2 => with_app(|a|a.input_hover(hwnd,item,Some(lp.0 as i32))),
                3 => {with_app(|a|a.clear_plate(hwnd));crate::win_panel::hover_leave(hwnd);},
                10 => {with_app(|a|a.clear_plate(hwnd));crate::win_panel::hide_hover(hwnd);},
                13 => {let mut leaving=false;with_app(|a|{if a.bridge.hovered()==Some(item){a.clear_plate(hwnd);leaving=true;}});if leaving{crate::win_panel::hover_leave(hwnd);}},
                14 if std::env::var_os("QUOTAHUB_DESIGN_PREVIEW").is_some() && item<2 => {
                    with_app(|a| {
                        let slot=a.bridge.target_rect(item,None).or_else(||unsafe {
                            let bar=FindWindowW(w!("Shell_TrayWnd"),None).ok()?;
                            let mut bounds=windows::Win32::Foundation::RECT::default();GetWindowRect(bar,&mut bounds).ok()?;
                            Some(windows::Win32::Foundation::RECT{left:bounds.right-440,right:bounds.right-360,top:bounds.top,bottom:bounds.bottom})
                        });
                        if let Some(slot)=slot {let index=a.settings.layout.order()[item];if crate::win_panel::hover_enter(hwnd,index,slot){a.update_panel();}}
                    });
                },
                4 => {let mut index=None;with_app(|a|{if item<2&&!a.bridge.animating(){let i=a.settings.layout.order()[item];if a.settings.provider_widget {a.switch_provider(if i==0 {Provider::Codex}else{Provider::Claude});index=Some(0);}else{index=Some(i);}}a.clear_plate(hwnd);});crate::win_panel::show_index(hwnd,index);with_app(|a|a.update_panel());},
                5 => {with_app(|a|a.clear_plate(hwnd));crate::win_panel::hide_hover(hwnd);menu(hwnd);},
        6 => with_app(|a|{if a.settings.layout.central_position {if item<4096{a.settings.layout.app_gap=item as i32;a.save_layout(hwnd);}}else if a.settings.layout.group_drop(item){a.save_layout(hwnd);}}),
                11 => with_app(|a|{if a.settings.layout.module_drop(item,lp.0 as u32){a.save_layout(hwnd);}}),
                _=>{}
            }
            LRESULT(0)
        }
        WM_TRAY => { match (lp.0 & 0xffff) as u32 { WM_LBUTTONUP => { let mut index=UIDS.iter().position(|&id|id as usize==wp.0);with_app(|a|{if a.settings.provider_widget {if let Some(i)=index {a.switch_provider(if i==0 {Provider::Codex}else{Provider::Claude});index=Some(0);}}});crate::win_panel::show_index(hwnd,index); with_app(|a|a.update_panel()); }, WM_RBUTTONUP | WM_CONTEXTMENU => menu(hwnd), _ => {} }; LRESULT(0) }
        WM_DESTROY => { #[cfg(feature="experimental-xaml")] unsafe {let _=KillTimer(Some(hwnd),crate::win_xaml::STRIP_TIMER);} crate::win_panel::hide_hover(hwnd); with_app(|a|a.end_notify(hwnd)); unsafe { let _ = KillTimer(Some(hwnd), TIMER); for uid in UIDS { let _ = Shell_NotifyIconW(NIM_DELETE, &data(hwnd, uid)); } PostQuitMessage(0); } LRESULT(0) }
        _ => unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
}
pub fn run() {
    let preview_requested=std::env::var_os("QUOTAHUB_DESIGN_PREVIEW").is_some();
    if !preview_requested {register_toasts();}
    unsafe {
        if std::env::args().any(|a| a == "--stop") {
            let Ok(hwnd) = FindWindowW(w!("QuotaHub.Tray.Preview"), None) else {
                std::process::exit(2);
            };
            if PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)).is_err() {
                std::process::exit(3);
            }
            return;
        }
        // Keep the shipped instance name stable. A deliberately isolated LOCALAPPDATA
        // (used by side-by-side previews) gets its own mutex so the installed app cannot
        // make the candidate exit before its tray window is created.
        let mutex_name = instance_mutex_name();
        let mutex = CreateMutexW(None, true, PCWSTR(mutex_name.as_ptr()));
        let already = GetLastError() == ERROR_ALREADY_EXISTS;
        let Ok(mutex) = mutex else { return; };
        if already { let _ = CloseHandle(mutex); return; }
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let Ok(hinst) = GetModuleHandleW(None) else { let _ = CloseHandle(mutex); return; };
        let class = w!("QuotaHub.Tray.Preview");
        let wc = WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(proc), hInstance: hinst.into(), lpszClassName: class, ..Default::default() };
        if RegisterClassExW(&wc) == 0 { let _ = CloseHandle(mutex); return; }
        let Ok(hwnd) = CreateWindowExW(WS_EX_TOOLWINDOW, class, w!("QuotaHub"), WS_POPUP, 0, 0, 0, 0, None, None, Some(hinst.into()), None) else { let _ = CloseHandle(mutex); return; };
        APP.with(|a| *a.borrow_mut() = Some(App::new(RegisterWindowMessageW(w!("TaskbarCreated")))));
        let design_preview=std::env::var_os("QUOTAHUB_DESIGN_PREVIEW").is_some();
        if design_preview {with_app(|a|a.seed_design_preview());crate::win_panel::show(hwnd);if let Some(page)=std::env::var("QUOTAHUB_PREVIEW_PAGE").ok(){crate::win_panel::preview_page(hwnd,&page);}with_app(|a|a.update_panel());#[cfg(feature="experimental-xaml")] if std::env::args().any(|a|a=="--xaml-preview"){let _=SetTimer(Some(hwnd),crate::win_xaml::STRIP_TIMER,250,None);}}
        else {with_app(|a| { a.sync_icons(hwnd); a.tick(hwnd); });}
        let health_marker = std::env::args_os().collect::<Vec<_>>().windows(2)
            .find(|pair| pair[0] == "--update-health-check").map(|pair| PathBuf::from(&pair[1]));
        if let Some(marker) = health_marker { let _ = quotahub::update::record_startup_health(&marker); }
        if !design_preview {SetTimer(Some(hwnd), TIMER, 1000, None);}
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 { let _ = TranslateMessage(&msg); DispatchMessageW(&msg); }
        // Let an in-flight read finish and clean up its child before exiting.
        let pending = APP.with(|a| a.borrow_mut().take().and_then(|mut a| a.pending.take()));
        if let Some(rx) = pending { let _ = rx.recv_timeout(Duration::from_secs(65)); }
        let _ = CloseHandle(mutex);
    }
}

#[cfg(test)] mod toast_visual_tests {
    use super::*;
    #[test]
    #[ignore = "Displays two native Windows test notifications"]
    fn confirmed_dates() {
        unsafe {let _=windows::Win32::System::WinRT::RoInitialize(windows::Win32::System::WinRT::RO_INIT_MULTITHREADED);}
        install_toast_icons();
        let at=chrono::Utc::now().timestamp()+19800;
        for provider in 0..2 {
            reset_toast(provider,"SIMULATION confirmed date",Some(if provider==0{"https://openai.com/"}else{"https://www.anthropic.com/"}),Some(at)).unwrap();
        }
    }
    #[test]
    #[ignore = "Displays native Windows test notifications"]
    fn visual_states() {
        unsafe {let _=windows::Win32::System::WinRT::RoInitialize(windows::Win32::System::WinRT::RO_INIT_MULTITHREADED);}
        install_toast_icons();
        let at=chrono::Utc::now().timestamp()+19800;
        for provider in 0..2 {
            for (state,date) in [("SIMULATION new announcement",None),("SIMULATION date confirmed",Some(at)),("SIMULATION rescheduled",Some(at+3600)),("SIMULATION reported announcement",None),("SIMULATION applied:",None)] {
                reset_toast(provider,state,Some(if provider==0{"https://openai.com/"}else{"https://www.anthropic.com/"}),date).unwrap();
                std::thread::sleep(std::time::Duration::from_secs(2));
            }
        }
    }
}
#[cfg(test)] mod local_toast_tests {
 use super::*;
 #[test] fn account_reset_toast_names_the_state_and_shows_the_change(){
  let message="Codex — Extraordinary reset applied.\nWeekly limit: 8% → 100%\nDetected directly in your account.\nDetection time: 01/01/2027 · 01:12. Application time: unknown.";
  let [title,changes,detected]=local_toast_lines(0,message).unwrap();
  assert_eq!(title,"Codex · Extraordinary reset applied · Confirmed in account");assert_eq!(changes,"Weekly limit: 8% → 100%");assert!(detected.starts_with("Detected directly in your account."));assert!(detected.contains("Detection time"));
  assert!(local_toast_lines(0,"Reset announced").is_none());
 }
}
#[cfg(test)] mod context_menu_tests {
 use super::*;
 #[test] fn root_menu_has_only_the_five_primary_actions(){
  assert_eq!(CONTEXT_MENU_ITEMS.map(|(_,label,_)|label),["Dashboard","Refresh quotas","Reset Alerts","Settings","Exit QuotaHub"]);
  assert_eq!(CONTEXT_MENU_ITEMS.map(|(id,_,_)|id),[1,2,69,66,3]);
 }
 #[test] fn settings_actions_open_their_named_pages_and_remain_in_sidebar(){
  assert_eq!(context_settings_page(66),Some(3));assert_eq!(context_settings_page(69),Some(6));
  assert_eq!(quotahub::motion::settings_page_hit(40.,90.,3),Some(quotahub::motion::DashHit::SettingsPage(3)));
  assert_eq!(quotahub::motion::settings_page_hit(40.,370.,3),Some(quotahub::motion::DashHit::SettingsPage(6)));
 }
}
