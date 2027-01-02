use serde::{Deserialize,Serialize};
use std::collections::HashSet;
use crate::settings::{root,read_json,write_json};

#[derive(Default,Clone,Serialize,Deserialize)]
#[serde(default)]
pub struct Config {
    pub enabled: bool,
    pub reminders: bool,
    pub public_feed: bool,
    pub sounds: [Option<String>;2],
    pub volumes: [Option<u8>;2],
    pub topics: [Option<String>;2],
    pub heartbeat_topic: Option<String>,
    pub disabled: [bool;2],
}
impl Config {
    pub fn volume(&self,i:usize)->u8 {self.volumes[i].unwrap_or(65).min(100)}
    pub fn load()->Self { root().and_then(|p|read_json(&p.join("reset-alerts.json"))).unwrap_or_default() }
    pub fn save(&self)->std::io::Result<()> {
        write_json(&root().ok_or(std::io::ErrorKind::NotFound)?.join("reset-alerts.json"),self)
    }
}
pub fn valid_topic(s:&str)->bool {
    s.len()>=32 && s.len()<=64 && s.bytes().all(|c|c.is_ascii_alphanumeric() || c==b'_' || c==b'-')
}
#[derive(Clone,Debug,Deserialize)]
#[serde(default)]
pub struct Message { pub id:String, pub event:String, pub title:Option<String>, pub message:Option<String> }
impl Default for Message { fn default()->Self { Self{id:String::new(),event:String::new(),title:None,message:None} } }
impl Message {
    pub fn is_local_account_event(&self)->bool {
        let title=self.title.as_deref().unwrap_or("").to_lowercase();
        let body=self.message.as_deref().unwrap_or("").to_lowercase();
        let local_title=title.contains("extraordinary reset applied")||title.contains("reset extraordinario aplicado")||title.contains("reinicio extraordinario aplicado");
        let account_source=body.contains("confirmed in account")||body.contains("detected directly in your account")||body.contains("confirmado en tu cuenta")||body.contains("detectado directamente en tu cuenta");
        local_title&&account_source
    }
    pub fn is_public_applied(&self)->bool { let s=self.title.as_deref().unwrap_or("").to_lowercase();s.contains("reset aplicado")||s.contains("reset applied")||s.contains("applied publicly")||s.contains("aplicado públicamente")||s.contains("has been reset")||s.contains("have been reset")||s.contains("were reset") }
    pub fn is_announcement(&self)->bool {let s=format!("{} {}",self.title.as_deref().unwrap_or(""),self.message.as_deref().unwrap_or("")).to_lowercase();s.contains("announced")||s.contains("announcement")||s.contains("scheduled")||s.contains("anunciado")||s.contains("programado")||s.contains("will reset")||s.contains("will be reset")||s.contains("possible extraordinary reset")||s.contains("extraordinary reset possible")||s.contains("posible reset extraordinario")||s.contains("posible reinicio extraordinario")}
    /// Local QuotaHub renewal notifications are published to ntfy for the phone and then
    /// read back by the Windows relay poller. They must not be re-presented as public alerts.
    pub fn is_local_delivery_echo(&self)->bool {
        let title=self.title.as_deref().unwrap_or("").to_lowercase();
        let body=self.message.as_deref().unwrap_or("").to_lowercase();
        let account_confirmation=body.contains("confirmed in account")||body.contains("confirmado en tu cuenta");
        let local_event=title.contains("ordinary renewal")||title.contains("extraordinary reset")||
            title.contains("banked reset")||title.contains("renovación ordinaria")||
            title.contains("reinicio extraordinario")||title.contains("crédito de reset");
        local_event&&account_confirmation
    }
    pub fn notification_kind(&self)->Option<crate::notification::EventKind> {
        use crate::notification::EventKind as K;
        if self.is_local_delivery_echo(){return None;}
        let text=format!("{} {}",self.title.as_deref().unwrap_or(""),self.message.as_deref().unwrap_or("")).to_lowercase();
        if text.contains("banked reset")||text.contains("reset credit available")||text.contains("crédito de reset") {return Some(K::BankedReset);}
        if text.contains("ordinary renewal")||text.contains("renovación ordinaria") {return Some(if text.contains("weekly")||text.contains("semanal"){K::OrdinaryWeekly}else{K::OrdinaryFiveHour});}
        if text.contains("extraordinary reset confirmed")||text.contains("extraordinary reset was confirmed")||text.contains("reset confirmed")||text.contains("reinicio extraordinario confirmado")||text.contains("reset extraordinario confirmado") {return Some(K::ExtraordinaryConfirmed);}
        if self.is_public_applied()||self.is_local_account_event(){return Some(K::ExtraordinaryApplied);}
        if self.is_announcement(){return Some(K::ExtraordinaryPossible);}
        None
    }
}
pub fn messages(data:&[u8])->Vec<Message> {
    String::from_utf8_lossy(data).lines().filter_map(|line|serde_json::from_str::<Message>(line).ok())
        .filter(|m|m.event=="message").collect()
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum DeliveryChannel { Windows, Mobile }
#[derive(Default,Serialize,Deserialize)]
#[serde(default)]
pub struct Seen { ids:HashSet<String>, initialized:[bool;2], delivery_claims:HashSet<String> }
impl Seen {
    pub fn load()->Self { root().and_then(|p|read_json(&p.join("reset-seen.json"))).unwrap_or_default() }
    pub fn save(&self)->std::io::Result<()> {write_json(&root().ok_or(std::io::ErrorKind::NotFound)?.join("reset-seen.json"),self)}
    /// Claim one event delivery per channel. Event keys are hashed before persistence so
    /// provider account scopes or source text never enter the delivery ledger.
    pub fn claim_delivery(&mut self,event_key:&str,channel:DeliveryChannel)->bool {
        use sha2::Digest;
        let hash=sha2::Sha256::digest(event_key.as_bytes());
        let digest=hash.iter().map(|b|format!("{b:02x}")).collect::<String>();
        let channel=match channel{DeliveryChannel::Windows=>"windows",DeliveryChannel::Mobile=>"mobile"};
        self.delivery_claims.insert(format!("{channel}:{digest}"))
    }
    pub fn accept(&mut self, provider:usize, messages:Vec<Message>)->Vec<Message> {
        let first=!self.initialized[provider];
        self.initialized[provider]=true;
        let mut out=Vec::new();
        for m in messages {
            if self.ids.insert(format!("{provider}:{}",m.id)) && !first {out.push(m);}
        }
        if self.ids.len()>4096 { self.ids.clear(); }
        out
    }
}
#[cfg(test)] mod tests {
    use super::*;
    #[test] fn relay_dedup_and_validation(){
        assert!(!valid_topic("../secret"));
        assert!(valid_topic(&"a".repeat(43)));
        let mut seen=Seen::default();
        let data=b"{\"id\":\"1\",\"event\":\"message\",\"message\":\"test\"}\n";
        assert!(seen.accept(0,messages(data)).is_empty());
        assert!(seen.accept(0,messages(data)).is_empty());
        let next=b"{\"id\":\"2\",\"event\":\"message\",\"message\":\"test\"}\n";
        assert_eq!(seen.accept(0,messages(next)).len(),1);
    }

    #[test] fn local_ordinary_renewal_ntfy_echo_is_not_a_second_windows_event() {
        let msg=Message{title:Some("Codex - Ordinary renewal".into()),message:Some("5-hour limit · Ordinary renewal · Confirmed in account".into()),..Default::default()};
        assert!(msg.is_local_delivery_echo());
        let public=Message{title:Some("Codex · Ordinary renewal announced".into()),message:Some("Public source".into()),..Default::default()};
        assert!(!public.is_local_delivery_echo());
        let spanish=Message{title:Some("Codex - Renovación ordinaria".into()),message:Some("Confirmado en tu cuenta".into()),..Default::default()};
        assert!(spanish.is_local_delivery_echo());
    }

    #[test] fn local_echo_filter_covers_reset_and_banked_events_but_not_public_events() {
        for title in ["Codex - Extraordinary reset applied","Claude - Banked reset used"] {
            let msg=Message{title:Some(title.into()),message:Some("Confirmed in account".into()),..Default::default()};
            assert!(msg.is_local_delivery_echo());
            assert_eq!(msg.notification_kind(),None);
        }
        let public=Message{title:Some("Claude - Extraordinary reset applied publicly".into()),message:Some("Applied publicly".into()),..Default::default()};
        assert!(!public.is_local_delivery_echo());
        assert_eq!(public.notification_kind(),Some(crate::notification::EventKind::ExtraordinaryApplied));
    }

    #[test] fn public_application_is_not_mistaken_for_a_local_account_echo() {
        let public=Message{title:Some("Codex - Extraordinary reset applied [TEST]".into()),message:Some("Applied publicly".into()),..Default::default()};
        let local=Message{title:Some("Codex - Extraordinary reset applied".into()),message:Some("Weekly limit: 8% → 100% · Confirmed in account".into()),..Default::default()};
        assert!(!public.is_local_account_event());
        assert!(local.is_local_account_event());
        assert_eq!(public.notification_kind(),Some(crate::notification::EventKind::ExtraordinaryApplied));
    }

    #[test] fn ordinary_renewal_never_classifies_as_extraordinary() {
        let weekly=Message{title:Some("Codex - Ordinary renewal".into()),message:Some("Weekly limit".into()),..Default::default()};
        let five_hour=Message{title:Some("Claude - Ordinary renewal".into()),message:Some("5-hour limit".into()),..Default::default()};
        let possible=Message{title:Some("Codex extraordinary reset announced".into()),message:Some("Scheduled for tomorrow".into()),..Default::default()};
        let confirmed=Message{title:Some("Claude extraordinary reset confirmed".into()),..Default::default()};
        assert_eq!(weekly.notification_kind(),Some(crate::notification::EventKind::OrdinaryWeekly));
        assert_eq!(five_hour.notification_kind(),Some(crate::notification::EventKind::OrdinaryFiveHour));
        assert_eq!(possible.notification_kind(),Some(crate::notification::EventKind::ExtraordinaryPossible));
        assert_eq!(confirmed.notification_kind(),Some(crate::notification::EventKind::ExtraordinaryConfirmed));
    }

    #[test] fn delivery_claims_persist_and_are_independent_by_channel() {
        let mut seen=Seen::default();
        assert!(seen.claim_delivery("renewal:codex:weekly:42",DeliveryChannel::Windows));
        assert!(!seen.claim_delivery("renewal:codex:weekly:42",DeliveryChannel::Windows));
        assert!(seen.claim_delivery("renewal:codex:weekly:42",DeliveryChannel::Mobile));
        let mut restored:Seen=serde_json::from_str(&serde_json::to_string(&seen).unwrap()).unwrap();
        assert!(!restored.claim_delivery("renewal:codex:weekly:42",DeliveryChannel::Windows));
        assert!(!restored.claim_delivery("renewal:codex:weekly:42",DeliveryChannel::Mobile));
    }

    #[test] fn relay_echo_retry_after_restart_never_reopens_local_windows_delivery() {
        let mut seen=Seen::default();
        seen.accept(0,vec![Message{id:"baseline".into(),..Default::default()}]);
        let echo=Message{id:"relay-echo-1".into(),event:"message".into(),title:Some("Codex - Ordinary renewal".into()),message:Some("Weekly limit · Ordinary renewal · Confirmed in account".into())};
        let batch=seen.accept(0,vec![echo.clone()]);
        assert_eq!(batch.len(),1);
        assert!(batch[0].is_local_delivery_echo());
        assert_eq!(batch[0].notification_kind(),None);
        let mut restarted:Seen=serde_json::from_str(&serde_json::to_string(&seen).unwrap()).unwrap();
        assert!(restarted.accept(0,vec![echo]).is_empty());
    }

    #[test] fn concurrent_delivery_claims_admit_one_per_channel() {
        use std::sync::{Arc,Mutex};
        let seen=Arc::new(Mutex::new(Seen::default()));
        let threads=(0..16).map(|_|{let seen=Arc::clone(&seen);std::thread::spawn(move||seen.lock().unwrap().claim_delivery("reset:codex:applied:100",DeliveryChannel::Windows))}).collect::<Vec<_>>();
        assert_eq!(threads.into_iter().map(|t|t.join().unwrap()).filter(|claimed|*claimed).count(),1);
    }
}

/// Status incidents are corroboration only. Require explicit extraordinary usage resets.
pub fn status_messages(data:&[u8],provider:usize)->Vec<Message> {
    let Ok(value)=serde_json::from_slice::<serde_json::Value>(data) else{return vec![]};
    let product=if provider==0{"codex"}else{"claude"};
    value["incidents"].as_array().into_iter().flatten().filter_map(|item|{
        let id=item["id"].as_str()?;
        let title=item["name"].as_str().unwrap_or("");
        let update=item["incident_updates"].as_array().and_then(|a|a.first());
        let body=update.and_then(|u|u["body"].as_str()).unwrap_or("");
        let text=format!("{title} {body}").to_lowercase();
        let explicit=text.contains("will reset") || text.contains("have been reset") ||
            text.contains("has been reset") || text.contains("were reset");
        let exceptional=["global","extraordinary","one-time","everyone","all users"].iter().any(|w|text.contains(w));
        let quota=["usage limit","rate limit","quota"].iter().any(|w|text.contains(w));
        if !text.contains(product)||!explicit||!exceptional||!quota||
            ["rumor","rumour","not reset","might","could"].iter().any(|w|text.contains(w)){return None;}
        Some(Message{id:format!("status:{id}"),event:"message".into(),title:None,message:Some(title.chars().take(180).collect())})
    }).collect()
}
#[cfg(test)] mod status_tests {
    use super::*;
    #[test] fn status_requires_explicit_scope(){
        let a=br#"{"incidents":[{"id":"a","name":"Codex global usage limits will reset"},{"id":"b","name":"Codex incident resolved"}]}"#;
        assert_eq!(status_messages(a,0).len(),1);
        assert!(status_messages(a,1).is_empty());
    }
}

#[derive(Default,Clone,Serialize,Deserialize)]
pub struct Entry {
    pub provider: usize,
    pub message: String,
    pub observed: i64,
}
pub fn local_datetime(timestamp:i64)->Option<String> {
    chrono::DateTime::from_timestamp(timestamp,0).map(|d|d.with_timezone(&chrono::Local).format("%d/%m/%Y · %H:%M").to_string())
}
impl Entry {
    pub fn is_ordinary_renewal(&self)->bool {let s=self.message.to_lowercase();s.contains("ordinary renewal")||s.contains("renovación ordinaria")}
    pub fn is_local_account_event(&self)->bool {let s=self.message.to_lowercase();s.contains("extraordinary reset applied")||s.contains("reinicio extraordinario aplicado")||s.contains("reset extraordinario aplicado")}
    pub fn is_account_confirmation(&self)->bool {let s=self.message.to_lowercase();self.is_local_account_event()||s.contains("detected directly in your account")||s.contains("confirmed in account")||s.contains("confirmado en tu cuenta")||s.contains("detectado directamente en tu cuenta")}
    pub fn is_public_application(&self)->bool {let s=self.message.to_lowercase();!self.is_account_confirmation()&&(s.contains("reset aplicado")||s.contains("reset applied")||s.contains("reset confirmado")||s.contains("reset confirmed")||s.contains("aplicado públicamente")||s.contains("applied publicly")||s.contains("has been reset")||s.contains("have been reset")||s.contains("were reset"))}
    pub fn is_announcement(&self)->bool {let s=self.message.to_lowercase();s.contains("announced")||s.contains("announcement")||s.contains("scheduled")||s.contains("anunciado")||s.contains("programado")||s.contains("will reset")||s.contains("will be reset")}
    pub fn is_test(&self)->bool {
        let s=self.message.to_lowercase();
        s.contains("simulacion") || s.contains("simulation") || s.contains("quota hub test") ||
            s.contains("quotahub test:") || s.contains("delivery test") || s.contains("prueba de entrega")
    }

    pub fn url(&self)->Option<&str> {
        self.message.split_whitespace().find(|s| s.starts_with("https://") &&
            ["https://openai.com/","https://www.anthropic.com/","https://community.openai.com/","https://x.com/thsottiaux/","https://twitter.com/thsottiaux/","https://status.openai.com/","https://status.claude.com/"].iter().any(|p|s.starts_with(p)))
    }
    pub fn announced_at(&self)->Option<i64> {
        let text=self.message.to_lowercase();
        if text.contains("applied:") || text.contains("reset aplicado") || (!text.contains("announced") && !text.contains("announcement") && !text.contains("scheduled") && !text.contains("anunciado") && !text.contains("programado")) {return None;}
        self.message.split_whitespace().filter_map(|s|chrono::DateTime::parse_from_rfc3339(s.trim_matches([',',';','(',')'])).ok().map(|d|d.timestamp())).min()
    }
}
#[derive(Default,Clone)]
pub struct View {
    pub checked: Option<i64>,
    pub connected: bool,
    pub heartbeat: Option<i64>,
    pub entries: Vec<Entry>,
    pub page: usize,
}
fn load_history()->Vec<Entry> {
    let Some(root)=root() else{return Vec::new()};
    let entries:Vec<Entry>=read_json(&root.join("reset-history.json")).unwrap_or_default();
    let (tests,real):(Vec<_>,Vec<_>)=entries.into_iter().partition(Entry::is_test);
    if !tests.is_empty() {
        let mut archive:Vec<Entry>=read_json(&root.join("reset-test-history.json")).unwrap_or_default();
        archive.extend(tests);
        if write_json(&root.join("reset-test-history.json"),&archive).is_ok() {
            let _=write_json(&root.join("reset-history.json"),&real);
        }
    }
    real
}
thread_local! {
    static VIEW:std::cell::RefCell<View> = std::cell::RefCell::new(View {
        entries:load_history(),
        ..Default::default()
    });
}
pub fn view()->View { VIEW.with(|v|v.borrow().clone()) }
pub fn checked(connected:bool,heartbeat:Option<i64>,batches:&[(usize,Vec<Message>)]) {
    VIEW.with(|v|{
        let mut v=v.borrow_mut();
        let now=chrono::Utc::now().timestamp();
        v.checked=Some(now);v.connected=connected;v.heartbeat=heartbeat;
        let mut changed=false;
        for (provider, messages) in batches {
            for m in messages {
                if let Some(text)=&m.message {
                    if m.is_local_delivery_echo(){continue;}
                    let text=m.title.as_deref().map(|title|format!("{title}\n{text}")).unwrap_or_else(||text.clone());
                    let entry=Entry{provider:*provider,message:text.clone(),observed:now};
                    if entry.is_test() {
                        if let Some(p)=root() {
                            let path=p.join("reset-test-history.json");
                            let mut tests:Vec<Entry>=read_json(&path).unwrap_or_default();
                            if !tests.iter().any(|e|e.provider==*provider && e.message==text) {
                                tests.push(entry);
                                if tests.len()>100 {tests.remove(0);}
                                let _=write_json(&path,&tests);
                            }
                        }
                        continue;
                    }
                    if !v.entries.iter().any(|e|e.provider==*provider && e.message==*text) {
                        v.entries.push(Entry{provider:*provider,message:text.clone(),observed:now});changed=true;
                    }
                }
            }
        }
        if changed {
            if v.entries.len()>100 {let n=v.entries.len()-100;v.entries.drain(..n);}
            if let Some(p)=root(){let _=write_json(&p.join("reset-history.json"),&v.entries);}
        }
    });
}

/// Adds a locally observed account event to the same bounded history as relay announcements.
pub fn record_local(entry:Entry)->std::io::Result<()> {
    VIEW.with(|v| {
        let mut v=v.borrow_mut();
        if v.entries.iter().any(|e|e.provider==entry.provider && e.message==entry.message) {return Ok(());}
        v.entries.push(entry);
        if v.entries.len()>100 {let n=v.entries.len()-100;v.entries.drain(..n);}
        if let Some(p)=root() { write_json(&p.join("reset-history.json"),&v.entries) } else { Err(std::io::ErrorKind::NotFound.into()) }
    })
}
#[cfg(test)] mod entry_tests {
 use super::*;
 #[test] fn only_trusted_links_and_explicit_dates(){
  let mut e=Entry{message:"announced 2030-01-01T12:00:00Z https://x.com/thsottiaux/status/123".into(),..Default::default()};
  assert!(e.url().is_some());assert!(e.announced_at().is_some());
  e.message="https://evil.example/".into();assert!(e.url().is_none());assert!(e.announced_at().is_none());
 }
}

pub fn history_page(delta:i32) {
    VIEW.with(|v|{
        let mut v=v.borrow_mut();
        let max=v.entries.len().saturating_sub(1)/3;
        v.page=(v.page as i32+delta).clamp(0,max as i32) as usize;
    });
}

#[cfg(test)] mod test_filter_tests {
 use super::*;
 #[test] fn simulations_are_separate(){
  for text in ["SIMULACION QuotaHub: prueba de entrega OpenAI","QuotaHub test: openai","SIMULATION QuotaHub: Claude delivery test"] {
   assert!(Entry{message:text.into(),..Default::default()}.is_test());
  }
  assert!(!Entry{message:"Codex usage limits will reset".into(),..Default::default()}.is_test());
 }
}
#[cfg(test)] mod relay_title_tests {
 use super::*;
 #[test] fn title_preserves_public_state_and_local_account_marker(){
  let local=Message{title:Some("Codex — Reinicio extraordinario aplicado".into()),message:Some("Detectado directamente en tu cuenta".into()),..Default::default()};
  assert!(local.is_local_account_event());
  let public=Message{title:Some("Codex · Reset aplicado".into()),..Default::default()};
  assert!(public.is_public_applied());
  let announced=Entry{message:"Codex · Reset anunciado\n2027-01-02T12:00:00Z".into(),..Default::default()};
  assert!(announced.is_announcement());assert_eq!(announced.announced_at(),Some(1798891200));
 }
}

/// Scale PCM16 samples in a RIFF WAV without changing system audio settings.
pub fn scale_wav(mut wav:Vec<u8>,volume:u8)->Option<Vec<u8>> {
    if wav.get(..4)?!=b"RIFF" || wav.get(8..12)?!=b"WAVE" {return None;}
    let mut pos=12usize;
    let mut format=false;
    while pos.checked_add(8)?<=wav.len() {
        let id=wav[pos..pos+4].to_vec();
        let size=u32::from_le_bytes(wav[pos+4..pos+8].try_into().ok()?) as usize;
        let start=pos+8;
        let end=start.checked_add(size)?;
        if end>wav.len(){return None;}
        if id==b"fmt " {
            if size<16 || wav[start..start+2]!=[1,0] || wav[start+14..start+16]!=[16,0] {return None;}
            format=true;
        }
        if id==b"data" {
            if !format || size%2!=0{return None;}
            for sample in wav[start..end].chunks_exact_mut(2) {
                let v=i16::from_le_bytes([sample[0],sample[1]]) as i32;
                sample.copy_from_slice(&((v*volume.min(100) as i32/100) as i16).to_le_bytes());
            }
            return Some(wav);
        }
        pos=end.checked_add(size%2)?;
    }
    None
}
#[cfg(test)] mod volume_tests {
 use super::*;
 #[test] fn default_volume_and_scaling(){
  assert_eq!(Config::default().volume(0),65);
  let mut w=b"RIFF".to_vec();w.extend(38u32.to_le_bytes());w.extend(b"WAVEfmt ");w.extend(16u32.to_le_bytes());
  w.extend([1,0,1,0,0x44,0xac,0,0,0x88,0x58,1,0,2,0,16,0]);
  w.extend(b"data");w.extend(2u32.to_le_bytes());w.extend(10000i16.to_le_bytes());
  let out=scale_wav(w.clone(),65).unwrap();assert_eq!(&out[out.len()-2..],&6500i16.to_le_bytes());
  assert!(scale_wav(vec![0;12],65).is_none());
 }
}

#[cfg(test)] mod local_format_tests {
    #[test] fn local_format_has_only_date_and_minutes() {
        let s=super::local_datetime(1893499200).unwrap();
        assert_eq!(s.chars().count(),18);
        assert_eq!(&s[10..14]," · ");
        assert!(super::local_datetime(i64::MAX).is_none());
    }
}
