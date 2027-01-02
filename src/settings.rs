//! Local preferences; no credentials or network telemetry.
use serde::{Deserialize,Serialize};
use std::{fs,io,path::{Path,PathBuf}};
#[derive(Clone,Copy,Debug,PartialEq,Serialize,Deserialize)]
#[serde(default)]
pub struct Settings { pub language:crate::i18n::Language, pub dashboard_display:u32, pub provider_widget:bool, pub widget_modes:[u8;2], pub widget_visible:[bool;2], pub unified_hover:bool, pub hover_providers:[bool;2], pub hover_graphs:bool, pub hover_resets:bool, pub widget_reset_indicator:bool, pub green_indicator:bool, pub red_indicator:bool, pub counters:[CounterPrefs;2], pub notifications:crate::notification::DeliveryPreferences, pub defaults_revision:u32, pub interval_secs:u64, pub adaptive_refresh:bool, pub animations:bool, pub keep_history:bool, pub hover:bool, pub show_used:bool, pub alerts:bool, pub threshold:i32, pub reset_alerts:bool, pub layout:crate::layout::Layout, pub provider:crate::provider::Provider }
impl Default for Settings { fn default()->Self{Self{language:Default::default(),dashboard_display:0,provider_widget:false,widget_modes:[0;2],widget_visible:[true;2],unified_hover:false,hover_providers:[true;2],hover_graphs:true,hover_resets:true,widget_reset_indicator:true,green_indicator:true,red_indicator:true,counters:[CounterPrefs::default();2],notifications:Default::default(),defaults_revision:1,interval_secs:60,adaptive_refresh:false,animations:true,keep_history:true,hover:true,show_used:false,alerts:false,threshold:10,reset_alerts:false,layout:Default::default(),provider:Default::default()}} }
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq,Serialize,Deserialize)]
#[serde(default)]
pub struct CounterPrefs {pub icons:Option<bool>,pub used:Option<bool>,pub hover:Option<bool>,pub alerts:Option<bool>,pub threshold:Option<i32>,pub renewal:Option<bool>}
impl Settings {
    pub fn toggle_hover_graphs(&mut self) {self.hover_graphs=!self.hover_graphs;}
    pub fn icons_for(self,i:usize)->bool{self.counters[i].icons.unwrap_or(self.layout.icons)}
    pub fn used_for(self,i:usize)->bool{self.counters[i].used.unwrap_or(self.show_used)}
    pub fn hover_for(self,i:usize)->bool{self.counters[i].hover.unwrap_or(self.hover)}
    pub fn alerts_for(self,i:usize)->bool{self.counters[i].alerts.unwrap_or(self.alerts)}
    pub fn threshold_for(self,i:usize)->i32{self.counters[i].threshold.unwrap_or(self.threshold)}
    pub fn renewal_for(self,i:usize)->bool{self.counters[i].renewal.unwrap_or(self.reset_alerts)}
    pub fn counter_command(&mut self,cmd:u32)->bool{if !(100..132).contains(&cmd){return false;}let i=((cmd-100)/16)as usize;let c=&mut self.counters[i];match (cmd-100)%16{0=>c.icons=Some(true),1=>c.icons=Some(false),2=>c.used=Some(false),3=>c.used=Some(true),4=>c.hover=Some(!c.hover.unwrap_or(self.hover)),5=>c.alerts=Some(!c.alerts.unwrap_or(self.alerts)),6..=8=>c.threshold=Some([5,10,25][((cmd-100)%16-6)as usize]),9=>c.renewal=Some(!c.renewal.unwrap_or(self.reset_alerts)),10=>*c=CounterPrefs::default(),11=>c.threshold=Some(c.threshold.unwrap_or(self.threshold).saturating_sub(1).max(1)),12=>c.threshold=Some(c.threshold.unwrap_or(self.threshold).saturating_add(1).min(100)),_=>return false}true}

    pub fn normalized(mut self)->Self {self.widget_modes=self.widget_modes.map(|m|m.min(3));if ![30,60,120,300].contains(&self.interval_secs){self.interval_secs=60;}if ![5,10,25].contains(&self.threshold){self.threshold=10;}self.layout=self.layout.normalized();for c in &mut self.counters{if c.threshold.is_some_and(|n|!(1..=100).contains(&n)){c.threshold=None;}}self}
    pub fn load()->Self {
        let Some(path)=root().map(|p|p.join("settings.json")) else{return Self::default();};
        let Some(raw)=read_json::<serde_json::Value>(&path) else{return Self::default();};
        let old=raw.get("defaults_revision").is_none();
        let mut s=serde_json::from_value::<Self>(raw).unwrap_or_default().normalized();
        if old {s.layout.icons=true;s.layout.unlocked=true;s.defaults_revision=1;let _=s.save();}
        s
    }
    pub fn save(self)->io::Result<()> {write_json(&root().ok_or_else(||io::Error::new(io::ErrorKind::NotFound,"LocalAppData unavailable"))?.join("settings.json"),&self)}
}
pub fn root()->Option<PathBuf>{std::env::var_os("LOCALAPPDATA").map(PathBuf::from).filter(|p|p.is_absolute()).map(|p|p.join("QuotaHub"))}
pub fn read_json<T:serde::de::DeserializeOwned>(p:&Path)->Option<T>{use std::io::Read;let f=fs::File::open(p).ok()?;let mut bytes=Vec::new();f.take(4*1024*1024+1).read_to_end(&mut bytes).ok()?;if bytes.len()>4*1024*1024{return None;}serde_json::from_slice(&bytes).ok()}
pub fn write_json<T:Serialize>(p:&Path,v:&T)->io::Result<()> {let parent=p.parent().ok_or_else(||io::Error::new(io::ErrorKind::InvalidInput,"No parent"))?;fs::create_dir_all(parent)?;let temp=p.with_extension("tmp");let bytes=serde_json::to_vec(v).map_err(io::Error::other)?;fs::write(&temp,bytes)?;fs::rename(&temp,p).inspect_err(|_|{let _=fs::remove_file(&temp);})}
#[cfg(test)] mod tests{use super::*;#[test]fn defaults_and_validation(){assert_eq!(serde_json::from_str::<Settings>("{}").unwrap(),Settings::default());let s=Settings{interval_secs:0,threshold:99,..Default::default()}.normalized();assert_eq!(s.interval_secs,60);assert_eq!(s.threshold,10);}}

#[cfg(test)]mod storage_tests{use super::*;#[test]fn local_json_can_replace_and_read(){let dir=std::env::temp_dir().join(format!("quotahub-test-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));let path=dir.join("settings.json");write_json(&path,&Settings::default()).unwrap();let changed=Settings{interval_secs:120,..Default::default()};write_json(&path,&changed).unwrap();assert_eq!(read_json::<Settings>(&path),Some(changed));assert!(!path.with_extension("tmp").exists());fs::remove_dir_all(dir).unwrap();}}

#[cfg(test)] mod individual_tests{use super::*;
 #[test]fn old_preferences_inherit(){let s:Settings=serde_json::from_str(r#"{"show_used":true,"threshold":25,"layout":{"icons":false}}"#).unwrap();for i in 0..2{assert!(s.used_for(i));assert_eq!(s.threshold_for(i),25);assert!(!s.icons_for(i));}}
 #[test]fn overrides_follow_identity_after_reorder(){let mut s=Settings::default();assert!(s.counter_command(119));assert!(s.counter_command(124));assert!(s.counter_command(117));s.layout.reverse=true;assert_eq!(s.layout.order(),[1,0]);assert!(s.used_for(1)&&!s.used_for(0));assert_eq!(s.threshold_for(1),25);assert_eq!(s.threshold_for(0),10);assert!(!s.icons_for(1)&&s.icons_for(0));}
 #[test]fn defaults_restore_and_serialization(){let mut s=Settings::default();s.counter_command(104);s.counter_command(105);s.counter_command(109);assert!(!s.hover_for(0)&&s.hover_for(1));assert!(s.alerts_for(0)&&!s.alerts_for(1));assert!(s.renewal_for(0)&&!s.renewal_for(1));let copy:Settings=serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();assert_eq!(copy,s);s.counter_command(110);assert_eq!(s,Settings::default());assert!(!s.counter_command(115));assert!(!s.counter_command(132));}
 #[test]fn invalid_threshold_falls_back(){let mut s=Settings::default();s.counters[1].threshold=Some(101);assert_eq!(s.normalized().threshold_for(1),10);}
 #[test]fn custom_warning_threshold_is_per_counter_and_bounded(){let mut s=Settings::default();assert!(s.counter_command(111));assert_eq!(s.threshold_for(0),9);assert_eq!(s.threshold_for(1),10);assert!(s.counter_command(128));assert_eq!(s.threshold_for(1),11);s.counters[0].threshold=Some(1);assert!(s.counter_command(111));assert_eq!(s.threshold_for(0),1);s.counters[1].threshold=Some(100);assert!(s.counter_command(128));assert_eq!(s.threshold_for(1),100);let mut invalid=Settings::default();invalid.counters[1].threshold=Some(101);assert_eq!(invalid.normalized().threshold_for(1),10);}
}

#[cfg(test)] mod adaptive_tests{use super::*; #[test]fn opt_in_and_old_config(){let mut p:Settings=serde_json::from_str("{} ").unwrap();assert!(!p.adaptive_refresh);p.adaptive_refresh=true;assert!(serde_json::from_str::<Settings>(&serde_json::to_string(&p).unwrap()).unwrap().adaptive_refresh);}}

#[cfg(test)] mod animation_tests {use super::*; #[test] fn animation_preference_defaults_and_roundtrips(){let mut s:Settings=serde_json::from_str("{}").unwrap();assert!(s.animations);s.animations=false;assert!(!serde_json::from_str::<Settings>(&serde_json::to_string(&s).unwrap()).unwrap().animations);}}

#[cfg(test)]mod language_tests{use super::*;#[test]fn old_settings_and_roundtrip(){let mut s:Settings=serde_json::from_str("{}").unwrap();assert_eq!(s.language,crate::i18n::Language::English);s.language=crate::i18n::Language::Spanish;assert_eq!(serde_json::from_str::<Settings>(&serde_json::to_string(&s).unwrap()).unwrap(),s);}}

#[cfg(test)]mod provider_tests{use super::*;use crate::provider::Provider;#[test]fn provider_defaults_to_codex_and_persists(){let mut s:Settings=serde_json::from_str("{}").unwrap();assert_eq!(s.provider,Provider::Codex);s.provider=Provider::Claude;assert_eq!(serde_json::from_str::<Settings>(&serde_json::to_string(&s).unwrap()).unwrap().provider,Provider::Claude);assert_eq!(serde_json::from_str::<Settings>(r#"{"provider":"unknown"}"#).unwrap().provider,Provider::Codex);}}

#[cfg(test)]mod display_tests{use super::*;#[test]fn automatic_default_and_display_roundtrip(){let mut s:Settings=serde_json::from_str("{}").unwrap();assert_eq!(s.dashboard_display,0);s.dashboard_display=3;assert_eq!(serde_json::from_str::<Settings>(&serde_json::to_string(&s).unwrap()).unwrap(),s);}}
#[cfg(test)] mod hover_graph_tests{use super::*;#[test]fn disabling_hover_graphs_keeps_history_collection_enabled(){let mut s=Settings::default();assert!(s.hover_graphs&&s.keep_history);s.toggle_hover_graphs();assert!(!s.hover_graphs&&s.keep_history);let saved=serde_json::from_str::<Settings>(&serde_json::to_string(&s).unwrap()).unwrap();assert!(!saved.hover_graphs&&saved.keep_history);}}
#[cfg(test)] mod indicator_tests{use super::*;#[test]fn color_preferences_are_independent_and_backwards_compatible(){let old:Settings=serde_json::from_str(r#"{"threshold":25}"#).unwrap();assert!(old.green_indicator&&old.red_indicator);let mut s=Settings{green_indicator:false,red_indicator:true,..Default::default()};let encoded=serde_json::to_string(&s).unwrap();let restored=serde_json::from_str::<Settings>(&encoded).unwrap();assert!(!restored.green_indicator&&restored.red_indicator);s.green_indicator=true;assert!(s.green_indicator&&s.red_indicator);s.red_indicator=false;assert!(s.green_indicator&&!s.red_indicator);}}
