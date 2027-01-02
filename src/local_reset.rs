//! Detect quota recoveries from the provider snapshots already collected by QuotaHub.
//! This module never calls a provider and never redeems a reset credit.
use crate::{model::{Snapshot,Window},reset_alerts::Entry,settings::{read_json,root,write_json}};
use serde::{Deserialize,Serialize};

const STATE_FILE:&str="reset-local.json";
const RECOVERY_MIN_PP:i32=35;
const BEFORE_RESET_GUARD_SECS:i64=15*60;
const CORRELATION_SECS:i64=72*60*60;

#[derive(Clone,Copy,Debug,Default,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="snake_case")]
pub enum Classification { #[default] Baseline, NoChange, OrdinaryRenewal, ExtraordinaryApplied, ManualReset, BankedResetAccumulated, AccountChanged, Indeterminate, ReadingError }

#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(default)]
struct Reading { scope:String, fetched_at:i64, five_hour:Option<WindowReading>, weekly:Option<WindowReading>, credits:Option<u64> }
impl Default for Reading {fn default()->Self{Self{scope:String::new(),fetched_at:0,five_hour:None,weekly:None,credits:None}}}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(default)]
struct WindowReading { used:i32, remaining:i32, resets_at:Option<i64> }
impl Default for WindowReading {fn default()->Self{Self{used:0,remaining:0,resets_at:None}}}
impl From<&Window> for WindowReading {fn from(w:&Window)->Self{Self{used:w.used_percent,remaining:w.remaining_percent,resets_at:w.reset_at_unix}}}
impl From<&Snapshot> for Reading {fn from(s:&Snapshot)->Self{Self{scope:s.scope.clone().unwrap_or_default(),fetched_at:s.fetched_at_unix,five_hour:s.five_hour.as_ref().map(Into::into),weekly:s.weekly.as_ref().map(Into::into),credits:s.available_reset_credits}}}

#[derive(Clone,Debug,PartialEq,Eq)]
pub struct WindowChange { pub index:usize, pub before:i32, pub after:i32, pub classification:Classification }
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Event { pub id:String, pub provider:usize, pub classification:Classification, pub changes:Vec<WindowChange>, pub detected_at:i64, pub public_correlated:bool }
#[derive(Default,Serialize,Deserialize)]
#[serde(default)]
pub struct Tracker { previous:[Option<Reading>;2], seen:Vec<String> }

impl Tracker {
    pub fn load()->Self {root().and_then(|p|read_json(&p.join(STATE_FILE))).unwrap_or_default()}
    pub fn save(&self)->std::io::Result<()> {write_json(&root().ok_or(std::io::ErrorKind::NotFound)?.join(STATE_FILE),self)}

    pub fn observe(&mut self,provider:usize,snapshot:&Snapshot,public:&[Entry])->Vec<Event> {
        if provider>1 {return Vec::new();}
        let current=Reading::from(snapshot);
        let Some(scope)=snapshot.scope.as_deref().filter(|s|!s.is_empty()) else {
            return Vec::new();
        };
        if current.five_hour.is_none() && current.weekly.is_none() {return Vec::new();}
        let Some(previous)=self.previous[provider].as_ref() else {
            self.previous[provider]=Some(current); return Vec::new();
        };
        if previous.scope.is_empty() {
            self.previous[provider]=Some(current); return Vec::new();
        }
        if previous.scope!=scope {
            let id=format!("account-change:{provider}:{}:{}",previous.fetched_at,current.fetched_at);
            let event=Event{id:id.clone(),provider,classification:Classification::AccountChanged,changes:Vec::new(),detected_at:current.fetched_at,public_correlated:false};
            self.previous[provider]=Some(current);
            if self.seen.iter().any(|x|x==&id){return Vec::new();}
            self.seen.push(id);return vec![event];
        }
        if current.fetched_at<=previous.fetched_at {return Vec::new();}
        let at=snapshot.fetched_at_unix;
        let correlated=public.iter().any(|e| e.provider==provider && !e.is_test() && {
            (e.is_announcement()||e.is_public_application()) && e.observed<=at && at.saturating_sub(e.observed)<=CORRELATION_SECS
        });
        let mut changes=Vec::new();
        for (index,(old,new)) in [(&previous.five_hour,&current.five_hour),(&previous.weekly,&current.weekly)].into_iter().enumerate() {
            let (Some(old),Some(new))=(old,new) else {continue;};
            if new.remaining-old.remaining<20 {continue;}
            let class=classify_window(old,new,previous.credits,current.credits,at,correlated);
            changes.push(WindowChange{index,before:old.remaining,after:new.remaining,classification:class});
        }
        let credit_gain=previous.credits.zip(current.credits).filter(|(before,after)|after>before);
        if changes.is_empty() {
            self.previous[provider]=Some(current);
            let Some((before,after))=credit_gain else{return Vec::new();};
            let id=format!("{provider}:{scope}:banked-credit:{before}:{after}");
            if self.seen.iter().any(|x|x==&id){return Vec::new();}
            self.seen.push(id.clone());if self.seen.len()>256{self.seen.drain(..self.seen.len()-256);}
            return vec![Event{id,provider,classification:Classification::BankedResetAccumulated,changes:Vec::new(),detected_at:at,public_correlated:false}];
        }
        self.previous[provider]=Some(current);
        let classification=if changes.iter().any(|c|c.classification==Classification::ManualReset){Classification::ManualReset}
            else if changes.iter().any(|c|c.classification==Classification::ExtraordinaryApplied){Classification::ExtraordinaryApplied}
            else if changes.iter().all(|c|c.classification==Classification::OrdinaryRenewal){Classification::OrdinaryRenewal}
            else {Classification::Indeterminate};
        let id=format!("{provider}:{scope}:{}:{}",at,changes.iter().map(|c|format!("{}-{}-{}-{:?}",c.index,c.before,c.after,c.classification)).collect::<Vec<_>>().join(","));
        if self.seen.iter().any(|x|x==&id) {return Vec::new();}
        self.seen.push(id.clone());if self.seen.len()>256 {self.seen.drain(..self.seen.len()-256);}
        vec![Event{id,provider,classification,changes,detected_at:at,public_correlated:correlated}]
    }

    pub fn last_error(provider:usize)->Classification {if provider<2 {Classification::ReadingError}else{Classification::Indeterminate}}
}

fn classify_window(old:&WindowReading,new:&WindowReading,old_credits:Option<u64>,new_credits:Option<u64>,at:i64,correlated:bool)->Classification {
    if old.resets_at.is_some_and(|t|t<=at.saturating_add(BEFORE_RESET_GUARD_SECS)) {return Classification::OrdinaryRenewal;}
    if old_credits.zip(new_credits).is_some_and(|(a,b)|b<a) {return Classification::ManualReset;}
    let restored=new.remaining>=90 && old.used>=50 && new.remaining-old.remaining>=RECOVERY_MIN_PP;
    if !restored {return Classification::Indeterminate;}
    let reset_was_future=old.resets_at.is_some_and(|t|t>at.saturating_add(BEFORE_RESET_GUARD_SECS));
    let new_schedule_valid=new.resets_at.is_some_and(|n|n>at && old.resets_at.is_some_and(|o|n>=o.saturating_sub(BEFORE_RESET_GUARD_SECS)));
    if reset_was_future && new_schedule_valid && (old_credits.zip(new_credits).is_some_and(|(a,b)|b>=a)||correlated) {Classification::ExtraordinaryApplied}
    else {Classification::Indeterminate}
}

pub fn event_message(event:&Event)->String {
    let provider=if event.provider==0{"Codex"}else{"Claude"};
    let state=crate::i18n::tr(match event.classification {Classification::ExtraordinaryApplied=>"Extraordinary reset applied",Classification::ManualReset=>"Banked reset used",Classification::BankedResetAccumulated=>"Banked reset credit available",Classification::OrdinaryRenewal=>"Ordinary renewal",Classification::AccountChanged=>"Account changed",_=>"Quota recovery needs review"});
    let changes=event.changes.iter().map(|c|format!("{}: {}% → {}%",crate::i18n::tr(if c.index==0{"5-hour limit"}else{"Weekly limit"}),c.before,c.after)).collect::<Vec<_>>().join("\n");
    let detected=crate::reset_alerts::local_datetime(event.detected_at).unwrap_or_else(||"Unknown".into());
    let origin=crate::i18n::tr(if event.public_correlated{"Direct account reading; correlated with a prior public announcement."}else{"Detected directly in your account."});
    format!("{provider} — {state}.\n{changes}\n{origin}\n{}: {detected}. {}",crate::i18n::tr("Detection time"),crate::i18n::tr("Application time: unknown."))
}

/// Short native and mobile copy for reset changes whose classification is supported by account
/// readings. Public-feed announcements and applications use their own notification copy.
pub fn notification_content(event:&Event)->Option<(String,String)> {
    let kind=match event.classification {
        Classification::ExtraordinaryApplied=>crate::notification::EventKind::ExtraordinaryApplied,
        Classification::ManualReset|Classification::BankedResetAccumulated=>crate::notification::EventKind::BankedReset,
        Classification::OrdinaryRenewal=>if event.changes.iter().any(|change|change.index==0){crate::notification::EventKind::OrdinaryFiveHour}else{crate::notification::EventKind::OrdinaryWeekly},
        _=>return None,
    };
    let changes=if event.changes.is_empty(){crate::i18n::tr("A banked reset credit was added.").to_string()}else{event.changes.iter().map(|c|format!("{} {}% → {}%",crate::i18n::tr(if c.index==0{"5-hour limit"}else{"Weekly limit"}),c.before,c.after)).collect::<Vec<_>>().join(" · ")};
    let detected=crate::reset_alerts::local_datetime(event.detected_at).unwrap_or_else(||"Unknown".into());
    let mut status=crate::i18n::tr("Confirmed in account").to_string();
    if event.public_correlated {status.push_str(&format!(" · {}",crate::i18n::tr("Correlated with public announcement")));}
    let timing=format!("{} {detected} · {}",crate::i18n::tr("Detected"),crate::i18n::tr("Application time: unknown."));
    Some((crate::notification::title(event.provider,kind),format!("{changes}\n{status} · {timing}")))
}

pub fn public_application_already_notified(entries:&[Entry],provider:usize,detected_at:i64)->bool {
    entries.iter().any(|e|e.provider==provider && e.is_public_application() && e.observed>0 &&
        e.observed.saturating_add(6*3600)>=detected_at && e.observed<=detected_at.saturating_add(60))
}

#[cfg(test)] mod tests {
    use super::*;
    fn snap(scope:&str,at:i64,weekly:i32,reset:i64,credits:Option<u64>)->Snapshot {Snapshot{scope:Some(scope.into()),fetched_at_unix:at,weekly:Some(Window{used_percent:100-weekly,remaining_percent:weekly,duration_minutes:10080,reset_at_unix:Some(reset)}),available_reset_credits:credits,..Default::default()}}
    fn detect(old:Snapshot,new:Snapshot,public:Vec<Entry>)->Classification {let mut tracker=Tracker::default();tracker.observe(0,&old,&[]);tracker.observe(0,&new,&public).first().map_or(Classification::NoChange,|e|e.classification)}
    #[test] fn extraordinary_weekly_8_to_100_with_future_renewal_and_unchanged_credits(){assert_eq!(detect(snap("a",1000,8,900000,Some(2)),snap("a",1100,100,900000,Some(2)),vec![]),Classification::ExtraordinaryApplied);}
    #[test] fn ordinary_weekly_renewal_is_not_extraordinary(){assert_eq!(detect(snap("a",1000,8,1090,Some(2)),snap("a",1100,100,900000,Some(2)),vec![]),Classification::OrdinaryRenewal);}
    #[test] fn five_hour_renewal_is_ordinary(){assert_eq!(detect(snap("a",1000,20,1090,None),snap("a",1100,100,19000,None),vec![]),Classification::OrdinaryRenewal);}
    #[test] fn a_spent_banked_reset_identifies_manual_recovery(){assert_eq!(detect(snap("a",1000,8,900000,Some(2)),snap("a",1100,100,900000,Some(1)),vec![]),Classification::ManualReset);}
    #[test] fn account_change_never_becomes_a_reset(){let mut t=Tracker::default();t.observe(0,&snap("a",1000,8,900000,Some(2)),&[]);let e=t.observe(0,&snap("b",1100,100,900000,Some(2)),&[]);assert_eq!(e.first().map(|e|e.classification),Some(Classification::AccountChanged));}
    #[test] fn missing_identity_and_empty_readings_do_not_replace_baseline(){let mut t=Tracker::default();t.observe(0,&snap("a",1000,8,900000,Some(2)),&[]);let missing=Snapshot{scope:None,fetched_at_unix:1050,..Default::default()};assert!(t.observe(0,&missing,&[]).is_empty());let empty=Snapshot{scope:Some("a".into()),fetched_at_unix:1060,..Default::default()};assert!(t.observe(0,&empty,&[]).is_empty());assert_eq!(t.observe(0,&snap("a",1100,100,900000,Some(2)),&[])[0].classification,Classification::ExtraordinaryApplied);}
    #[test] fn missing_credit_and_no_public_context_is_indeterminate(){assert_eq!(detect(snap("a",1000,8,900000,None),snap("a",1100,100,900000,None),vec![]),Classification::Indeterminate);}
    #[test] fn incomplete_or_implausible_readings_are_indeterminate(){assert_eq!(detect(snap("a",1000,40,900000,Some(2)),snap("a",1100,75,900000,Some(2)),vec![]),Classification::Indeterminate);assert_eq!(detect(snap("a",1000,8,900000,Some(2)),snap("a",1100,100,900,None),vec![]),Classification::Indeterminate);}
    #[test] fn public_announcement_disambiguates_provider_without_credit_api(){let event=Entry{provider:0,message:"Reset anunciado\nannounced 1970-01-01T00:18:00Z".into(),observed:1050};assert_eq!(detect(snap("a",1000,8,900000,None),snap("a",1100,100,900000,None),vec![event]),Classification::ExtraordinaryApplied);}
    #[test] fn read_errors_do_not_change_the_saved_baseline(){assert_eq!(Tracker::last_error(1),Classification::ReadingError);}
    #[test] fn recent_public_application_suppresses_duplicate_local_delivery(){let e=Entry{provider:0,message:"Reset applied".into(),observed:1050};assert!(public_application_already_notified(&[e.clone()],0,1100));assert!(!public_application_already_notified(&[e],1,1100));}
    #[test] fn persisted_baseline_detects_a_reset_after_restart_without_duplicates(){let mut first=Tracker::default();first.observe(0,&snap("a",1000,8,900000,Some(2)),&[]);let json=serde_json::to_string(&first).unwrap();let mut resumed:Tracker=serde_json::from_str(&json).unwrap();let next=snap("a",1100,100,900000,Some(2));let events=resumed.observe(0,&next,&[]);assert_eq!(events[0].classification,Classification::ExtraordinaryApplied);assert!(resumed.observe(0,&next,&[]).is_empty());}
    #[test] fn increasing_banked_credit_is_a_separate_persisted_event(){let mut t=Tracker::default();t.observe(0,&snap("a",1000,30,900000,Some(1)),&[]);let event=t.observe(0,&snap("a",1100,30,900000,Some(2)),&[]);assert_eq!(event.len(),1);assert_eq!(event[0].classification,Classification::BankedResetAccumulated);assert!(t.observe(0,&snap("a",1100,30,900000,Some(2)),&[]).is_empty());}
}

#[cfg(test)] mod notification_copy_tests {
    use super::*;
    fn event(classification:Classification)->Event {Event{id:"e".into(),provider:0,classification,changes:vec![WindowChange{index:1,before:8,after:100,classification}],detected_at:1_798_894_320,public_correlated:true}}
    #[test] fn account_notifications_distinguish_reset_kinds_and_confirm_source(){
        let extraordinary=notification_content(&event(Classification::ExtraordinaryApplied)).unwrap();
        assert_eq!(extraordinary.0,"Codex · Reset applied");assert!(extraordinary.1.contains("Confirmed in account"));assert!(extraordinary.1.contains("Application time: unknown."));assert!(extraordinary.1.contains("Correlated with public announcement"));
        assert_eq!(notification_content(&event(Classification::ManualReset)).unwrap().0,"Codex · Bonus reset");
        assert_eq!(notification_content(&event(Classification::BankedResetAccumulated)).unwrap().0,"Codex · Bonus reset");
        assert_eq!(notification_content(&event(Classification::OrdinaryRenewal)).unwrap().0,"Codex · Weekly renewed");
        assert!(notification_content(&event(Classification::Indeterminate)).is_none());
    }
}
