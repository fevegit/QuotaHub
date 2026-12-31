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
    pub topics: [Option<String>;2],
}
impl Config {
    pub fn load()->Self { root().and_then(|p|read_json(&p.join("reset-alerts.json"))).unwrap_or_default() }
    pub fn save(&self)->std::io::Result<()> {
        write_json(&root().ok_or(std::io::ErrorKind::NotFound)?.join("reset-alerts.json"),self)
    }
}
pub fn valid_topic(s:&str)->bool {
    s.len()>=32 && s.len()<=64 && s.bytes().all(|c|c.is_ascii_alphanumeric() || c==b'_' || c==b'-')
}
#[derive(Clone,Debug,Deserialize)]
pub struct Message { pub id:String, pub event:String, pub message:Option<String> }
pub fn messages(data:&[u8])->Vec<Message> {
    String::from_utf8_lossy(data).lines().filter_map(|line|serde_json::from_str::<Message>(line).ok())
        .filter(|m|m.event=="message").collect()
}
#[derive(Default,Serialize,Deserialize)]
pub struct Seen { ids:HashSet<String>, initialized:[bool;2] }
impl Seen {
    pub fn load()->Self { root().and_then(|p|read_json(&p.join("reset-seen.json"))).unwrap_or_default() }
    pub fn save(&self) { if let Some(p)=root(){let _=write_json(&p.join("reset-seen.json"),self);} }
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
        Some(Message{id:format!("status:{id}"),event:"message".into(),message:Some(title.chars().take(180).collect())})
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
