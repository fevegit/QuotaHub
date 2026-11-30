//! Taskbar layout preferences and native bridge input decoding.
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layout {
    pub individual: bool,
    pub vertical: bool,
    pub icons: bool,
    pub reverse: bool,
    pub unlocked: bool,
    pub group_anchor: i32,
    pub central_position: bool,
    pub app_gap: i32,
    pub anchors: [i32; 2],
}
impl Default for Layout { fn default()->Self {Self{individual:false,vertical:false,icons:true,reverse:false,unlocked:true,group_anchor:-1,central_position:false,app_gap:-1,anchors:[-1;2]}} }
impl Layout {
    pub fn set_grouped(&mut self, vertical: bool) { self.individual = false; self.vertical = vertical; }
    pub fn set_individual(&mut self) { self.individual = true; self.vertical = false; }
    pub fn toggle_central_position(&mut self) { self.central_position = !self.central_position; self.app_gap = -1; }
    pub fn normalized(mut self) -> Self { self.group_anchor=valid_anchor(self.group_anchor); self.app_gap=valid_anchor(self.app_gap); self.anchors=self.anchors.map(valid_anchor); self }
    pub fn after_batteryhub(&mut self) { self.group_anchor=4095; self.anchors=[4095;2]; }
    pub fn after_tray_chevron(&mut self) { self.central_position=false; self.group_anchor=-1; self.app_gap=-1; self.anchors=[-1;2]; }
    pub fn is_after_tray_chevron(&self) -> bool { !self.central_position && self.group_anchor==-1 && (!self.individual || self.anchors==[-1;2]) }
    pub fn order(self) -> [usize;2] { if self.reverse {[1,0]} else {[0,1]} }
    pub fn stacked(self) -> bool { self.vertical && !self.individual }
    pub fn reset_position(&mut self) { self.central_position=false; self.group_anchor=-1; self.app_gap=-1; self.anchors=[-1;2]; self.reverse=false; self.unlocked=true; }
    pub fn group_drop(&mut self, raw:usize) -> bool {
        if !self.unlocked || self.individual || raw>=4096 {return false;}
        self.group_anchor=raw as i32; true
    }
    pub fn module_drop(&mut self, index:usize, packed:u32) -> bool {
        if !self.unlocked || !self.individual || index>=2 || packed & 0xff000000 !=0 {return false;}
        let anchor=packed as u16 as i16 as i32;
        let target=((packed>>16)&0x7f) as usize;
        let before=packed & (1<<23)!=0;
        if !(0..4096).contains(&anchor)||target>2||(before&&target==0){return false;}
        let source=self.order()[index]; self.anchors[source]=anchor;
        if target!=0 && target-1!=index && (self.anchors[self.order()[target-1]]==anchor||self.anchors[self.order()[target-1]]==-1) { self.reverse=if before{source==1}else{source==0}; }
        true
    }
}
fn valid_anchor(v:i32)->i32 {if (-1..4096).contains(&v){v}else{-1}}
#[cfg(test)] mod tests {use super::*;
#[test] fn grouped_and_individual_are_exclusive(){let l=Layout{vertical:true,individual:true,..Layout::default()};assert!(!l.stacked());assert!(Layout{individual:false,..l}.stacked());}
#[test] fn central_position_is_independent_from_grouped_and_individual_layouts(){let mut l=Layout{central_position:true,app_gap:12,..Layout::default()};l.set_individual();assert!(l.central_position&&l.individual);l.set_grouped(false);assert!(l.central_position&&!l.individual);l.set_individual();l.toggle_central_position();assert!(!l.central_position&&l.individual);assert_eq!(l.app_gap,-1);}
#[test] fn grouped_drop_requires_unlock(){let mut l=Layout{unlocked:false,..Layout::default()};assert!(!l.group_drop(3));l.unlocked=true;assert!(l.group_drop(3));assert_eq!(l.group_anchor,3);assert!(!l.group_drop(65535));}
#[test] fn module_anchors_follow_quota_identity(){let mut l=Layout{individual:true,unlocked:true,..Layout::default()};assert!(l.module_drop(0,3));assert!(l.module_drop(1,3|(1<<16)|(1<<23)));assert_eq!(l.order(),[1,0]);assert_eq!(l.anchors,[3,3]);assert!(l.module_drop(0,5));assert_eq!(l.anchors,[3,5]);}
#[test] fn invalid_positions_recover(){let mut l=Layout{anchors:[-99,9000],group_anchor:9000,..Layout::default()}.normalized();assert_eq!(l.anchors,[-1,-1]);assert_eq!(l.group_anchor,-1);l.reverse=true;l.reset_position();assert_eq!(l,Layout::default());}
}

#[cfg(test)] mod peer_tests {use super::*; #[test] fn default_icons_unlocked_and_peer_anchor_roundtrips(){let mut l=Layout::default();assert!(l.icons&&l.unlocked);l.after_batteryhub();assert_eq!(l.group_anchor,4095);assert_eq!(l.anchors,[4095,4095]);let json=serde_json::to_string(&l).unwrap();assert_eq!(serde_json::from_str::<Layout>(&json).unwrap().normalized(),l);assert!(l.group_drop(4095));l.individual=true;assert!(l.module_drop(1,4095));l.reset_position();assert!(l.unlocked);}
#[test] fn tray_chevron_position_restores_the_legacy_side_slot_without_resetting_layout(){let mut l=Layout{individual:true,reverse:true,unlocked:false,group_anchor:8,central_position:true,app_gap:2,anchors:[4,6],..Layout::default()};l.after_tray_chevron();assert!(l.is_after_tray_chevron());assert!(l.individual&&l.reverse&&!l.unlocked);assert_eq!(l.group_anchor,-1);assert_eq!(l.app_gap,-1);assert_eq!(l.anchors,[-1,-1]);}}
#[cfg(test)] mod reset_tests {use super::*; #[test] fn reset_leaves_central_mode_and_restores_after_chevron(){let mut l=Layout{individual:true,central_position:true,group_anchor:9,app_gap:3,anchors:[2,4],..Layout::default()};l.reset_position();assert!(!l.central_position);assert!(l.is_after_tray_chevron());assert!(l.individual&&l.unlocked);}}

/// BatteryHub horizontal strip height (physical pixels), bounded by our bridge protocol.
pub fn taskbar_surface_height(measured:i32,dpi:u32)->i32 {
    let dpi=dpi.clamp(96,480) as i64;
    let px=|v:i64| ((v*dpi+48)/96) as i32;
    let h=if measured>0{measured}else{px(48)};
    h.clamp(px(24),px(64).min(256))
}
#[cfg(test)] mod height_tests {use super::*;
    #[test] fn matches_full_taskbar_height(){assert_eq!(taskbar_surface_height(48,96),48);assert_eq!(taskbar_surface_height(60,120),60);assert_eq!(taskbar_surface_height(32,96),32);}
    #[test] fn safe_fallback_and_protocol_limit(){assert_eq!(taskbar_surface_height(0,96),48);assert_eq!(taskbar_surface_height(1,96),24);assert_eq!(taskbar_surface_height(999,480),256);}
}

/// BatteryHub's horizontal layout: 8 DIP outer padding, 14 DIP between items.
/// Each hit region owns half of the intervening gap. Individual hover plates
/// extend 7 DIP on both sides of the ink, clipped to their own module.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct StripGeometry { pub width:i32, pub ink_x:[i32;2], pub hits:[(i32,i32);2], pub plates:[(i32,i32);2] }
pub fn strip_geometry(ink:[i32;2],pad:i32,gap:i32)->StripGeometry {
    let ink=ink.map(|n|n.max(1)); let pad=pad.max(0);let gap=gap.max(0);
    let a=pad;let b=a+ink[0]+gap;let w=b+ink[1]+pad;let half=gap/2;
    let split=a+ink[0]+half;
    StripGeometry{width:w,ink_x:[a,b],hits:[(0,split),(split,w)],plates:[((a-half).max(0),(a+ink[0]+half).min(split)),((b-half).max(split),(b+ink[1]+half).min(w))]}
}
#[cfg(test)]mod strip_tests{use super::*;
 #[test]fn original_horizontal_padding(){let g=strip_geometry([42,41],8,14);assert_eq!(g.width,113);assert_eq!(g.ink_x,[8,64]);assert_eq!(g.hits,[(0,57),(57,113)]);assert_eq!(g.plates,[(1,57),(57,112)]);}
 #[test]fn different_text_width_and_odd_gap(){let g=strip_geometry([30,51],10,17);assert_eq!(g.width,118);assert_eq!(g.hits,[(0,48),(48,118)]);assert_eq!(g.ink_x,[10,57]);assert_eq!(g.plates,[(2,48),(49,116)]);}
}


/// Grouped horizontal motion, using BatteryHub's 220 ms cubic ease-out.
/// Coordinates are indexed by quota identity, never by visual order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StripPose { pub width: i32, pub x: [i32; 2] }
pub const STRIP_SLIDE_MS: u64 = 220;
impl StripPose {
    pub fn from_order(width: i32, origins: [i32; 2], order: [usize; 2]) -> Self {
        let mut x = [0; 2];
        for slot in 0..2 { x[order[slot]] = origins[slot]; }
        Self { width, x }
    }
    pub fn towards(self, target: Self, ink: [i32; 2], elapsed_ms: u64) -> Self {
        if elapsed_ms >= STRIP_SLIDE_MS { return target; }
        let left = (1.0 - elapsed_ms as f64 / STRIP_SLIDE_MS as f64).powi(3);
        let mix = |a:i32,b:i32| (b as f64 + (a-b) as f64 * left).round() as i32;
        let width = mix(self.width,target.width).max(ink[0].max(ink[1])).max(2);
        // The notification strip is anchored at its right edge. Interpolate distances
        // from that edge, not absolute desktop positions.
        let x = std::array::from_fn(|i| (width - mix(self.width-self.x[i],target.width-target.x[i])).clamp(0,(width-ink[i]).max(0)));
        Self { width, x }
    }
}

#[cfg(test)] mod strip_motion_tests {
    use super::*;
    #[test] fn identity_survives_reversed_order() {
        let a=StripPose::from_order(100,[8,60],[0,1]);
        let b=StripPose::from_order(100,[8,60],[1,0]);
        assert_eq!(a.x,[8,60]); assert_eq!(b.x,[60,8]);
        assert_eq!(a.towards(b,[30,30],0),a);
        assert_eq!(a.towards(b,[30,30],220),b);
        let m=a.towards(b,[30,30],110); assert!(m.x[0]>34&&m.x[0]<60); assert!(m.x[1]<34&&m.x[1]>8);
    }
    #[test] fn width_changes_do_not_stretch_glyphs() {
        let a=StripPose{width:100,x:[8,60]};let b=StripPose{width:110,x:[8,70]};
        for t in 0..=220 {let p=a.towards(b,[40,32],t);assert!((100..=110).contains(&p.width));for i in 0..2{assert!(p.x[i]>=0&&p.x[i]+[40,32][i]<=p.width);}}
        assert_eq!(a.towards(b,[40,32],220),b);
    }
    #[test] fn interrupted_motion_starts_at_current_pose() {
        let a=StripPose{width:100,x:[8,60]};let b=StripPose{width:120,x:[8,80]};let mid=a.towards(b,[32,32],55);
        assert_eq!(mid.towards(a,[32,32],0),mid);
    }
}

/// Independent native modules own their own bitmap crop. Keep the animation
/// in module-local coordinates; the combined strip is only a transport atlas.
/// Both arrays are keyed by quota identity, never by the visual slot index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IndividualPose { pub widths: [i32; 2], pub local_x: [i32; 2] }
impl IndividualPose {
    pub fn from_order(widths: [i32; 2], local_x: [i32; 2], order: [usize; 2]) -> Self {
        let mut out = Self { widths: [0; 2], local_x: [0; 2] };
        for slot in 0..2 {
            out.widths[order[slot]] = widths[slot];
            out.local_x[order[slot]] = local_x[slot];
        }
        out
    }
    pub fn towards(self, target: Self, ink: [i32; 2], elapsed_ms: u64) -> Self {
        if elapsed_ms >= STRIP_SLIDE_MS { return target; }
        let left = (1.0 - elapsed_ms as f64 / STRIP_SLIDE_MS as f64).powi(3);
        let mix = |a: i32, b: i32| (b as f64 + (a-b) as f64 * left).round() as i32;
        let widths = std::array::from_fn(|i| mix(self.widths[i],target.widths[i]).max(ink[i]).max(1));
        let local_x = std::array::from_fn(|i| {
            let right = mix(self.widths[i]-self.local_x[i],target.widths[i]-target.local_x[i]);
            (widths[i]-right).clamp(0,(widths[i]-ink[i]).max(0))
        });
        Self { widths, local_x }
    }
    /// Return the transport atlas and exact boundary between its two crops.
    pub fn atlas(self, order: [usize; 2]) -> (StripPose, i32) {
        let split = self.widths[order[0]];
        let strip = StripPose::from_order(self.widths[0]+self.widths[1],
            [self.local_x[order[0]],split+self.local_x[order[1]]],order);
        (strip,split)
    }
}

/// Changing native anchors or order rebuilds the XAML slots. Do not interpolate
/// through that rebuild: a crop must always match its real native module ID.
pub fn same_individual_slots(old: Layout, new: Layout) -> bool {
    old.individual && new.individual && old.order()==new.order() && old.anchors==new.anchors
        && old.group_anchor==new.group_anchor && old.unlocked==new.unlocked
}

#[cfg(test)] mod individual_motion_tests {
    use super::*;
    #[test] fn atlas_tracks_identity_in_both_orders() {
        let p=IndividualPose::from_order([51,61],[8,7],[1,0]);
        assert_eq!(p.widths,[61,51]);
        assert_eq!(p.atlas([1,0]),(StripPose{width:112,x:[58,8]},51));
        assert_eq!(p.atlas([0,1]),(StripPose{width:112,x:[7,69]},61));
    }
    #[test] fn independent_widths_never_clip_or_cross_crops() {
        let a=IndividualPose{widths:[54,70],local_x:[7,7]};
        let b=IndividualPose{widths:[69,54],local_x:[7,7]};
        let ink=[55,40];
        for t in 0..=STRIP_SLIDE_MS {
            let p=a.towards(b,ink,t);
            for i in 0..2 {assert!(p.local_x[i]>=0&&p.local_x[i]+ink[i]<=p.widths[i]);}
            for order in [[0,1],[1,0]] {
                let (atlas,split)=p.atlas(order);
                assert!(atlas.x[order[0]]+ink[order[0]]<=split);
                assert!(atlas.x[order[1]]>=split&&atlas.x[order[1]]+ink[order[1]]<=atlas.width);
            }
        }
        assert_eq!(a.towards(b,ink,220),b);
    }
    #[test] fn unchanged_module_stays_unchanged_and_interrupts_continue() {
        let a=IndividualPose{widths:[54,70],local_x:[7,7]};
        let b=IndividualPose{widths:[54,54],local_x:[7,7]};
        let p=a.towards(b,[40,40],55);
        assert_eq!((p.widths[0],p.local_x[0]),(54,7));
        assert_eq!(p.towards(a,[40,40],0),p);
        assert_eq!(p.towards(a,[40,40],220),a);
    }
    #[test] fn native_reorder_anchor_lock_and_mode_changes_snap() {
        let a=Layout{individual:true,..Layout::default()};
        assert!(same_individual_slots(a,Layout{icons:false,..a}));
        assert!(!same_individual_slots(a,Layout{reverse:true,..a}));
        assert!(!same_individual_slots(a,Layout{anchors:[3,-1],..a}));
        assert!(!same_individual_slots(a,Layout{unlocked:false,..a}));
        assert!(!same_individual_slots(a,Layout{individual:false,..a}));
    }
}
