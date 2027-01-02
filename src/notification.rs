use serde::{Deserialize,Serialize};

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum EventKind { OrdinaryFiveHour, OrdinaryWeekly, LowQuota, ExtraordinaryPossible, ExtraordinaryConfirmed, ExtraordinaryApplied, BankedReset }

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Channel { Windows, Mobile }

#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(default)]
pub struct EventChannels { pub windows:bool, pub mobile:bool }
impl Default for EventChannels { fn default()->Self { Self{windows:true,mobile:true} } }

#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(default)]
pub struct DeliveryPreferences { pub events:[EventChannels;7] }
impl Default for DeliveryPreferences { fn default()->Self { Self{events:[EventChannels::default();7]} } }
impl DeliveryPreferences {
    const fn index(event:EventKind)->usize { match event { EventKind::OrdinaryFiveHour=>0,EventKind::OrdinaryWeekly=>1,EventKind::LowQuota=>2,EventKind::ExtraordinaryPossible=>3,EventKind::ExtraordinaryConfirmed=>4,EventKind::ExtraordinaryApplied=>5,EventKind::BankedReset=>6 } }
    pub fn allows(&self,event:EventKind,channel:Channel)->bool { let route=self.events[Self::index(event)];match channel {Channel::Windows=>route.windows,Channel::Mobile=>route.mobile} }
    pub fn set(&mut self,event:EventKind,channel:Channel,value:bool) { let route=&mut self.events[Self::index(event)];match channel {Channel::Windows=>route.windows=value,Channel::Mobile=>route.mobile=value} }
    pub fn toggle(&mut self,cmd:u32)->bool { if !(600..614).contains(&cmd){return false;}let event=match (cmd-600)/2 {0=>EventKind::OrdinaryFiveHour,1=>EventKind::OrdinaryWeekly,2=>EventKind::LowQuota,3=>EventKind::ExtraordinaryPossible,4=>EventKind::ExtraordinaryConfirmed,5=>EventKind::ExtraordinaryApplied,6=>EventKind::BankedReset,_=>return false};let channel=if (cmd-600)%2==0{Channel::Windows}else{Channel::Mobile};let next=!self.allows(event,channel);self.set(event,channel,next);true }
}

/// Compact provider-aware title shared by Windows and ntfy notifications.
pub fn title(provider:usize,event:EventKind)->String {
    let brand=if provider==0{"Codex"}else{"Claude"};
    let state=match event {
        EventKind::OrdinaryFiveHour=>"Renewed",
        EventKind::OrdinaryWeekly=>"Weekly renewed",
        EventKind::LowQuota=>"Low quota",
        EventKind::ExtraordinaryPossible=>"Possible reset",
        EventKind::ExtraordinaryConfirmed=>"Reset confirmed",
        EventKind::ExtraordinaryApplied=>"Reset applied",
        EventKind::BankedReset=>"Bonus reset",
    };
    format!("{brand} · {state}")
}

/// Local wall-clock label paired with the countdown in quota hovers.
pub fn renewal_time_local(reset_at:i64,now:i64)->Option<String> {
    let target=chrono::DateTime::from_timestamp(reset_at,0)?.with_timezone(&chrono::Local);
    let current=chrono::DateTime::from_timestamp(now,0)?.with_timezone(&chrono::Local);
    if target.date_naive()==current.date_naive() {
        Some(format!("{}, {}",crate::i18n::tr("Today"),target.format("%H:%M")))
    } else if crate::i18n::current()==crate::i18n::Language::Spanish {
        Some(target.format("%d/%m, %H:%M").to_string())
    } else {
        Some(target.format("%d %b, %H:%M").to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_and_mobile_routes_are_independent_per_event() {
        let mut routes = DeliveryPreferences::default();
        routes.set(EventKind::OrdinaryFiveHour, Channel::Windows, false);
        routes.set(EventKind::OrdinaryWeekly, Channel::Windows, false);
        assert!(!routes.allows(EventKind::OrdinaryFiveHour, Channel::Windows));
        assert!(routes.allows(EventKind::OrdinaryFiveHour, Channel::Mobile));
        assert!(!routes.allows(EventKind::OrdinaryWeekly, Channel::Windows));
        assert!(routes.allows(EventKind::OrdinaryWeekly, Channel::Mobile));
        for event in [EventKind::ExtraordinaryPossible, EventKind::ExtraordinaryConfirmed,
            EventKind::ExtraordinaryApplied, EventKind::BankedReset] {
            assert!(routes.allows(event, Channel::Windows));
            assert!(routes.allows(event, Channel::Mobile));
        }
    }

    #[test]
    fn old_settings_get_backwards_compatible_routes() {
        let settings: crate::settings::Settings = serde_json::from_str("{} ").unwrap();
        assert!(settings.notifications.allows(EventKind::OrdinaryFiveHour, Channel::Windows));
        assert!(settings.notifications.allows(EventKind::ExtraordinaryApplied, Channel::Mobile));
    }

    #[test]
    fn settings_command_toggles_only_the_selected_event_channel() {
        let mut settings = crate::settings::Settings::default();
        assert!(settings.notifications.toggle(600));
        assert!(!settings.notifications.allows(EventKind::OrdinaryFiveHour, Channel::Windows));
        assert!(settings.notifications.allows(EventKind::OrdinaryFiveHour, Channel::Mobile));
        assert!(settings.notifications.allows(EventKind::OrdinaryWeekly, Channel::Windows));
        assert!(settings.notifications.toggle(602));
        assert!(!settings.notifications.allows(EventKind::OrdinaryWeekly, Channel::Windows));
        assert!(settings.notifications.toggle(608));
        assert!(!settings.notifications.allows(EventKind::ExtraordinaryConfirmed, Channel::Windows));
        assert!(settings.notifications.allows(EventKind::ExtraordinaryConfirmed, Channel::Mobile));
        assert!(!settings.notifications.toggle(614));
    }

    #[test]
    fn custom_routes_survive_settings_serialization_and_restart() {
        let mut settings = crate::settings::Settings::default();
        settings.notifications.set(EventKind::OrdinaryFiveHour, Channel::Windows, false);
        settings.notifications.set(EventKind::OrdinaryWeekly, Channel::Windows, false);
        let json = serde_json::to_string(&settings).unwrap();
        let restarted: crate::settings::Settings = serde_json::from_str(&json).unwrap();
        for event in [EventKind::OrdinaryFiveHour, EventKind::OrdinaryWeekly] {
            assert!(!restarted.notifications.allows(event, Channel::Windows));
            assert!(restarted.notifications.allows(event, Channel::Mobile));
        }
        for event in [EventKind::ExtraordinaryPossible, EventKind::ExtraordinaryConfirmed,
            EventKind::ExtraordinaryApplied, EventKind::BankedReset] {
            assert!(restarted.notifications.allows(event, Channel::Windows));
            assert!(restarted.notifications.allows(event, Channel::Mobile));
        }
    }

    #[test]
    fn compact_titles_follow_provider_and_quota_event_kind() {
        assert_eq!(title(0,EventKind::OrdinaryFiveHour),"Codex · Renewed");
        assert_eq!(title(1,EventKind::OrdinaryWeekly),"Claude · Weekly renewed");
        assert_eq!(title(0,EventKind::ExtraordinaryPossible),"Codex · Possible reset");
        assert_eq!(title(0,EventKind::ExtraordinaryConfirmed),"Codex · Reset confirmed");
        assert_eq!(title(0,EventKind::ExtraordinaryApplied),"Codex · Reset applied");
        assert_eq!(title(1,EventKind::BankedReset),"Claude · Bonus reset");
    }

    #[test]
    fn renewal_datetime_uses_today_or_day_month_and_local_time() {
        use chrono::TimeZone;
        crate::i18n::set(crate::i18n::Language::English);
        let current=chrono::Local.with_ymd_and_hms(2027,1,2,9,0,0).single().unwrap();
        let same_day=chrono::Local.with_ymd_and_hms(2027,1,2,18,42,0).single().unwrap();
        let future_day=chrono::Local.with_ymd_and_hms(2027,1,3,7,5,0).single().unwrap();
        assert_eq!(renewal_time_local(same_day.timestamp(),current.timestamp()).as_deref(),Some("Today, 18:42"));
        assert_eq!(renewal_time_local(future_day.timestamp(),current.timestamp()).as_deref(),Some("03 Jan, 07:05"));
    }
}
