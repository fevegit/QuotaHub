//! BatteryHub card timing and union geometry, independent of Win32 for unit tests.
pub const QUOTA_ICONS:[&str;2]=["\u{e916}","\u{e787}"];
/// Both the local preference and Windows accessibility preference must permit motion.
pub fn animations_allowed(local:bool,system:bool)->bool{local&&system}
pub const SHOW_MS:u64=160;
pub const HIDE_MS:u64=110;
pub const CROSS_MS:u64=130;
pub const AWAY_MS:u64=300;
pub const FRAME_MS:u32=15;
pub const IDLE_MS:u32=50;
pub fn show_ease(t:f32)->f32{1.-(1.-t.clamp(0.,1.)).powi(3)}
pub fn cross_ease(t:f32)->f32{let t=t.clamp(0.,1.);if t<0.5{4.*t*t*t}else{1.-(-2.*t+2.).powi(3)/2.}}
pub fn card_alpha(start:u8,t:f32,showing:bool)->u8{let t=t.clamp(0.,1.);let a=start as f32/255.;((if showing{a+(1.-a)*show_ease(t)}else{a*(1.-t)})*255.).round()as u8}
pub fn union_surface(from:i32,to:i32,drawn:i32,width:i32)->(i32,i32,i32){let left=from.min(to);let right=from.max(to)+width;(left,right-left,(drawn-left).clamp(0,right-left-width))}
#[cfg(test)]mod tests{use super::*;
#[test]fn fade_endpoints(){assert_eq!(card_alpha(0,0.,true),0);assert_eq!(card_alpha(0,1.,true),255);assert_eq!(card_alpha(91,0.,false),91);assert_eq!(card_alpha(91,1.,false),0);assert_eq!(card_alpha(91,0.,true),91);}
#[test]fn cross_midpoint_and_bounds(){assert_eq!(cross_ease(0.),0.);assert_eq!(cross_ease(0.5),0.5);assert_eq!(cross_ease(1.),1.);assert_eq!(union_surface(100,160,130,300),(100,360,30));assert_eq!(union_surface(160,100,130,300),(100,360,30));}}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum DashHit{Quota(usize),Tab(usize),Range(usize),Settings,Refresh,Preference(u32),Back,SettingsPage(usize),ManageUsage,ExportCsv,InstallUpdate}
pub fn dashboard_hit(x:f32,y:f32,tab:usize,busy:bool)->Option<DashHit>{
 DashboardLayout::new(DASH_WIDTH,DASH_HEIGHT).hit(x,y,tab,busy)
}
#[cfg(test)]mod hit_tests{use super::*;#[test]fn only_visible_active_controls_hit(){assert_eq!(dashboard_hit(50.,30.,0,false),Some(DashHit::Quota(0)));assert_eq!(dashboard_hit(760.,30.,0,true),None);assert_eq!(dashboard_hit(750.,250.,1,false),Some(DashHit::Range(4)));assert_eq!(dashboard_hit(750.,250.,0,false),None);assert_eq!(dashboard_hit(550.,250.,1,false),None);}}

// One geometry source for painting and input in the graphical settings page.
#[derive(Clone,Copy)]pub struct SettingControl{pub cmd:u32,pub label:&'static str,pub x:f32,pub y:f32,pub w:f32}
pub const CONTROLS:&[SettingControl]=&[
 SettingControl{cmd:40,label:"Horizontal",x:44.,y:112.,w:115.},
 SettingControl{cmd:41,label:"Vertical",x:167.,y:112.,w:115.},
 SettingControl{cmd:42,label:"Individual",x:290.,y:112.,w:115.},
 SettingControl{cmd:48,label:"Icons",x:44.,y:190.,w:115.},
 SettingControl{cmd:49,label:"Text labels",x:167.,y:190.,w:115.},
 SettingControl{cmd:50,label:"Remaining",x:44.,y:268.,w:115.},
 SettingControl{cmd:51,label:"Used",x:167.,y:268.,w:115.},
 SettingControl{cmd:44,label:"Reverse order",x:44.,y:346.,w:170.},
 SettingControl{cmd:45,label:"Lock position",x:226.,y:346.,w:179.},
 SettingControl{cmd:11,label:"Hover cards",x:44.,y:424.,w:170.},
 SettingControl{cmd:15,label:"Animations",x:226.,y:424.,w:179.},
 SettingControl{cmd:47,label:"After BatteryHub",x:44.,y:502.,w:170.},
 SettingControl{cmd:46,label:"Reset position",x:226.,y:502.,w:179.},
 SettingControl{cmd:20,label:"30s",x:444.,y:112.,w:75.},
 SettingControl{cmd:21,label:"1 min",x:527.,y:112.,w:75.},
 SettingControl{cmd:22,label:"2 min",x:610.,y:112.,w:75.},
 SettingControl{cmd:23,label:"5 min",x:693.,y:112.,w:75.},
 SettingControl{cmd:12,label:"Save history",x:444.,y:190.,w:160.},
 SettingControl{cmd:crate::monitor::COMMAND,label:"Follow cursor",x:626.,y:190.,w:170.},
 SettingControl{cmd:24,label:"Adaptive refresh",x:444.,y:412.,w:170.},
 SettingControl{cmd:crate::startup::COMMAND,label:"Start with Windows",x:626.,y:412.,w:170.},
 SettingControl{cmd:13,label:"Low quota alerts",x:444.,y:268.,w:170.},
 SettingControl{cmd:14,label:"Renewal alerts",x:626.,y:268.,w:170.},
 SettingControl{cmd:25,label:"5%",x:444.,y:346.,w:100.},
 SettingControl{cmd:26,label:"10%",x:552.,y:346.,w:100.},
 SettingControl{cmd:27,label:"25%",x:660.,y:346.,w:100.},
 ];
pub const SETTINGS_ITEMS:[&str;9]=["General","Providers","Widget","Hover","Notifications","Reset Alerts","Appearance","Advanced","About"];
pub const SETTINGS_PAGES:[usize;9]=[3,4,7,8,9,6,10,11,12];
pub const WIDGET_CONTROLS:&[SettingControl]=&[
 SettingControl{cmd:540,label:"Provider widget",x:44.,y:112.,w:170.},
 SettingControl{cmd:545,label:"Codex",x:44.,y:190.,w:170.},
 SettingControl{cmd:546,label:"Claude",x:226.,y:190.,w:170.},
 SettingControl{cmd:550,label:"5-hour",x:44.,y:268.,w:80.},
 SettingControl{cmd:551,label:"Weekly",x:130.,y:268.,w:80.},
 SettingControl{cmd:552,label:"Lowest",x:216.,y:268.,w:80.},
 SettingControl{cmd:553,label:"Both",x:302.,y:268.,w:80.},
 SettingControl{cmd:554,label:"5-hour",x:44.,y:346.,w:80.},
 SettingControl{cmd:555,label:"Weekly",x:130.,y:346.,w:80.},
 SettingControl{cmd:556,label:"Lowest",x:216.,y:346.,w:80.},
 SettingControl{cmd:557,label:"Both",x:302.,y:346.,w:80.},
 SettingControl{cmd:558,label:"Green indicator",x:44.,y:424.,w:170.},
 SettingControl{cmd:559,label:"Red indicator",x:226.,y:424.,w:170.},
 SettingControl{cmd:544,label:"Upcoming reset indicator",x:44.,y:492.,w:260.}];
pub const HOVER_CONTROLS:&[SettingControl]=&[
 SettingControl{cmd:541,label:"Unified hover",x:44.,y:112.,w:170.},
 SettingControl{cmd:547,label:"Codex",x:44.,y:190.,w:170.},
 SettingControl{cmd:548,label:"Claude",x:226.,y:190.,w:170.},
 SettingControl{cmd:542,label:"History graphs",x:44.,y:268.,w:170.},
 SettingControl{cmd:543,label:"Reset status",x:226.,y:268.,w:170.}];
// Settings controls use counter-scoped command IDs. Context-menu preset IDs remain valid.
pub const COUNTER_CONTROLS:&[SettingControl]=&[
 SettingControl{cmd:0,label:"Icon",x:44.,y:112.,w:115.},
 SettingControl{cmd:1,label:"Text label",x:167.,y:112.,w:115.},
 SettingControl{cmd:2,label:"Remaining",x:44.,y:190.,w:115.},
 SettingControl{cmd:3,label:"Used",x:167.,y:190.,w:115.},
 SettingControl{cmd:4,label:"Hover card",x:44.,y:268.,w:170.},
 SettingControl{cmd:10,label:"Use shared defaults",x:44.,y:424.,w:240.},
 SettingControl{cmd:5,label:"Low quota alerts",x:444.,y:112.,w:170.},
 SettingControl{cmd:9,label:"Renewal alerts",x:444.,y:190.,w:170.},
 SettingControl{cmd:11,label:"− 1%",x:444.,y:268.,w:100.},
 SettingControl{cmd:12,label:"+ 1%",x:660.,y:268.,w:100.},
];
pub fn settings_page_hit(x:f32,y:f32,tab:usize)->Option<DashHit>{
 if (28.0..138.0).contains(&x)&&(18.0..52.0).contains(&y){return Some(DashHit::Back);}
 if (18.0..170.0).contains(&x)&&(72.0..576.0).contains(&y){let i=((y-72.)/56.)as usize;if i<SETTINGS_ITEMS.len(){return Some(DashHit::SettingsPage(SETTINGS_PAGES[i]));}}
 if x<180. {return None;}let x=x-170.;
 if (4..=5).contains(&tab)&&(18.0..52.0).contains(&y){if (44.0..156.0).contains(&x){return Some(DashHit::SettingsPage(4));}if (164.0..276.0).contains(&x){return Some(DashHit::SettingsPage(5));}}
 if tab==3&&(622.0..656.0).contains(&y){if (574.0..686.0).contains(&x){return Some(DashHit::Preference(70));}if (694.0..806.0).contains(&x){return Some(DashHit::Preference(71));}}
 if tab==7 || tab==8 {
  let controls=if tab==7{WIDGET_CONTROLS}else{HOVER_CONTROLS};
  return controls.iter().find(|c|(c.x..c.x+c.w).contains(&x)&&(c.y..c.y+34.).contains(&y)).map(|c|DashHit::Preference(c.cmd));
 }
 if tab==6 {
  if (444.0..794.0).contains(&x) {
   for i in 0..3 {
    let top=360.+i as f32*36.;
    if (top..top+32.).contains(&y) {return Some(DashHit::Preference(210+i));}
   }
  }
  return RESET_CONTROLS.iter().find(|c|(c.x..c.x+c.w).contains(&x)&&(c.y..c.y+34.).contains(&y)).map(|c|DashHit::Preference(c.cmd));
 }
 if tab==9 {
  if (148.0..484.0).contains(&y){let row=((y-148.0)/48.0)as u32;if row<7{if (420.0..580.0).contains(&x){return Some(DashHit::Preference(600+row*2));}if (610.0..770.0).contains(&x){return Some(DashHit::Preference(601+row*2));}}}
  if (48.0..228.0).contains(&x)&&(492.0..526.0).contains(&y){return Some(DashHit::Preference(13));}if (244.0..424.0).contains(&x)&&(492.0..526.0).contains(&y){return Some(DashHit::Preference(14));}
 }
 if tab==10 && (48.0..228.0).contains(&x)&&(340.0..376.0).contains(&y){return Some(DashHit::Preference(15));}
 if tab==11 {if (48.0..228.0).contains(&x)&&(300.0..336.0).contains(&y){return Some(DashHit::Preference(24));}if (244.0..424.0).contains(&x)&&(300.0..336.0).contains(&y){return Some(DashHit::Preference(12));}}
 if tab==11 && (48.0..288.0).contains(&x)&&(360.0..394.0).contains(&y){return Some(DashHit::InstallUpdate);}
 if tab==3 && (444.0..794.0).contains(&x)&&(510.0..544.0).contains(&y){return Some(DashHit::SettingsPage(6));}
 if tab==3{return CONTROLS.iter().find(|c|(c.x..c.x+c.w).contains(&x)&&(c.y..c.y+34.).contains(&y)).map(|c|DashHit::Preference(c.cmd));}
 if !(4..=5).contains(&tab){return None;}
 let base=100+(tab as u32-4)*16;
 COUNTER_CONTROLS.iter().find(|c|(c.x..c.x+c.w).contains(&x)&&(c.y..c.y+34.).contains(&y)).map(|c|DashHit::Preference(base+c.cmd))
}
#[cfg(test)]fn settings_hit(x:f32,y:f32)->Option<DashHit>{settings_page_hit(x,y,3)}
#[cfg(test)]mod counter_pages_tests{use super::*;
 #[test]fn per_counter_controls_keep_identity(){for tab in [4,5]{for c in COUNTER_CONTROLS{assert_eq!(dashboard_hit(c.x+171.,c.y+1.,tab,false),Some(DashHit::Preference(100+(tab as u32-4)*16+c.cmd)));}}}
 #[test]fn settings_navigation_and_usage_link(){assert_eq!(dashboard_hit(390.,30.,4,false),Some(DashHit::SettingsPage(5)));assert_eq!(dashboard_hit(390.,30.,4,false),Some(DashHit::SettingsPage(5)));assert_eq!(dashboard_hit(700.,600.,0,false),Some(DashHit::ManageUsage));assert_ne!(dashboard_hit(700.,600.,3,false),Some(DashHit::ManageUsage));assert_eq!(dashboard_hit(163.,120.,4,false),Some(DashHit::SettingsPage(3)));}
}
#[cfg(test)]mod settings_hits{use super::*;#[test]fn settings_controls_and_gaps(){for c in CONTROLS{assert_eq!(dashboard_hit(c.x+171.,c.y+1.,3,false),Some(DashHit::Preference(c.cmd)));}assert_eq!(settings_hit(172.,120.),None);assert_eq!(settings_hit(30.,20.),Some(DashHit::Back));assert_eq!(dashboard_hit(50.,120.,0,false),None);}}
#[cfg(test)]mod settings_sidebar_tests{use super::*;#[test]fn nine_section_sidebar_and_shifted_controls(){for (i,y) in [90.,146.,202.,258.,314.,370.,426.,482.,538.].into_iter().enumerate(){assert_eq!(settings_page_hit(40.,y,3),Some(DashHit::SettingsPage(SETTINGS_PAGES[i])));}assert_eq!(settings_page_hit(220.,120.,7),Some(DashHit::Preference(540)));assert_eq!(settings_page_hit(220.,20.,5),Some(DashHit::SettingsPage(4)));assert_eq!(settings_page_hit(360.+170.,638.,3),None);}}
#[cfg(test)]mod notification_route_hits{use super::*;#[test]fn every_event_has_independent_windows_and_mobile_controls(){for row in 0..7{let y=148.+row as f32*48.+5.;assert_eq!(settings_page_hit(610.,y,9),Some(DashHit::Preference(600+row*2)));assert_eq!(settings_page_hit(800.,y,9),Some(DashHit::Preference(601+row*2)));}}}
#[cfg(test)]mod widget_indicator_hits{use super::*;#[test]fn widget_color_toggles_and_reset_indicator_are_independently_reachable(){for (cmd,x,y) in [(558,44.,424.),(559,226.,424.),(544,44.,492.)]{assert_eq!(settings_page_hit(x+170.+1.,y+1.,7),Some(DashHit::Preference(cmd)));}assert_eq!(WIDGET_CONTROLS.iter().find(|c|c.cmd==558).unwrap().label,"Green indicator");assert_eq!(WIDGET_CONTROLS.iter().find(|c|c.cmd==559).unwrap().label,"Red indicator");}}
#[cfg(test)]mod preview_settings_hits{use super::*;#[test]fn notification_appearance_and_advanced_controls_are_live(){assert_eq!(settings_page_hit(230.,500.,9),Some(DashHit::Preference(13)));assert_eq!(settings_page_hit(500.,500.,9),Some(DashHit::Preference(14)));assert_eq!(settings_page_hit(170.+60.,350.,10),Some(DashHit::Preference(15)));assert_eq!(settings_page_hit(170.+60.,310.,11),Some(DashHit::Preference(24)));assert_eq!(settings_page_hit(170.+250.,310.,11),Some(DashHit::Preference(12)));assert_eq!(settings_page_hit(170.+60.,370.,11),Some(DashHit::InstallUpdate));assert_eq!(settings_page_hit(220.,269.,8),Some(DashHit::Preference(542)));}}

// Dashboard uses a centred logical canvas. The same transform drives painting and input.
pub const DASH_WIDTH:f32=1010.;
pub const DASH_HEIGHT:f32=700.;
#[derive(Clone,Copy,Debug,PartialEq)]pub struct Viewport{pub x:i32,pub y:i32,pub w:i32,pub h:i32,pub scale:f32}
impl Viewport{
 pub fn new(w:i32,h:i32)->Option<Self>{if w<=0||h<=0{return None;}let scale=(w as f32/DASH_WIDTH).min(h as f32/DASH_HEIGHT);let cw=(DASH_WIDTH*scale).round().clamp(1.,w as f32)as i32;let ch=(DASH_HEIGHT*scale).round().clamp(1.,h as f32)as i32;Some(Self{x:(w-cw)/2,y:(h-ch)/2,w:cw,h:ch,scale})}
 /// Disjoint uncovered rectangles in client coordinates (left,top,right,bottom).
 pub fn margins(self,w:i32,h:i32)->[[i32;4];4]{let r=self.x+self.w;let b=self.y+self.h;[[0,0,w,self.y],[0,b,w,h],[0,self.y,self.x,b],[r,self.y,w,b]]}
 pub fn logical(self,x:i32,y:i32)->Option<(f32,f32)>{if x<self.x||y<self.y||x>=self.x+self.w||y>=self.y+self.h{return None;}Some(((x-self.x)as f32/self.scale,(y-self.y)as f32/self.scale))}
}
#[derive(Clone,Copy,Debug,PartialEq)]pub struct ChartArea{pub x:f32,pub y:f32,pub w:f32,pub h:f32,pub span:i64}
impl ChartArea{pub fn contains(self,x:f32,y:f32)->bool{x>=self.x+40.&&x<=self.x+self.w&&y>=self.y+5.&&y<=self.y+self.h-20.}}
pub fn chart_area(tab:usize,range:usize)->Option<ChartArea>{if tab>=3{return None;}let (cy,ch)=if tab==1{(228.,342.)}else{(352.,218.)};Some(ChartArea{x:45.,y:cy+44.,w:DASH_WIDTH-92.,h:ch-55.,span:if tab==1{[3600,21600,86400,259200,604800][range.min(4)]}else{86400}})}
#[cfg(test)]mod viewport_tests{use super::*;
 #[test]fn centred_wide_view(){let v=Viewport::new(1680,700).unwrap();assert_eq!((v.x,v.y,v.w,v.h),(335,0,1010,700));assert_eq!(v.logical(363,18),Some((28.,18.)));assert_eq!(v.logical(419,18),Some((84.,18.)));}
 #[test]fn centred_tall_and_empty(){let v=Viewport::new(840,1400).unwrap();assert_eq!((v.x,v.y,v.w,v.h),(0,409,840,582));assert!(v.logical(50,434).is_some());assert!(Viewport::new(0,700).is_none());}
 #[test]fn scaled_input(){let v=Viewport::new(1260,1050).unwrap();let (x,y)=v.logical(75,125).unwrap();assert_eq!(dashboard_hit(x,y,0,false),Some(DashHit::Quota(0)));}
 #[test]fn chart_geometry_tracks_page(){assert!(chart_area(0,0).unwrap().contains(100.,420.));assert!(!chart_area(0,0).unwrap().contains(100.,300.));assert!(chart_area(1,4).unwrap().contains(100.,300.));assert_eq!(chart_area(1,4).unwrap().span,604800);assert!(chart_area(3,0).is_none());}
}

// A dashboard uses native DPI whenever there is enough room. Only small screens
// fall back to scaling; the settings pages keep their original fixed geometry.
impl Viewport {
 pub fn for_page(w:i32,h:i32,dpi:u32,tab:usize)->Option<Self>{
  if w<=0||h<=0{return None;}
  let native=dpi.max(1) as f32/96.;
  if tab>=3 {
   let scale=native.min(w as f32/DASH_WIDTH).min(h as f32/DASH_HEIGHT);
   let cw=(DASH_WIDTH*scale).round().clamp(1.,w as f32) as i32;
   let ch=(DASH_HEIGHT*scale).round().clamp(1.,h as f32) as i32;
   return Some(Self{x:(w-cw)/2,y:(h-ch)/2,w:cw,h:ch,scale});
  }
  let narrow=w as f32/native<840. && h as f32/native>=824.;
  let (min_w,min_h)=if narrow{(700.,824.)}else{(840.,700.)};
  let scale=native.min(w as f32/min_w).min(h as f32/min_h);
  Some(Self{x:0,y:0,w,h,scale})
 }
 pub fn dashboard_layout(self)->DashboardLayout{DashboardLayout::new(self.w as f32/self.scale,self.h as f32/self.scale)}
}
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct DashboardLayout{pub width:f32,pub height:f32,pub narrow:bool}
impl DashboardLayout{
 pub fn new(width:f32,height:f32)->Self{Self{width,height,narrow:width<839.99&&height>=823.99}}
 pub fn right(self)->f32{self.width-28.}
 pub fn delta(self)->f32{self.width-DASH_WIDTH}
 pub fn content_width(self)->f32{self.width-56.}
 pub fn account_y(self)->f32{self.height-118.}
 pub fn stat(self,n:usize)->(f32,f32,f32){let cols=if self.narrow{2}else{4};let w=(self.content_width()-12.*(cols-1) as f32)/cols as f32;(28.+(n%cols) as f32*(w+12.),228.+(n/cols) as f32*124.,w)}
 pub fn chart_box(self,tab:usize)->(f32,f32){let y=if tab==1{228.}else if self.narrow{476.}else{352.};(y,self.account_y()-12.-y)}
 pub fn range_y(self)->f32{if self.narrow{264.}else{240.}}
 pub fn range_button(self,n:usize)->(f32,f32,f32){if n==5{(400.+self.delta(),self.range_y(),86.)}else{(492.+n as f32*62.+self.delta(),self.range_y(),54.)}}
 pub fn chart_area(self,tab:usize,range:usize)->Option<ChartArea>{if tab>=3{return None;}let (cy,ch)=self.chart_box(tab);let header=if self.narrow{70.}else{44.};Some(ChartArea{x:45.,y:cy+header,w:self.width-92.,h:ch-header-11.,span:if tab==1{[3600,21600,86400,259200,604800][range.min(4)]}else{86400}})}
 pub fn export_button(self)->(f32,f32,f32,f32){(self.right()-132.,174.,132.,32.)}
 fn export_hit(self,x:f32,y:f32,tab:usize)->Option<DashHit>{let (bx,by,bw,bh)=self.export_button();if matches!(tab,1|2)&&(bx..bx+bw).contains(&x)&&(by..by+bh).contains(&y){Some(DashHit::ExportCsv)}else{None}}
 pub fn hit(self,x:f32,y:f32,tab:usize,busy:bool)->Option<DashHit>{
  if tab>=3{return settings_page_hit(x,y,tab);}
  if let Some(hit)=self.export_hit(x,y,tab){return Some(hit);}
  if (610.0+self.delta()..794.0+self.delta()).contains(&x)&&(self.account_y()+6.0..self.account_y()+34.).contains(&y){return Some(DashHit::ManageUsage);}
  if (18.0..52.0).contains(&y){if (28.0..168.0).contains(&x){return Some(DashHit::Quota(0));}if (180.0..320.0).contains(&x){return Some(DashHit::Quota(1));}if (600.0+self.delta()..702.0+self.delta()).contains(&x){return Some(DashHit::Settings);}if !busy&&(710.0+self.delta()..812.0+self.delta()).contains(&x){return Some(DashHit::Refresh);}}
  if (174.0..210.0).contains(&y)&&(28.0..334.0).contains(&x){return Some(DashHit::Tab(((x-28.)/102.)as usize));}
  if tab==1{for n in 0..6{let (bx,by,bw)=self.range_button(n);if (bx..bx+bw).contains(&x)&&(by..by+26.).contains(&y){return Some(DashHit::Range(n));}}}None
 }
}
#[cfg(test)]mod responsive_tests{use super::*;
 #[test]fn native_font_scale_and_full_client(){let v=Viewport::for_page(1680,1000,96,0).unwrap();assert_eq!((v.x,v.y,v.w,v.h,v.scale),(0,0,1680,1000,1.));let l=v.dashboard_layout();assert_eq!(l.stat(3).0+l.stat(3).2,l.right());assert!(l.chart_area(0,0).unwrap().h>163.);assert_eq!(l.hit(1430.,30.,0,false),Some(DashHit::Refresh));}
 #[test]fn narrow_tall_reflows_and_keeps_controls(){let v=Viewport::for_page(740,900,96,0).unwrap();let l=v.dashboard_layout();assert!(l.narrow);assert_eq!(v.scale,1.);assert_eq!(l.stat(0).0,l.stat(2).0);assert_eq!(l.stat(2).1,352.);assert_eq!(l.stat(1).0+l.stat(1).2,l.right());assert!(l.chart_box(0).0>=l.stat(2).1+112.);assert!(l.chart_area(0,0).unwrap().h>100.);for n in 0..6{let (x,y,w)=l.range_button(n);assert_eq!(l.hit(x+w/2.,y+13.,1,false),Some(DashHit::Range(n)));}assert_eq!(l.hit(430.,l.account_y()+20.,0,false),Some(DashHit::ManageUsage));}
 #[test]fn small_screen_fallback_and_dpi(){let v=Viewport::for_page(700,600,96,0).unwrap();let l=v.dashboard_layout();assert!(!l.narrow);assert!(v.scale<1.);assert!(l.width>=839.99&&l.height>=699.99);let hi=Viewport::for_page(1260,1050,144,0).unwrap();assert_eq!(hi.scale,1.5);assert_eq!(hi.dashboard_layout().width,840.);}
 #[test]fn settings_never_upscale_and_remain_centered(){let v=Viewport::for_page(1680,1400,96,3).unwrap();assert_eq!((v.x,v.y,v.w,v.h,v.scale),(335,350,1010,700,1.));let l=v.dashboard_layout();let (x,y)=v.logical(1190,990).unwrap();assert_eq!(l.hit(x,y,3,false),Some(DashHit::Preference(70)));}
 #[test]fn baseline_hit_and_chart_geometry_match(){let l=DashboardLayout::new(DASH_WIDTH,DASH_HEIGHT);for tab in 0..6{for (x,y) in [(50.,30.),(760.,30.),(750.,250.),(440.,250.),(700.,600.),(100.,185.),(600.,640.)]{assert_eq!(l.hit(x,y,tab,false),dashboard_hit(x,y,tab,false));}}for tab in 0..3{assert_eq!(l.chart_area(tab,0),chart_area(tab,0));}}
}

// Shared logical geometry for the hover renderer and pointer hit-testing.
// Match BatteryHub standard minimum width.
pub const CARD_WIDTH:f32=300.;
pub const CARD_HEIGHT:f32=304.;
pub const CARD_PAD:f32=16.;
pub const CARD_CHART_TOP:f32=182.;
pub const CARD_CHART_HEIGHT:f32=80.;
pub fn card_scrub(x:f32,y:f32)->Option<i32>{
    let right=CARD_WIDTH-CARD_PAD;
    if !(CARD_CHART_TOP-CARD_PAD..=CARD_CHART_TOP+CARD_CHART_HEIGHT+CARD_PAD).contains(&y)
        || !((CARD_PAD/2.)..=(right+CARD_PAD/2.)).contains(&x){return None;}
    Some(x.round().clamp(CARD_PAD,right) as i32)
}
pub fn card_scrub_time(x:i32,start:i64,span:i64)->i64{
    let left=CARD_PAD as i32;let right=(CARD_WIDTH-CARD_PAD) as i32;
    start+span*(x.clamp(left,right)-left) as i64/(right-left) as i64
}
#[cfg(test)]mod card_geometry_tests{use super::*;
 #[test]fn standard_card_uses_full_chart(){assert_eq!(card_scrub(283.,210.),Some(283));assert_eq!(card_scrub(291.,210.),Some(284));assert_eq!(card_scrub(298.,210.),None);assert_eq!(card_scrub(100.,100.),None);}
 #[test]fn time_mapping_covers_full_span(){assert_eq!(card_scrub_time(16,100,18000),100);assert_eq!(card_scrub_time(284,100,18000),18100);assert_eq!(card_scrub_time(150,100,18000),9100);}
}

#[cfg(test)]mod animation_policy_tests{use super::*;#[test]fn respects_both_preferences(){assert!(animations_allowed(true,true));for (a,b) in [(false,true),(true,false),(false,false)]{assert!(!animations_allowed(a,b));}}#[test]fn quota_glyphs_distinct(){assert_ne!(QUOTA_ICONS[0],QUOTA_ICONS[1]);assert!(QUOTA_ICONS.iter().all(|s|s.chars().count()==1));}}

#[cfg(test)]mod language_hits{use super::*;#[test]fn language_buttons_only_in_general(){assert_eq!(dashboard_hit(770.,640.,3,false),Some(DashHit::Preference(70)));assert_eq!(dashboard_hit(920.,640.,3,false),Some(DashHit::Preference(71)));assert_eq!(dashboard_hit(860.,640.,3,false),None);assert_eq!(dashboard_hit(920.,640.,4,false),None);}}

/// The chart marker depends on horizontal position, not vertical pointer travel.
pub fn chart_pointer_changed(area:Option<ChartArea>,old:Option<(f32,f32)>,new:Option<(f32,f32)>)->bool{
 let x=|p:Option<(f32,f32)>|p.filter(|&(x,y)|area.is_some_and(|a|a.contains(x,y))).map(|(x,_)|x);
 x(old)!=x(new)
}
#[cfg(test)]mod paint_tests{use super::*;
 #[test]fn letterbox_margins_never_overlap_frame(){for (w,h) in [(840,700),(1681,700),(840,1401),(1,1),(101,200)]{let v=Viewport::new(w,h).unwrap();let m=v.margins(w,h);let mut pixels=0;for [l,t,r,b] in m{assert!(l>=0&&t>=0&&r<=w&&b<=h&&l<=r&&t<=b);assert!(r<=v.x||l>=v.x+v.w||b<=v.y||t>=v.y+v.h);pixels+=(r-l)*(b-t);}assert_eq!(pixels+v.w*v.h,w*h);}}
 #[test]fn chart_cursor_repaints_only_when_visible_or_x_changes(){let a=chart_area(0,0);assert!(!chart_pointer_changed(a,Some((200.,420.)),Some((200.,430.))));assert!(chart_pointer_changed(a,Some((200.,420.)),Some((201.,420.))));assert!(chart_pointer_changed(a,Some((200.,420.)),None));assert!(!chart_pointer_changed(a,None,Some((1.,1.))));assert!(!chart_pointer_changed(None,Some((200.,420.)),Some((201.,420.))));}
}

#[cfg(test)]mod observed_range_hits{use super::*;#[test]fn observed_button_only_in_history(){assert_eq!(dashboard_hit(440.,250.,1,false),Some(DashHit::Range(5)));assert_eq!(dashboard_hit(440.,250.,0,false),None);assert_eq!(dashboard_hit(489.,250.,1,false),None);}}

#[cfg(test)]mod export_hits{use super::*;
 #[test]fn export_only_in_history_and_statistics(){for (w,h) in [(840.,700.),(740.,900.),(1680.,1000.)]{let l=DashboardLayout::new(w,h);let (x,y,bw,bh)=l.export_button();assert!(x>334.);for tab in 0..6{assert_eq!(l.hit(x+bw/2.,y+bh/2.,tab,false)==Some(DashHit::ExportCsv),matches!(tab,1|2));}assert_ne!(l.hit(x+bw,y+bh/2.,1,false),Some(DashHit::ExportCsv));}}
}

#[cfg(test)]mod startup_hits{use super::*;#[test]fn startup_only_in_general(){for tab in 0..6{assert_eq!(dashboard_hit(820.,430.,tab,false)==Some(DashHit::Preference(crate::startup::COMMAND)),tab==3);}}}

#[cfg(test)]mod display_hits{use super::*;#[test]fn monitor_only_in_general(){for tab in 0..6{assert_eq!(dashboard_hit(870.,200.,tab,false)==Some(DashHit::Preference(crate::monitor::COMMAND)),tab==3);}}}

pub const RESET_CONTROLS:&[SettingControl]=&[
 SettingControl{cmd:200,label:"Enable alerts",x:44.,y:112.,w:170.},
 SettingControl{cmd:201,label:"Reminders",x:226.,y:112.,w:170.},
 SettingControl{cmd:202,label:"Codex sound",x:44.,y:220.,w:170.},
 SettingControl{cmd:203,label:"Claude sound",x:226.,y:220.,w:170.},
 SettingControl{cmd:204,label:"Test Codex",x:44.,y:264.,w:170.},
 SettingControl{cmd:205,label:"Test Claude",x:226.,y:264.,w:170.},
 SettingControl{cmd:207,label:"Public status feeds",x:444.,y:220.,w:250.},
 SettingControl{cmd:206,label:"Import relay config",x:444.,y:112.,w:250.},
 SettingControl{cmd:208,label:"Codex alerts",x:44.,y:310.,w:170.},
 SettingControl{cmd:209,label:"Claude alerts",x:226.,y:310.,w:170.},



 SettingControl{cmd:213,label:"Older",x:444.,y:485.,w:110.},
 SettingControl{cmd:214,label:"Newer",x:562.,y:485.,w:110.},
];
