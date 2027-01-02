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
}
