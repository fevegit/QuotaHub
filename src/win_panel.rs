//! Quota dashboard and hover cards on BatteryHub's original gui.rs drawing toolkit.
use crate::gui::{self, Buffer, Face, Fonts, Theme, rect};
use quotahub::{motion,history::{Point,observed},chart,forecast,statistics,export,model::{Snapshot,Window},settings::Settings};
use std::{cell::{Cell,RefCell},rc::Rc,time::{Duration,Instant}};
use crate::{win_card,cardfx::CardContent};
use quotahub::i18n::{current,tr,Language};
use windows::{core::{w,PCWSTR},Win32::{Foundation::{COLORREF,HWND,LPARAM,LRESULT,POINT,RECT,WPARAM},Graphics::Gdi::*,System::LibraryLoader::GetModuleHandleW,UI::{WindowsAndMessaging::*,Input::KeyboardAndMouse::{SetFocus,TrackMouseEvent,TRACKMOUSEEVENT,TME_LEAVE}}}};
pub const REFRESH:u32=WM_APP+22;
pub const HOVER_TIMER:usize=32;
pub const PREFERENCE:u32=WM_APP+24;
pub const MANAGE_USAGE:u32=WM_APP+25;
const DASH_ANIM:usize=34;
const EXPORT_CSV:u32=WM_APP+26;
pub const INSTALL_UPDATE:u32=WM_APP+27;
const DASH:PCWSTR=w!("QuotaHub.Dashboard");
const HOVER:PCWSTR=w!("QuotaHub.HoverCard");
#[derive(Default)] struct Data{snapshot:Option<Snapshot>,providers:[Option<Snapshot>;2],provider_points:[std::sync::Arc<Vec<Point>>;2],status:String,stale:bool,busy:bool,_xaml:bool,points:std::sync::Arc<Vec<Point>>,settings:Settings,identified:bool,history_error:bool,startup:quotahub::startup::View}
#[derive(Default)] struct State{providers:[Option<Snapshot>;2],provider_points:[std::sync::Arc<Vec<Point>>;2],dash:HWND,hover:HWND,owner:HWND,data:Data,selected:usize,tab:usize,range:usize,threshold_edit:Option<(usize,String,bool)>,fonts:Fonts,hover_fonts:win_card::CardFonts,target:Option<Target>,outside:Option<Instant>,fade_started:Option<Instant>,fade_out:Option<Instant>,scrub:Option<i32>,cross:Option<(usize,Instant)>,compositor:win_card::Compositor,content:Option<Rc<CardContent>>,old_content:Option<Rc<CardContent>>,cross_from:Option<POINT>,drawn:Option<POINT>,alpha:u8,fade_alpha:u8,dirty:bool,timer_ms:u32,rendered_minute:i64,rendered_light:Option<bool>,dash_mouse:Option<(f32,f32)>,dash_tracking:bool,nav:Nav,base:Option<Buffer>,overlay:Option<Buffer>,base_at:i64,base_scale:f32}
struct Nav{underline:gui::Tween,reveal:gui::Tween,back:usize}
impl Default for Nav{fn default()->Self{Self{underline:gui::Tween::new(36.),reveal:gui::Tween::new(1.),back:0}}}
// Same Windows animation preference queried by BatteryHub. A failed query keeps the local default.
pub(crate) fn animate(local:bool)->bool{let mut enabled=windows::core::BOOL(1);unsafe{let _=SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION,0,Some((&mut enabled as *mut windows::core::BOOL).cast()),SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));}motion::animations_allowed(local,enabled.as_bool())}
impl State{fn navigate(&mut self,h:HWND,index:usize,tab:usize,range:usize){
 if (self.selected,self.tab,self.range)==(index,tab,range){return;}
 if tab>=3&&self.tab<3{self.nav.back=self.tab;}
 self.selected=index;self.tab=tab;self.range=range;self.dash_mouse=None;
 let animated=animate(self.data.settings.animations);
 if tab<3{if animated{self.nav.underline.go(36.+102.*tab as f32,220.);self.nav.reveal=gui::Tween::new(0.);self.nav.reveal.go(1.,450.);}else{self.nav.underline=gui::Tween::new(36.+102.*tab as f32);self.nav.reveal=gui::Tween::new(1.);}}
 if !h.0.is_null(){unsafe{if tab==6{let _=SetTimer(Some(h),DASH_ANIM,60000,None);}else if animated&&tab<3{let _=SetTimer(Some(h),DASH_ANIM,15,None);}else{let _=KillTimer(Some(h),DASH_ANIM);}}}
}}
#[derive(Clone,Copy)] struct Target{index:usize,slot:RECT}
thread_local!{static STATE:RefCell<State>=RefCell::new(State::default());static DASH_DIRTY:Cell<bool>=const{Cell::new(true)};static EXPORTING:Cell<bool>=const{Cell::new(false)};}
fn now()->i64{chrono::Utc::now().timestamp()}
fn clock(t:i64,fmt:&str)->String{use chrono::{Local,TimeZone};Local.timestamp_opt(t,0).single().map(|v|v.format(if fmt=="%d %b, %H:%M:%S" && current()==Language::Spanish {"%d/%m, %H:%M:%S"}else if fmt=="%d %b" && current()==Language::Spanish {"%d/%m"}else{fmt}).to_string()).unwrap_or_else(||"Unavailable".into())}
fn remain(reset:Option<i64>)->String{remain_at(reset,now())}
fn remain_at(reset:Option<i64>,now:i64)->String{let Some(r)=reset else{return "Unavailable".into()};let m=(r.saturating_sub(now).max(0)+59)/60;if m==0{return "Reset due".into()}if m>=1440{format!("{}d {}h {}m",m/1440,m%1440/60,m%60)}else{format!("{}h {}m",m/60,m%60)}}
impl Data{fn window(&self,i:usize)->Option<&Window>{if self.stale&&self.settings.provider!=quotahub::provider::Provider::Claude{return None}let s=self.snapshot.as_ref()?;let w=if i==0{s.five_hour.as_ref()}else{s.weekly.as_ref()};if self.settings.provider==quotahub::provider::Provider::Claude{quotahub::claude::current_window(w,chrono::Utc::now().timestamp())}else{w}}fn history_label(&self)->&str{if self.history_error{"Local storage error"}else if !self.identified{"Identity unavailable"}else if self.settings.keep_history{"Local history · 7 days"}else{"Session only"}}fn plan(&self)->String{self.snapshot.as_ref().and_then(|v|v.plan.as_deref()).filter(|s|!s.trim().is_empty()).unwrap_or("Plan unavailable").to_owned()}fn state(&self)->&str{if self.stale{"Data stale"}else if self.busy{"Refreshing…"}else if self.status=="Connected"{"Connected"}else if self.snapshot.is_some(){"Last known reading"}else{"Not connected"}}}
fn forecast_label(d:&Data,i:usize,end:i64)->(String,String){
 let estimate=d.window(i).filter(|_|d.state()=="Connected").map(|w|forecast::estimate(&d.points,i,end,w.remaining_percent,w.reset_at_unix)).unwrap_or(forecast::Estimate::Insufficient);
 match estimate{
  forecast::Estimate::BeforeReset(sec)=>{let m=(sec+59)/60;let val=if m>=1440{format!("~{}d {}h",m/1440,m%1440/60)}else{format!("~{}h {}m",m/60,m%60)};(val,tr("If pace continues").into())},
  forecast::Estimate::BeyondReset=>(tr("After reset").into(),tr("At observed pace").into()),
  forecast::Estimate::Exhausted=>("0%".into(),tr("Quota exhausted").into()),
  forecast::Estimate::Insufficient=>("—".into(),tr("Not enough recent data").into()),
 }
}
fn level(w:Option<&Window>)->String{w.map(|v|format!("{}%",v.remaining_percent)).unwrap_or_else(||"—".into())}
fn severity(t:Theme,w:Option<&Window>,threshold:i32)->COLORREF{match w.map(|v|v.remaining_percent){Some(v) if v<=threshold=>t.red,Some(_)=>t.green,None=>t.faint}}
fn indicator_color(t:Theme,w:Option<&Window>,settings:Settings,index:usize)->COLORREF{w.map(|v|win_card::taskbar_value_color(v.remaining_percent,!t.dark,settings.threshold_for(index),settings.green_indicator,settings.red_indicator)).unwrap_or(t.faint)}
fn label(i:usize)->&'static str{if i==0{"5-hour limit"}else{"Weekly limit"}}
fn glyph(i:usize)->&'static str{motion::QUOTA_ICONS[i]}
fn settings_icon(page:usize)->&'static str{match page{3=>"\u{e713}",4=>"\u{e753}",7=>"\u{e7f4}",8=>"\u{e962}",9=>"\u{e7ed}",6=>"\u{e81c}",10=>"\u{e790}",11=>"\u{e713}",_=>"\u{e946}"}}
struct Draw<'a>{b:&'a mut Buffer,f:&'a mut Fonts,t:Theme,s:f32,ox:f32,mouse:Option<(f32,f32)>,reveal:f32}
impl Draw<'_>{
 fn px(&self,v:f32)->f32{v*self.s}
 fn px_x(&self,v:f32)->f32{(v+self.ox)*self.s}
 fn over(&self,x:f32,y:f32,w:f32,h:f32)->bool{self.mouse.is_some_and(|(mx,my)|mx>=x&&mx<x+w&&my>=y&&my<y+h)}
 fn rc(&self,x:f32,y:f32,w:f32,h:f32)->RECT{rect(self.px_x(x).round()as i32,self.px(y).round()as i32,self.px(w).round()as i32,self.px(h).round()as i32)}
 fn text(&mut self,a:&str,x:f32,y:f32,w:f32,h:f32,size:f32,weight:i32,face:Face,c:COLORREF,flags:DRAW_TEXT_FORMAT){let r=self.rc(x,y,w,h);let f=self.f.get(self.px(size).round()as i32,weight,face);self.b.text(tr(a),f,c,r,flags|DT_END_ELLIPSIS);}
 fn tx(&mut self,a:&str,x:f32,y:f32,w:f32,h:f32,size:f32,weight:i32,c:COLORREF){self.text(a,x,y,w,h,size,weight,Face::Text,c,DT_LEFT|DT_SINGLELINE|DT_VCENTER)}
 fn right(&mut self,a:&str,x:f32,y:f32,w:f32,h:f32,size:f32,weight:i32,c:COLORREF){self.text(a,x,y,w,h,size,weight,Face::Display,c,DT_RIGHT|DT_SINGLELINE|DT_VCENTER)}
 fn card(&mut self,x:f32,y:f32,w:f32,h:f32){let s=self.s;self.b.card(self.px_x(x),y*s,w*s,h*s,12.*s,self.t.card,self.t.stroke)}
 fn round(&mut self,x:f32,y:f32,w:f32,h:f32,r:f32,c:COLORREF){let s=self.s;self.b.rrect(self.px_x(x),y*s,w*s,h*s,r*s,c,1.)}
 fn line(&mut self,x:f32,y:f32,x2:f32,y2:f32,c:COLORREF){let s=self.s;self.b.line(self.px_x(x),y*s,self.px_x(x2),y2*s,s.max(1.),c,1.)}
 fn area(&mut self,x:f32,y:f32,x2:f32,y2:f32,bottom:f32,c:COLORREF){let(a,b)=(self.px_x(x),self.px_x(x2));let s=self.s;let(from,to)=(a.round()as i32,b.round()as i32);for column in from..to{let f=(column-from)as f32/(to-from)as f32;self.b.column_fade(column,(y+(y2-y)*f)*s,bottom*s,c,0.23);}}
 fn bar(&mut self,x:f32,y:f32,w:f32,h:f32,v:Option<&Window>,threshold:i32){self.round(x,y,w,h,h/2.,self.t.track);if let Some(v)=v{let n=w*v.remaining_percent as f32/100.;if n>0.{self.round(x,y,n,h,h/2.,severity(self.t,Some(v),threshold));}}}
 fn pixels(&mut self,x:f32,y:f32,width:i32,height:i32,pixels:&[u32]){self.b.overlay_pixels(self.px_x(x).round()as i32,self.px(y).round()as i32,width,height,pixels);}
 fn button(&mut self,label:&str,x:f32,y:f32,w:f32,h:f32,active:bool,enabled:bool){let r=self.rc(x,y,w,h);let hover=if enabled&&self.over(x,y,w,h){1.}else{0.};gui::button(self.b,self.f,&self.t,self.s,r,tr(label),active,hover,enabled);}
 fn logo(&mut self,provider:usize,x:f32,y:f32,size:f32,color:COLORREF){let n=self.px(size).round().max(1.)as i32;win_card::draw_logo(self.b,provider,self.px_x(x).round()as i32,self.px(y).round()as i32,n,color);}
 fn toggle(&mut self,label:&str,x:f32,y:f32,w:f32,h:f32,active:bool,enabled:bool){
  let hover=enabled&&self.over(x,y,w,h);if hover{self.round(x,y,w,h,7.,self.t.card_hover);}
  self.tx(label,x+3.,y,w-54.,h,13.,500,if enabled{self.t.text}else{self.t.faint});
  let (sx,sy,sw,sh)=(x+w-39.,y+(h-18.)/2.,34.,18.);
  let track=if active{gui::mix(self.t.card,self.t.green,0.38)}else{self.t.track};self.round(sx,sy,sw,sh,9.,track);
  let kx=if active{sx+sw-16.}else{sx+2.};self.round(kx,sy+2.,14.,14.,7.,if active{self.t.green}else{self.t.faint});
 }
 fn segmented(&mut self,items:&[motion::SettingControl],selected:u32){
  let Some(first)=items.first()else{return;};let x=items.iter().map(|b|b.x).fold(f32::INFINITY,f32::min);let right=items.iter().map(|b|b.x+b.w).fold(f32::NEG_INFINITY,f32::max);let y=first.y;let h=34.;
  let r=self.rc(x,y,right-x,h);self.b.card(r.left as f32,r.top as f32,(r.right-r.left)as f32,(r.bottom-r.top)as f32,self.px(8.),self.t.button,self.t.stroke);
  for item in items{let active=item.cmd==selected;let hover=self.over(item.x,item.y,item.w,h);if active||hover{let q=self.rc(item.x+2.,item.y+2.,item.w-4.,h-4.);self.b.rrect(q.left as f32,q.top as f32,(q.right-q.left)as f32,(q.bottom-q.top)as f32,self.px(6.),if active{self.t.button_hover}else{self.t.card_hover},1.);}
   self.tx(item.label,item.x+4.,item.y,item.w-8.,h,13.,if active{600}else{400},if active{self.t.text}else{self.t.dim});
  }
 }
 fn nav_item(&mut self,label:&str,icon:&str,x:f32,y:f32,w:f32,h:f32,active:bool){
  let hover=self.over(x,y,w,h);if active||hover{self.round(x,y,w,h,7.,if active{self.t.button_hover}else{self.t.card_hover});}
  self.text(icon,x+10.,y+1.,22.,h-2.,15.,400,Face::Icons,if active{self.t.accent}else{self.t.faint},DT_CENTER|DT_VCENTER|DT_SINGLELINE);
  self.tx(label,x+36.,y+1.,w-38.,h-2.,13.,if active{600}else{400},if active{self.t.text}else{self.t.dim});
 }
 fn stat(&mut self,x:f32,y:f32,w:f32,title:&str,value:&str,note:&str,icon:&str){let t=self.t;self.card(x,y,w,112.);self.round(x+15.,y+13.,27.,27.,7.,gui::mix(t.card,t.accent,0.16));self.text(icon,x+15.,y+13.,27.,27.,15.,400,Face::Icons,t.accent,DT_CENTER|DT_VCENTER|DT_SINGLELINE);self.tx(title,x+50.,y+13.,w-62.,27.,13.,400,t.dim);self.text(value,x+15.,y+43.,w-30.,32.,23.,600,Face::Display,t.text,DT_LEFT|DT_VCENTER|DT_SINGLELINE);self.text(note,x+15.,y+79.,w-30.,28.,12.,400,Face::Text,t.faint,DT_LEFT|DT_WORDBREAK);}
 // BatteryHub-style grid. Measured steps, dashed gaps and blue observed renewals.
 fn chart(&mut self,pts:&[Point],i:usize,span:i64,x:f32,y:f32,w:f32,h:f32,compact:bool,end:i64,projection:Option<forecast::Projection>){let t=self.t;let s=self.s;let axis=forecast::Axis::new(end,span,projection.is_some());let start=axis.start;let l=x+if compact{0.}else{40.};let r=x+w;let top=y+5.;let bottom=y+h-20.;let xp=|p:i64|l+(r-l)*axis.fraction(p);let historical_right=xp(end);let limit=l+(historical_right-l)*self.reveal.clamp(0.,1.);let yp=|p:i32|bottom-(bottom-top)*p as f32/100.;for v in [0,25,50,75,100]{let yy=yp(v);self.line(l,yy,r,yy,if v%50==0{t.stroke}else{gui::mix(t.card,t.stroke,0.5)});if !compact&&v%50==0{self.right(&format!("{v}%"),x,yy-8.,33.,16.,11.,400,t.faint);}}
 let color=t.green;let count=pts.iter().filter(|a|a.at>=start&&a.at<=end&&a.remaining[i].is_some()).count();
 let steps=chart::steps(pts,i,start,end);let bridges=chart::bridges(pts,i,start,end);let area_steps=chart::area_steps(&steps,&bridges);
 // One gradient pass, one column per pixel. All strokes go on top afterwards.
 if !compact{for (xx,value) in chart::columns(&area_steps,start,end,l*s,historical_right*s,self.reveal){self.b.column_fade(xx,yp(value)*s,bottom*s,color,0.23);}for (xx,value) in chart::changing_bridge_columns(&bridges,start,end,l*s,historical_right*s,self.reveal){self.b.column_fade(xx,(bottom-(bottom-top)*value/100.)*s,bottom*s,color,0.23);}}
 for step in &steps{let xa=xp(step.start);if xa>=limit{continue;}let end_x=xp(step.end);let xb=end_x.min(limit);let ya=yp(step.level);let yb=yp(step.end_level);self.b.line(xa*s,ya*s,xb*s,ya*s,1.5*s,color,1.);if end_x<=limit&&step.level!=step.end_level{self.b.line(xb*s,ya*s,xb*s,yb*s,1.5*s,color,1.);}}
 // Shared display-only guides: short gaps, longer outages, observed renewals.
 let long=chart::long_bridges(pts,i,start,end);let resets=chart::renewals(pts,i,start,end);
 for (list,ink) in [(&bridges,gui::mix(t.card,color,0.75)),(&long,t.dim),(&resets,t.blue)]{for b in list{let xa=xp(b.start);let xb=xp(b.end);let ya=yp(b.from);let yb=yp(b.to);let dx=xb-xa;if dx<=0.||xa>=limit{continue;}let length=dx.hypot(yb-ya);let stop=((limit-xa)/dx).clamp(0.,1.)*length;let mut d=0.;while d<stop{let u=d/length;let v=(d+3.).min(stop)/length;self.b.line((xa+dx*u)*s,(ya+(yb-ya)*u)*s,(xa+dx*v)*s,(ya+(yb-ya)*v)*s,1.3*s,ink,1.);d+=6.;}}}
 for (at,v) in chart::markers(pts,i,start,end){if xp(at)<=limit{self.b.circle(xp(at)*s,yp(v)*s,if compact{1.1*s}else{1.8*s},color,1.);}}
 if count<2{self.text("Collecting readings…",l,top+5.,r-l,bottom-top-10.,12.,400,Face::Text,t.faint,DT_CENTER|DT_VCENTER|DT_SINGLELINE);}

 // Draw the future as an unfilled dashed estimate, never as measured area.
 if let Some(p)=projection {
  let center=xp(end);let mut yy=top;while yy<bottom{self.line(center,yy,center,(yy+3.).min(bottom),t.faint);yy+=7.;}
  let xa=xp(p.start);let xb=xp(p.end);let ya=yp(p.from);let yb=bottom-(bottom-top)*p.to as f32/100.;
  let dx=xb-xa;let dy=yb-ya;let len=dx.hypot(dy);
  if len>0.&&dx>0. {let stop=len*self.reveal.clamp(0.,1.);let mut d=0.;while d<stop{let u=d/len;let v=(d+4.).min(stop)/len;self.b.line((xa+dx*u)*s,(ya+dy*u)*s,(xa+dx*v)*s,(ya+dy*v)*s,1.5*s,t.green,0.85);d+=8.;}}
 }
 for k in 0..=if compact{2}else{4}{let n=if compact{2}else{4};let at=axis.time_at(k as f32/n as f32);let xx=xp(at);let fmt=if span<=86400{"%H:%M"}else{"%d %b"};let str=if at==end{"Now".into()}else{clock(at,fmt)};let xx=(xx-27.).clamp(l,r-54.);self.text(&str,xx,bottom+3.,54.,16.,10.,400,Face::Text,t.faint,DT_CENTER|DT_SINGLELINE);}}
 fn chart_cursor(&mut self,pts:&[Point],i:usize,area:motion::ChartArea,end:i64,projection:Option<forecast::Projection>){let t=self.t;let s=self.s;let axis=forecast::Axis::new(end,area.span,projection.is_some());let start=axis.start;let l=area.x+40.;let r=area.x+area.w;let top=area.y+5.;let bottom=area.y+area.h-20.;let xp=|p:i64|l+(r-l)*axis.fraction(p);let yp=|p:i32|bottom-(bottom-top)*p as f32/100.;let color=t.green; if self.reveal>=0.999{if let Some((mx,my))=self.mouse.filter(|(mx,my)|*mx>=l&&*mx<=r&&*my>=top&&*my<=bottom){let _=my;let at=axis.time_at((mx-l)/(r-l));if at>end {self.line(mx,top,mx,bottom,t.faint);let value=projection.and_then(|p|p.value_at(at));let text=if let Some(value)=value{let yy=bottom-(bottom-top)*value as f32/100.;self.b.circle(mx*s,yy*s,3.*s,t.green,1.);format!("{} · ~{value:.1}% · {}",clock(at,"%H:%M"),tr("Estimated"))}else{tr("No forecast").to_owned()};let tx=(mx-106.).clamp(l,(r-212.).max(l));self.round(tx,top+4.,212.,24.,4.,t.bg);self.text(&text,tx+3.,top+4.,206.,24.,12.,400,Face::Text,t.text,DT_CENTER|DT_VCENTER|DT_SINGLELINE);return;}if let Some(p)=quotahub::history::nearest_reading(pts,i,start,end,at){let v=p.remaining[i].unwrap_or(0);let xx=xp(p.at);let yy=yp(v);self.line(xx,top,xx,bottom,t.faint);self.b.circle(xx*s,yy*s,3.*s,color,1.);let text=format!("{}  ·  {v}%",clock(p.at,"%d %b %H:%M"));let tx=(xx-78.).clamp(l,(r-156.).max(l));self.round(tx,top+4.,156.,24.,4.,t.bg);self.text(&text,tx+3.,top+4.,150.,24.,12.,400,Face::Text,t.text,DT_CENTER|DT_VCENTER|DT_SINGLELINE);}else{self.line(mx,top,mx,bottom,t.faint);let tx=(mx-65.).clamp(l,(r-130.).max(l));self.round(tx,top+4.,130.,24.,4.,t.bg);self.text("No reading",tx,top+4.,130.,24.,12.,400,Face::Text,t.dim,DT_CENTER|DT_VCENTER|DT_SINGLELINE);}}}
 }
}
const DW:f32=motion::DASH_WIDTH;const DH:f32=motion::DASH_HEIGHT;const HW:f32=win_card::WIDTH;const HH:f32=win_card::HEIGHT;
fn visible_chart(d:&Data,i:usize,tab:usize,range:usize,end:i64,l:motion::DashboardLayout)->Option<motion::ChartArea>{
 if tab==2{return None;}
 let mut area=l.chart_area(tab,range)?;
 if tab==1&&range==5{area.span=chart::observed_span(&d.points,i,end,604800);}
 else if tab!=1{area.span=chart::observed_span(&d.points,i,end,86400);}
 Some(area)
}
// Only the overview adds a future axis; history and statistics stay measured-only.
fn visible_projection(d:&Data,i:usize,tab:usize,end:i64,span:i64)->Option<forecast::Projection>{
 if tab!=0 || d.state()!="Connected" {return None;}
 let w=d.window(i)?;
 forecast::projection(&d.points,i,end,w.remaining_percent,w.reset_at_unix,end.saturating_add(span))
}
// Seven rolling 24-hour bins; only connected measured intervals contribute.
fn usage_bars(c:&mut Draw,d:&Data,i:usize,end:i64,l:motion::DashboardLayout,cy:f32,ch:f32){
 let t=c.t;let usage=statistics::usage(&d.points,i,end);let total=usage.total();
 c.tx("Observed usage · 7 days",44.,cy+10.,240.,26.,14.,600,t.text);
 let rate=usage.rate_pp_hour().map(|r|format!("{r:.1} pp/h")).unwrap_or_else(||"—".into());
 let measured=if total.pairs==0{"—".into()}else{format!("{}h {}m",total.covered_seconds/3600,total.covered_seconds%3600/60)};
 let note=format!("{}: {}  ·  {}: {}",tr("Observed pace"),rate,tr("Measured time"),measured);
 c.right(&note,290.,cy+10.,l.width-336.,26.,11.,400,t.dim);
 let left=80.;let right=l.width-48.;let top=cy+54.;let bottom=cy+ch-47.;
 let max=usage.buckets.iter().map(|b|b.drop_pp).max().unwrap_or(0).max(1);
 let scale=if max<=5{5}else if max<=20{max.div_ceil(5)*5}else{max.div_ceil(10)*10};
 c.line(left,top,right,top,t.stroke);c.line(left,bottom,right,bottom,t.stroke);
 c.right(&format!("{scale} pp"),44.,top-8.,32.,16.,10.,400,t.faint);
 c.right("0",44.,bottom-8.,32.,16.,10.,400,t.faint);
 let stride=(right-left)/statistics::DAYS as f32;let bw=(stride*0.52).min(75.);
 for (n,b) in usage.buckets.iter().enumerate(){
   let center=left+(n as f32+0.5)*stride;
   let label=if b.pairs==0{"—".to_string()}else{format!("{}",b.drop_pp)};
   let height=(bottom-top)*b.drop_pp as f32/scale as f32*c.reveal.clamp(0.,1.);
   if b.pairs>0{if b.drop_pp>0 && height>0.{c.round(center-bw/2.,bottom-height,bw,height,3_f32.min(height/2.),t.green);}else if b.drop_pp==0{c.line(center-bw/2.,bottom-1.,center+bw/2.,bottom-1.,t.green);}}
   c.text(&label,center-stride/2.,(bottom-height-19.).max(cy+35.),stride,18.,12.,600,Face::Text,if b.pairs==0{t.faint}else{t.text},DT_CENTER|DT_VCENTER|DT_SINGLELINE);
   let age=6-n;let period=format!("{age}–{}d",age+1);
   c.text(&period,center-stride/2.,bottom+4.,stride,18.,11.,400,Face::Text,t.dim,DT_CENTER|DT_VCENTER|DT_SINGLELINE);
 }
 c.tx("24h bins · — no valid interval · pp, not tokens",44.,cy+ch-23.,l.content_width()-32.,18.,11.,400,t.faint);
}
// Dashboard sparklines are display-sized and cached with the rest of the
// frame. Keep GDI work bounded even when local history is sampled every 30s.
fn summary_series(points:&[Point],i:usize,end:i64,limit:usize)->Vec<(i64,i32)>{
 let start=end.saturating_sub(7*86400);let count=points.iter().filter(|p|p.at>=start&&p.at<=end&&p.remaining[i].is_some()).count();
 let stride=count.div_ceil(limit.max(2)).max(1);let mut out=Vec::with_capacity(count.min(limit+1));
 for (n,p) in points.iter().filter(|p|p.at>=start&&p.at<=end&&p.remaining[i].is_some()).enumerate(){if n%stride==0{out.push((p.at,p.remaining[i].unwrap()));}}
 if let Some(last)=points.iter().rev().find(|p|p.at>=start&&p.at<=end&&p.remaining[i].is_some()){if out.last().is_none_or(|v|v.0!=last.at){out.push((last.at,last.remaining[i].unwrap()));}}
 out
}
fn dashboard_multi(c:&mut Draw,d:&Data,end:i64,l:motion::DashboardLayout,providers:&[Option<Snapshot>;2],points:&[std::sync::Arc<Vec<Point>>;2]){
 let t=c.t;c.tx("QuotaHub",28.,18.,220.,36.,25.,600,t.text);c.tx("Codex + Claude",28.,54.,300.,22.,13.,400,t.dim);
 c.button("Settings",600.+l.delta(),18.,102.,34.,false,true);c.button(if d.busy{"Refreshing…"}else{"Refresh"},710.+l.delta(),18.,102.,34.,false,!d.busy);
 let cardw=(l.width-72.)/2.;
 for provider in 0..2 {
  let x=28.+provider as f32*(cardw+16.);let snap=providers[provider].as_ref();let name=if provider==0{"Codex"}else{"Claude"};
  c.card(x,88.,cardw,270.);c.logo(provider,x+18.,102.,24.,t.text);
  c.tx(name,x+52.,102.,cardw-70.,32.,20.,600,t.text);c.tx(snap.and_then(|s|s.plan.as_deref()).unwrap_or("Quota unavailable"),x+52.,132.,cardw-70.,20.,12.,400,t.dim);
  for index in 0..2 {
   let y=176.+index as f32*60.;let w=snap.and_then(|s|if index==0{s.five_hour.as_ref()}else{s.weekly.as_ref()});
   c.tx(if index==0{"5-hour"}else{"Weekly"},x+18.,y,92.,24.,13.,500,t.dim);
   c.right(&w.map(|v|format!("{}%",v.remaining_percent)).unwrap_or_else(||"—".into()),x+cardw-102.,y-4.,84.,32.,24.,600,indicator_color(t,w,d.settings,index));
   c.bar(x+18.,y+29.,cardw-36.,6.,w,d.settings.threshold_for(index));
   c.tx(&w.and_then(|v|v.reset_at_unix).map(|r|format!("Resets {}",clock(r,"%d %b, %H:%M"))).unwrap_or_else(||"Reset time unavailable".into()),x+18.,y+37.,cardw-36.,20.,12.,400,t.dim);
  }
  if let Some(n)=snap.and_then(|s|s.available_reset_credits){c.tx(&format!("{n} banked resets"),x+18.,326.,cardw-36.,22.,13.,500,t.text);}
  let pts=&points[provider];let series=summary_series(pts,1,end,120);
  c.card(x,378.,cardw,220.);c.tx("Weekly history",x+18.,392.,230.,24.,14.,600,t.text);c.tx(if series.is_empty(){"No readings yet"}else{"Observed remaining"},x+cardw-175.,392.,160.,24.,11.,400,t.dim);
  let left=x+34.;let right=x+cardw-18.;let top=432.;let bottom=554.;
  for pct in [0,50,100]{let yy=bottom-(bottom-top)*pct as f32/100.;c.line(left,yy,right,yy,t.stroke);c.right(&format!("{pct}%"),x+2.,yy-8.,27.,16.,10.,400,t.faint);}
  if series.len()>1 {let first=series[0].0;let last=series.last().unwrap().0.max(first+1);let mut prev=None;for (at,val) in series {let px=left+(right-left)*(at-first)as f32/(last-first)as f32;let py=bottom-(bottom-top)*val as f32/100.;if let Some((ax,ay))=prev{c.area(ax,ay,px,py,bottom,t.green);c.line(ax,ay,px,py,t.green);}prev=Some((px,py));}}
 }
 let alerts=quotahub::reset_alerts::view().entries;let start=alerts.len().saturating_sub(2);c.tx("Reset Alerts",28.,620.,170.,24.,15.,600,t.text);
 if alerts.is_empty(){c.tx("No recent reset alerts",192.,620.,500.,24.,13.,400,t.dim);}else{for (row,e) in alerts[start..].iter().enumerate(){let provider=if e.provider==0{"Codex"}else{"Claude"};c.tx(&format!("{provider} · {}",tr(win_card::reset_context(e))),192.+row as f32*286.,620.,278.,24.,13.,500,t.text);}}
}
fn dashboard(c:&mut Draw,d:&Data,i:usize,tab:usize,range:usize,underline:f32,end:i64,l:motion::DashboardLayout,providers:&[Option<Snapshot>;2],provider_points:&[std::sync::Arc<Vec<Point>>;2],preview_fonts:&mut win_card::CardFonts,threshold_edit:Option<&(usize,String,bool)>){if tab>=3{settings_page(c,d,i,tab,preview_fonts,threshold_edit);return;}if tab==0{dashboard_multi(c,d,end,l,providers,provider_points);return;}let t=c.t;let v=d.window(i);let threshold=d.settings.threshold_for(i);let color=severity(t,v,threshold);for n in 0..2{let x=28.+n as f32*152.;let active=i==n;let hot=c.over(x,18.,140.,34.);let fill=if active{gui::mix(t.card,t.accent,0.20)}else if hot{t.button_hover}else{t.card};c.round(x,18.,140.,34.,17.,fill);c.text(motion::QUOTA_ICONS[n],x+7.,18.,20.,34.,13.,400,Face::Icons,if active{t.text}else{t.dim},DT_CENTER|DT_VCENTER|DT_SINGLELINE);c.tx(label(n),x+31.,18.,102.,34.,12.,if active{600}else{500},if active{t.text}else{t.dim});}c.button("Settings",600.+l.delta(),18.,102.,34.,false,true);c.button(if d.busy{"Refreshing…"}else{"Refresh"},710.+l.delta(),18.,102.,34.,false,!d.busy);
 let s=c.s;c.b.circle(58.*s,104.*s,25.*s,gui::mix(t.card,t.accent,0.10),1.);c.b.arc(58.*s,104.*s,28.*s,4.*s,1.,t.track,1.);if let Some(v)=v{c.b.arc(58.*s,104.*s,28.*s,4.*s,v.remaining_percent as f32/100.,color,1.);}c.logo(usize::from(d.settings.provider==quotahub::provider::Provider::Claude),42.,88.,32.,t.text);c.text(label(i),106.,70.,l.width-340.,40.,28.,600,Face::Display,t.text,DT_LEFT|DT_SINGLELINE|DT_VCENTER);c.tx(&format!("{} · {}",d.plan(),d.settings.provider.name()),107.,110.,l.width-341.,24.,14.,400,t.dim);c.tx(d.state(),107.,136.,l.width-341.,21.,12.,400,if d.state()=="Connected"{t.green}else{t.faint});c.right(&level(v),620.+l.delta(),70.,192.,48.,36.,600,indicator_color(t,v,d.settings,i));c.right("Remaining",620.+l.delta(),115.,192.,24.,13.,400,t.dim);c.bar(662.+l.delta(),145.,150.,6.,v,threshold);
 c.round(28.,174.,306.,36.,8.,t.button);for (n,txt) in ["Overview","History","Statistics"].iter().enumerate(){let x=28.+n as f32*102.;let active=tab==n;let hover=c.over(x,174.,102.,36.);if active||hover{c.round(x+2.,176.,98.,32.,6.,if active{t.button_hover}else{t.card_hover});}c.tx(txt,x+6.,174.,90.,36.,13.,if active{600}else{400},if active{t.text}else{t.dim});}c.line(28.,211.,l.right(),211.,t.stroke);c.round(underline,207.,76.,3.,1.5,t.accent);if matches!(tab,1|2){let(x,y,w,h)=l.export_button();c.button("Export CSV",x,y,w,h,false,export::available(&d.points,end));}
 let reset=v.and_then(|v|v.reset_at_unix);let rs=reset.map(|r|clock(r,"%d %b, %H:%M:%S")).unwrap_or_else(||"Unavailable".into());let used=v.map(|v|format!("{}%",v.used_percent)).unwrap_or_else(||"—".into());let count=d.points.iter().filter(|p|p.remaining[i].is_some()).count();
 if tab==0{let (eta,eta_note)=forecast_label(d,i,end);let values=[("Until reset",remain(reset),rs.clone(),"\u{e916}"),("Quota used",used,(if d.settings.provider==quotahub::provider::Provider::Claude{"Reported by Claude"}else{"Reported by Codex"}).into(),"\u{e9d2}"),("Est. time left",eta,eta_note,"\u{e787}"),("Readings",count.to_string(),d.history_label().into(),"\u{e9f9}")];for (n,(title,val,note,ico))in values.iter().enumerate(){let (x,y,w)=l.stat(n);c.stat(x,y,w,title,val,note,ico);}}
 if tab==2{let start=d.points.partition_point(|p|p.at<end.saturating_sub(statistics::PERIOD*statistics::DAYS as i64));let stop=d.points.partition_point(|p|p.at<=end);let st=observed(&d.points[start.min(stop)..stop],i);let fmt=|v:Option<i32>|v.map(|n|format!("{n}%")).unwrap_or_else(||"—".into());let values=[("Minimum",fmt(st.minimum),"Observed remaining".to_string(),"\u{e74b}"),("Maximum",fmt(st.maximum),"Observed remaining".into(),"\u{e74a}"),("Observed drop",st.drop_pp.map(|n|format!("{n} pp")).unwrap_or_else(||"—".into()),"Across valid samples".into(),"\u{e9d2}"),("Readings",st.count.to_string(),d.history_label().into(),"\u{e9f9}")];for (n,(title,val,note,ico))in values.iter().enumerate(){let (x,y,w)=l.stat(n);c.stat(x,y,w,title,val,note,ico);}}
 let (cy,ch)=l.chart_box(tab);c.card(28.,cy,l.content_width(),ch);if tab==2{usage_bars(c,d,i,end,l,cy,ch);}else{c.tx(if tab==1{"Usage history"}else{"Remaining quota"},44.,cy+10.,172.,26.,14.,600,t.text);if let Some(area)=visible_chart(d,i,tab,range,end,l){let has_gap=!chart::bridges(&d.points,i,end-area.span,end).is_empty()||!chart::long_bridges(&d.points,i,end-area.span,end).is_empty();let has_reset=!chart::renewals(&d.points,i,end-area.span,end).is_empty();if has_gap&&has_reset{c.tx("Dashed: gaps",220.,cy+10.,82.,26.,10.,400,t.faint);c.tx("Blue: renewal",305.,cy+10.,92.,26.,10.,400,t.blue);}else if has_gap{c.tx("Dashed = between readings",220.,cy+10.,174.,26.,10.,400,t.faint);}else if has_reset{c.tx("Blue = renewal",220.,cy+10.,174.,26.,10.,400,t.blue);}if tab==1{let (x,y,w)=l.range_button(5);c.button("Observed",x,y,w,26.,range==5,true);for (n,a) in ["1h","6h","24h","3d","7d"].iter().enumerate(){let (x,y,w)=l.range_button(n);c.button(a,x,y,w,26.,range==n,true);}}else{let text=if area.span<86400{format!("{} · {}h",tr("Observed range"),area.span/3600)}else{tr("Last 24 hours").to_owned()};c.right(&text,550.+l.delta(),cy+10.,244.,26.,12.,400,t.dim);}let projection=visible_projection(d,i,tab,end,area.span);if projection.is_some(){c.tx("Forecast · estimated",if l.narrow{44.}else{400.},cy+(if l.narrow{36.}else{10.}),146.,26.,10.,400,t.green);}c.chart(&d.points,i,area.span,area.x,area.y,area.w,area.h,false,end,projection);}}
 let ay=l.account_y();c.card(28.,ay,l.content_width(),94.);c.tx("Account information",44.,ay+8.,350.,26.,14.,600,t.text);c.button("Manage usage ↗",610.+l.delta(),ay+6.,184.,28.,false,true);let credit=d.snapshot.as_ref().filter(|_|!d.stale).and_then(|s|s.available_reset_credits).map(|n|n.to_string()).unwrap_or_else(||"Unavailable".into());let sync=d.snapshot.as_ref().map(|s|clock(s.fetched_at_unix,"%d %b, %H:%M:%S")).unwrap_or_else(||"Never".into());for (n,(k,v)) in [("Account",d.plan()),("Available quota resets",credit),("Last sync",sync)].iter().enumerate(){let col=(l.content_width()-19.)/3.;let x=44.+n as f32*col;c.tx(k,x,ay+38.,col-15.,18.,12.,400,t.faint);c.tx(v,x,ay+59.,col-15.,19.,13.,400,t.text);} }
fn control_enabled(hit:motion::DashHit,d:&Data)->bool{match hit{motion::DashHit::ExportCsv=>export::available(&d.points,now()),motion::DashHit::Preference(quotahub::startup::COMMAND)=>d.startup.can_toggle(),motion::DashHit::Preference(45|46|47)=>d._xaml,motion::DashHit::Preference(110)=>d.settings.counters[0]!=Default::default(),motion::DashHit::Preference(126)=>d.settings.counters[1]!=Default::default(),_=>true}}
#[cfg(feature="experimental-xaml")]
fn settings_widget_preview(c:&mut Draw,d:&Data,a:Settings){
 let t=c.t;c.tx("Live preview · actual XAML",444.,82.,350.,28.,18.,600,t.text);
 c.round(444.,116.,350.,204.,10.,t.bg);
 if !a.provider_widget{c.tx("Provider widget off",464.,188.,310.,32.,13.,400,t.dim);return;}
 let values=std::array::from_fn(|i|if !a.widget_visible[i]{[-2,-2]}else if let Some(s)=d.providers[i].as_ref(){[s.five_hour.as_ref().map_or(-1,|w|w.remaining_percent),s.weekly.as_ref().map_or(-1,|w|w.remaining_percent)]}else{[-1,-1]});
 let levels=values.map(|v|v.into_iter().filter(|n|*n>=0).min().unwrap_or(-1));
 let now=chrono::Utc::now().timestamp();let entries=quotahub::reset_alerts::view().entries;
 let indicator=std::array::from_fn(|i|a.widget_reset_indicator&&entries.iter().any(|e|e.provider==i&&win_card::upcoming(e,now)));
 let dpi=std::env::var("QUOTAHUB_PREVIEW_DPI").ok().and_then(|v|v.parse::<u32>().ok()).filter(|v|(96..=480).contains(v)).unwrap_or_else(||(96.*c.s).round()as u32);
 let (pixels,width,height)=crate::win_xaml::preview_frame(a,values,levels,indicator,crate::win_icons::taskbar_is_light(),dpi);
 let y=116.+(204.-height as f32/c.s)/2.;c.pixels(454.,y,width,height,&pixels);
 c.tx("Warning threshold",444.,342.,150.,24.,12.,400,c.t.dim);c.right(&format!("{} {}% · {} {}%",tr("5-hour"),a.threshold_for(0),tr("Weekly"),a.threshold_for(1)),594.,342.,200.,24.,12.,500,c.t.text);
}
#[cfg(not(feature="experimental-xaml"))]
fn settings_widget_preview(c:&mut Draw,_d:&Data,a:Settings){let t=c.t;c.tx("Live preview",444.,82.,350.,28.,18.,600,t.text);c.round(444.,116.,350.,204.,10.,t.bg);if !a.provider_widget{c.tx("Provider widget off",464.,188.,310.,32.,13.,400,t.dim);}}
fn settings_hover_preview(c:&mut Draw,d:&Data,selected:usize,a:Settings,preview_fonts:&mut win_card::CardFonts){
 let t=c.t;c.tx("Live preview · native hover",444.,82.,350.,28.,18.,600,t.text);
 let light=crate::win_icons::taskbar_is_light();let content=if a.unified_hover||a.provider_widget{win_card::unified(preview_fonts,c.s,light,&d.providers,&d.provider_points,a)}else{
  let index=if a.hover_providers[selected]{selected}else if a.hover_providers[0]{0}else if a.hover_providers[1]{1}else{c.tx("Hover disabled",444.,132.,300.,28.,13.,400,t.dim);return;};
  let window=d.providers[index].as_ref().and_then(|p|p.five_hour.as_ref());
  let points=d.provider_points[index].as_ref();
  let countdown=window.and_then(|w|w.reset_at_unix).map(|at|remain(Some(at))).unwrap_or_default();
  win_card::content(preview_fonts,c.s,light,index,window,&countdown,points,None,a.threshold_for(index),a.green_indicator,a.red_indicator,false,a.hover_graphs)
 };
 let (fill,stroke)=win_card::colors(light);let x=c.px_x(444.).round();let y=c.px(116.).round();
 c.b.card(x,y,content.w as f32,content.h as f32,8.*c.s,fill,stroke);c.pixels(444.,116.,content.w,content.h,&content.px);
}
fn settings_page(c:&mut Draw,d:&Data,selected:usize,tab:usize,preview_fonts:&mut win_card::CardFonts,threshold_edit:Option<&(usize,String,bool)>){let t=c.t;let a=d.settings;let l=a.layout;
 c.button("‹  Dashboard",28.,18.,120.,34.,false,true);c.tx("Settings",28.,48.,130.,28.,21.,600,t.text);c.round(18.,76.,144.,516.,8.,t.card);
 for (i,label) in motion::SETTINGS_ITEMS.iter().enumerate(){let y=82.+i as f32*56.;c.nav_item(label,settings_icon(motion::SETTINGS_PAGES[i]),26.,y,128.,42.,motion::SETTINGS_PAGES[i]==tab);}
 for y in [299.,411.]{c.line(34.,y,146.,y,t.stroke);}
 c.ox=170.;
 if (4..=5).contains(&tab){c.button("5-hour",44.,18.,112.,34.,tab==4,true);c.button("Weekly",164.,18.,112.,34.,tab==5,true);c.tx("Provider preferences",296.,18.,440.,34.,20.,600,t.text);}
 if tab==6 {
  let cfg=quotahub::reset_alerts::Config::load();
  c.card(28.,68.,393.,510.);c.card(428.,68.,384.,510.);
  c.tx("Reset Alerts",44.,78.,350.,28.,18.,600,t.text);
  c.tx("Private relay",444.,78.,350.,28.,18.,600,t.text);
  for b in motion::RESET_CONTROLS {let active=match b.cmd{200=>cfg.enabled,201=>cfg.reminders,207=>cfg.public_feed,208=>!cfg.disabled[0],209=>!cfg.disabled[1],_=>false};if matches!(b.cmd,200|201|207|208|209){c.toggle(tr(b.label),b.x,b.y,b.w,34.,active,true);}else{c.button(tr(b.label),b.x,b.y,b.w,34.,false,true);}}
  for (i,sound) in cfg.sounds.iter().enumerate() {
  let name=sound.as_deref().and_then(|p|std::path::Path::new(p).file_name()).map(|n|n.to_string_lossy().chars().take(24).collect::<String>()).unwrap_or_else(||tr("System sound").to_owned());
   c.tx(&name,44.+i as f32*182.,188.,170.,24.,12.,400,t.dim);
  }
  let v=quotahub::reset_alerts::view();
  let local=|n:i64| quotahub::reset_alerts::local_datetime(n).unwrap_or_default();
  let heartbeat=v.heartbeat.map(|t|chrono::Utc::now().timestamp().saturating_sub(t)<=900).unwrap_or(false);
  for (i,y) in [365.,435.].into_iter().enumerate() {
   let volume=cfg.volume(i);
   c.tx(&format!("{}: {volume}%",tr(if i==0{"Codex volume"}else{"Claude volume"})),44.,y,350.,22.,13.,600,t.text);
   c.round(44.,y+26.,352.,8.,4.,t.bg);
   if volume>0 {c.round(44.,y+26.,352.*volume as f32/100.,8.,4.,t.accent);}
   c.round(40.+344.*volume as f32/100.,y+21.,16.,18.,8.,t.accent);
  }
  c.tx(if v.connected{"Relay connected"}else{"Relay not checked / offline"},44.,510.,360.,24.,14.,600,t.text);
  c.tx(if heartbeat{"Service online"}else{"Service status unknown / stale"},44.,534.,360.,24.,13.,400,t.dim);
  c.tx(&format!("{}: {}",tr("Checked"),v.checked.map(local).unwrap_or_else(||tr("Never").into())),44.,558.,360.,24.,13.,400,t.dim);
  c.tx("Announcements",444.,300.,350.,24.,16.,600,t.text);
  let now=chrono::Utc::now().timestamp();
  let next=v.entries.iter().filter_map(|e|e.announced_at()).filter(|t|*t>now).min();
  let countdown=next.map(|t|{let s=t-now;format!("{} - {}h {}m",local(t),s/3600,(s%3600)/60)}).unwrap_or_else(||"No dated reset announced".into());
  c.tx(&countdown,444.,330.,350.,24.,13.,400,t.dim);
  for (i,e) in v.entries.iter().rev().skip(v.page*3).take(3).enumerate() {
   let label=if e.provider==0{"Codex"}else{"Claude"};
   let summary=e.message.lines().next().unwrap_or("").chars().take(38).collect::<String>();
   let local=e.is_account_confirmation();
   let applied=e.is_public_application();
   let when=if local||applied {quotahub::reset_alerts::local_datetime(e.observed)} else {e.announced_at().and_then(quotahub::reset_alerts::local_datetime)};
   let state=if local||applied||e.is_announcement(){win_card::reset_context(e)}else{&summary};
   let text=when.map(|date|format!("{label}: {} · {date}",tr(state))).unwrap_or_else(||format!("{label}: {}",tr(state)));
   if e.url().is_some() {c.button(&text,444.,360.+i as f32*36.,350.,32.,false,true);}
   else {c.tx(&text,444.,360.+i as f32*36.,350.,24.,12.,400,t.text);}
  }
  return;
 }
 if tab==7 || tab==8 {
  c.card(28.,68.,393.,480.);c.card(428.,68.,384.,480.);
  let controls=if tab==7{motion::WIDGET_CONTROLS}else{motion::HOVER_CONTROLS};
  for b in controls {
   let active=match b.cmd{540=>a.provider_widget,541=>a.unified_hover,542=>a.hover_graphs,543=>a.hover_resets,544=>a.widget_reset_indicator,545..=546=>a.widget_visible[(b.cmd-545)as usize],547..=548=>a.hover_providers[(b.cmd-547)as usize],550..=557=>a.widget_modes[((b.cmd-550)/4)as usize]==((b.cmd-550)%4)as u8,558=>a.green_indicator,559=>a.red_indicator,_=>false};
   if b.cmd>=550&&b.cmd<=557{continue;}if b.cmd<=549||matches!(b.cmd,558|559){c.toggle(b.label,b.x,b.y,b.w,34.,active,true);}else{c.button(b.label,b.x,b.y,b.w,34.,active,true);}
  }
  if tab==7 {
   c.segmented(&motion::WIDGET_CONTROLS[3..7],550+a.widget_modes[0]as u32);c.segmented(&motion::WIDGET_CONTROLS[7..11],554+a.widget_modes[1]as u32);
   for (y,label) in [(82.,"Provider widget"),(160.,"Providers"),(238.,"Codex"),(316.,"Claude"),(394.,"Quota indicators")] {c.tx(label,44.,y,350.,24.,14.,600,t.text);}
   c.tx("Red applies at or below the low quota threshold.",44.,464.,370.,20.,11.,400,t.dim);
   settings_widget_preview(c,d,a);
  } else {
   for (y,label) in [(82.,"Unified hover"),(160.,"Providers"),(238.,"History graphs and resets")] {c.tx(label,44.,y,350.,24.,14.,600,t.text);}
   settings_hover_preview(c,d,selected,a,preview_fonts);
   c.tx("Hides chart, labels and reserved space. History keeps collecting.",44.,312.,370.,36.,12.,400,t.dim);
  }
  return;
 }
 if (4..=5).contains(&tab){counter_settings_page(c,d,tab-4,threshold_edit);return;}
 if (9..=12).contains(&tab){
  let title=match tab{9=>"Notifications",10=>"Appearance",11=>"Advanced",_=>"About"};
  c.card(28.,68.,777.,532.);c.tx(title,48.,86.,700.,32.,22.,600,t.text);
  if tab==9 {
   let relay=quotahub::reset_alerts::view();
   c.tx("Delivery by event",48.,116.,350.,24.,15.,600,t.text);
   c.tx("Windows",420.,116.,160.,24.,12.,600,t.dim);c.tx("Mobile · account",610.,116.,160.,24.,12.,600,t.dim);
   let events=["5-hour ordinary renewal","Weekly ordinary renewal","Low quota","Extraordinary possible","Extraordinary confirmed","Extraordinary applied","Banked reset"];
   let kinds=[quotahub::notification::EventKind::OrdinaryFiveHour,quotahub::notification::EventKind::OrdinaryWeekly,quotahub::notification::EventKind::LowQuota,quotahub::notification::EventKind::ExtraordinaryPossible,quotahub::notification::EventKind::ExtraordinaryConfirmed,quotahub::notification::EventKind::ExtraordinaryApplied,quotahub::notification::EventKind::BankedReset];
   for (i,(label,kind)) in events.into_iter().zip(kinds).enumerate(){let y=148.+i as f32*48.;c.tx(tr(label),48.,y,350.,34.,13.,500,t.text);c.toggle(tr("Windows"),420.,y,160.,34.,a.notifications.allows(kind,quotahub::notification::Channel::Windows),true);c.toggle(tr("Mobile"),610.,y,160.,34.,a.notifications.allows(kind,quotahub::notification::Channel::Mobile),true);}
   c.toggle("Low quota alerts",48.,492.,180.,34.,a.alerts,true);c.toggle("Renewal alerts",244.,492.,180.,34.,a.reset_alerts,true);
   c.tx(if relay.connected{"Relay online"}else{"Relay status unavailable"},454.,496.,310.,20.,12.,600,if relay.connected{t.green}else{t.dim});
   c.tx("Mobile routes apply to account events. Public relay alerts continue while this PC is off.",48.,548.,720.,22.,11.,400,t.dim);
  } else if tab==10 {
   c.tx("Windows theme",48.,142.,330.,24.,15.,600,t.text);c.tx("System colors · per-monitor DPI · monitor-aware placement",48.,174.,650.,22.,13.,400,t.dim);
   for (i,(label,color)) in [("System window",t.bg),("Surface",t.card),("Accent",t.accent),("Text",t.text)].into_iter().enumerate(){let x=48.+i as f32*104.;c.round(x,222.,82.,54.,8.,color);c.tx(label,x,282.,82.,20.,11.,400,t.dim);}
   c.toggle("Animations",48.,340.,180.,36.,a.animations,true);c.tx("Animation also respects the Windows accessibility setting.",48.,390.,560.,24.,12.,400,t.dim);
   c.tx("Live component preview",468.,142.,300.,24.,15.,600,t.text);c.round(468.,180.,296.,176.,8.,t.bg);
   c.logo(0,486.,196.,16.,t.text);c.tx("Codex",510.,196.,180.,20.,13.,600,t.text);c.bar(486.,226.,250.,8.,d.providers[0].as_ref().and_then(|s|s.weekly.as_ref()),a.threshold_for(1));
   c.logo(1,486.,254.,16.,t.text);c.tx("Claude",510.,254.,180.,20.,13.,600,t.text);c.bar(486.,284.,250.,8.,d.providers[1].as_ref().and_then(|s|s.weekly.as_ref()),a.threshold_for(1));
   c.tx("Same palette as the dashboard.",486.,316.,250.,32.,11.,400,t.dim);
  } else if tab==11 {
   c.tx("Refresh and local storage",48.,142.,350.,24.,15.,600,t.text);
   c.tx(&format!("{} · {} {}",tr("Provider refresh"),a.interval_secs,tr("seconds")),48.,178.,350.,22.,13.,400,t.text);
   c.tx(&format!("{} · {} {}",tr("History"),d.points.len(),tr("readings")),48.,208.,350.,22.,13.,400,t.text);
   c.tx(if a.keep_history{"Quota history retained locally for seven days."}else{"History persistence is disabled."},48.,238.,350.,40.,12.,400,t.dim);
   c.toggle("Adaptive refresh",48.,300.,180.,36.,a.adaptive_refresh,true);c.toggle("Save history",244.,300.,180.,36.,a.keep_history,true);
   c.tx("Quota checks run in the background.",468.,142.,300.,42.,14.,500,t.text);
   c.tx("No extra Windows service.",468.,202.,300.,18.,12.,400,t.dim);
   c.tx("The relay keeps public alerts running",468.,222.,300.,18.,12.,400,t.dim);
   c.tx("while this PC is off.",468.,240.,300.,18.,12.,400,t.dim);
   c.tx(&format!("{} · {}",tr("Current state"),tr(d.state())),468.,300.,300.,24.,13.,400,t.text);
   c.button(tr("Install update…"),48.,360.,180.,34.,false,true);
  } else {
   c.tx("QuotaHub",48.,142.,300.,32.,20.,600,t.text);c.tx(&format!("{} {}",tr("Version"),env!("CARGO_PKG_VERSION")),48.,182.,300.,24.,14.,400,t.dim);
   c.tx("Native Rust quota dashboard for Codex and Claude.",48.,224.,500.,24.,13.,400,t.text);
   c.tx("XAML taskbar integration with a native tray fallback.",48.,256.,500.,24.,13.,400,t.dim);
   c.tx("QuotaHub keeps account readings local and sends only reset alert events to the configured relay.",48.,304.,650.,42.,12.,400,t.dim);
  }
  return;
 }
 c.card(28.,68.,393.,532.);c.card(428.,68.,384.,532.);
 for (x,y,label) in [(44.,82.,"Layout"),(44.,160.,"Default counter style"),(44.,238.,"Default percentage"),(44.,316.,"Arrangement"),(44.,394.,"Hover"),(44.,472.,"Position"),(444.,82.,"Refresh interval"),(444.,160.,"Local history"),(626.,160.,"Dashboard monitor"),(444.,238.,"Notifications"),(444.,316.,"Default low quota threshold")]{c.tx(label,x,y,350.,24.,14.,600,t.text);}
 let refresh=match a.interval_secs{30=>20,60=>21,120=>22,_=>23};let threshold=25+[5,10,25].iter().position(|v|*v==a.threshold).unwrap_or(1)as u32;
 c.segmented(&motion::CONTROLS[0..3],if l.individual{42}else if l.stacked(){41}else{40});
 c.segmented(&motion::CONTROLS[3..5],if l.icons{48}else{49});c.segmented(&motion::CONTROLS[5..7],if a.show_used{51}else{50});
 c.segmented(&motion::CONTROLS[13..17],refresh);c.segmented(&motion::CONTROLS[21..24],threshold);
 for b in motion::CONTROLS{if matches!(b.cmd,40..=42|48..=51|20..=23|25..=27){continue;}let active=match b.cmd{44=>l.reverse,45=>!l.unlocked,11=>a.hover,15=>a.animations,12=>a.keep_history,13=>a.alerts,14=>a.reset_alerts,24=>a.adaptive_refresh,quotahub::startup::COMMAND=>d.startup.registered==Some(true),_=>false};if b.cmd==quotahub::monitor::COMMAND{let label=if a.dashboard_display==0{tr("Follow cursor").to_string()}else{format!("DISPLAY{}",a.dashboard_display)};c.button(&label,b.x,b.y,b.w,34.,a.dashboard_display!=0,true);}else if matches!(b.cmd,44|45|11|15|12|13|14|24|quotahub::startup::COMMAND){c.toggle(b.label,b.x,b.y,b.w,34.,active,control_enabled(motion::DashHit::Preference(b.cmd),d));}else{c.button(b.label,b.x,b.y,b.w,34.,active,control_enabled(motion::DashHit::Preference(b.cmd),d));}}
 c.button("Reset Alerts",444.,510.,350.,34.,false,true);
 c.tx(d.startup.message(),44.,557.,350.,22.,12.,400,if d.startup.error{t.red}else{t.dim});
 c.tx("Windows can disable startup apps.",44.,578.,350.,18.,12.,400,t.dim);
 c.tx("Slow to 5 min when idle for 5 min.",444.,454.,350.,20.,12.,400,t.dim);
 c.tx("Click to cycle · next open",626.,224.,170.,14.,11.,400,t.dim);
 c.tx("Normal refresh resumes on activity.",444.,474.,350.,18.,12.,400,t.dim);
 c.tx("Taskbar preview",444.,494.,350.,23.,14.,600,t.text);
 c.round(444.,519.,350.,65.,6.,t.bg);
 let order=l.order();let stacked=l.stacked();let w=if stacked{54.}else{104.};let x=619.-w/2.;let y=if stacked{530.}else{538.};
 if !l.individual{c.round(x-3.,y-2.,w+6.,if stacked{44.}else{29.},4.,t.button_hover);}
 for (n,i) in order.into_iter().enumerate(){let xx=if stacked{x}else{x+n as f32*52.};let yy=if stacked{y+n as f32*20.}else{y};let v=d.window(i);let value=v.map(|v|format!("{}%",if a.used_for(i){v.used_percent}else{v.remaining_percent})).unwrap_or_else(||"—".into());
 if l.individual{c.round(xx-1.,yy-2.,52.,29.,4.,t.button_hover);}
 c.text(if a.icons_for(i){glyph(i)}else{if i==0{"5h"}else{"7d"}},xx,yy,20.,24.,if a.icons_for(i){16.}else{12.},400,if a.icons_for(i){Face::Icons}else{Face::Text},t.dim,DT_CENTER|DT_VCENTER|DT_SINGLELINE);
 c.tx(&value,xx+21.,yy,32.,24.,13.,400,indicator_color(t,v,a,i));}
 c.tx(&format!("{}: {} {} · {} {}",tr("Individual preferences"),tr("5-hour"),tr(if a.counters[0]==Default::default(){"defaults"}else{"custom"}),tr("Weekly"),tr(if a.counters[1]==Default::default(){"defaults"}else{"custom"})),28.,624.,430.,30.,12.,400,t.dim);
 c.tx("Language",470.,624.,100.,30.,13.,600,t.text);c.button("English",574.,622.,112.,34.,a.language==Language::English,true);c.button("Español",694.,622.,112.,34.,a.language==Language::Spanish,true);
}
fn counter_settings_page(c:&mut Draw,d:&Data,i:usize,threshold_edit:Option<&(usize,String,bool)>){
 let t=c.t;let a=d.settings;let inherited=a.counters[i]==Default::default();
 c.card(28.,68.,393.,532.);c.card(428.,68.,384.,532.);
 for (x,y,label) in [(44.,82.,"Counter style"),(44.,160.,"Percentage"),(44.,238.,"Hover"),(44.,394.,"Restore preferences"),(444.,82.,"Low quota warning"),(444.,160.,"Quota renewal"),(444.,238.,"Warning threshold")]{c.tx(label,x,y,350.,24.,14.,600,t.text);}
 c.segmented(&motion::COUNTER_CONTROLS[0..2],if a.icons_for(i){0}else{1});c.segmented(&motion::COUNTER_CONTROLS[2..4],if a.used_for(i){3}else{2});
 for cmd in [11u32,12]{let b=motion::COUNTER_CONTROLS.iter().find(|b|b.cmd==cmd).unwrap();c.button(b.label,b.x,b.y,b.w,34.,false,control_enabled(motion::DashHit::Preference(100+i as u32*16+b.cmd),d));}
 c.round(552.,268.,100.,34.,7.,t.button);let value=threshold_edit.filter(|e|e.0==i).map(|e|if e.2{format!("{}%",a.threshold_for(i))}else{format!("{}%",e.1)}).unwrap_or_else(||format!("{}%",a.threshold_for(i)));c.text(&value,552.,268.,100.,34.,14.,600,Face::Text,t.text,DT_CENTER|DT_VCENTER|DT_SINGLELINE);
 for b in motion::COUNTER_CONTROLS{if matches!(b.cmd,0..=3|11|12){continue;}let active=match b.cmd{4=>a.hover_for(i),5=>a.alerts_for(i),9=>a.renewal_for(i),10=>inherited,_=>false};c.toggle(b.label,b.x,b.y,b.w,34.,active,control_enabled(motion::DashHit::Preference(100+i as u32*16+b.cmd),d));}
 c.tx(if inherited{"Using shared defaults"}else{"Custom preferences · saved locally"},44.,342.,350.,28.,13.,400,t.dim);
 c.tx("Applies only to this counter.",44.,469.,350.,30.,13.,400,t.dim);
 c.tx("Click the value to type 1–100 · Enter to save.",444.,336.,350.,25.,12.,400,t.dim);
 c.tx("Taskbar preview",444.,420.,350.,28.,14.,600,t.text);
 c.round(444.,459.,350.,72.,6.,t.bg);
 let v=d.window(i);let value=v.map(|v|format!("{}%",if a.used_for(i){v.used_percent}else{v.remaining_percent})).unwrap_or_else(||"—".into());
 c.round(578.,479.,82.,32.,4.,t.button_hover);
 c.text(if a.icons_for(i){glyph(i)}else{if i==0{"5h"}else{"7d"}},585.,479.,22.,32.,if a.icons_for(i){16.}else{12.},400,if a.icons_for(i){Face::Icons}else{Face::Text},t.text,DT_CENTER|DT_VCENTER|DT_SINGLELINE);
 c.tx(&value,611.,479.,45.,32.,13.,400,indicator_color(t,v,a,i));
 c.tx("Shared defaults remain available in General.",28.,624.,784.,30.,13.,400,t.dim);
}
fn redraw(h:HWND){DASH_DIRTY.with(|d|d.set(true));repaint(h);}
fn repaint(h:HWND){if !h.0.is_null(){unsafe{let _=InvalidateRect(Some(h),None,false);}}}
fn viewport(h:HWND)->Option<motion::Viewport>{unsafe{let mut r=RECT::default();GetClientRect(h,&mut r).ok()?;let tab=STATE.with(|s|s.borrow().tab);motion::Viewport::for_page(r.right-r.left,r.bottom-r.top,windows::Win32::UI::HiDpi::GetDpiForWindow(h).max(96),tab)}}
fn mouse_logical(v:motion::Viewport,lp:LPARAM)->Option<(f32,f32)>{v.logical((lp.0 as u16 as i16)as i32,((lp.0>>16)as u16 as i16)as i32)}
fn threshold_edit_click(h:HWND,x:f32,y:f32)->bool{
 let action=STATE.with(|s|{let mut s=s.borrow_mut();
  if (4..=5).contains(&s.tab)&&(722. ..822.).contains(&x)&&(268. ..302.).contains(&y){let i=s.tab-4;s.threshold_edit=Some((i,String::new(),true));return (true,None);}
  (false,s.threshold_edit.take())
 });
 if action.0{unsafe{let _=SetFocus(Some(h));}redraw(h);return true;}
 if let Some((i,text,initial))=action.1{if !initial&&!text.is_empty(){if let Ok(value)=text.parse::<u32>(){let value=value.clamp(1,100);let cmd=1000+(i as u32)*101+value;let owner=STATE.with(|s|s.borrow().owner);unsafe{let _=PostMessageW(Some(owner),PREFERENCE,WPARAM(cmd as usize),LPARAM(0));}}}redraw(h);}
 false
}
fn threshold_edit_char(h:HWND,ch:u16)->bool{
 let (handled,done)=STATE.with(|s|{let mut s=s.borrow_mut();if s.threshold_edit.is_none(){return (false,None);}if ch==13{return (true,s.threshold_edit.take());}let Some((_,text,initial))=s.threshold_edit.as_mut()else{return (false,None);};match ch{8=>{if *initial{text.clear();*initial=false;}else{text.pop();}},48..=57=>{if *initial{text.clear();*initial=false;}if text.len()<3{text.push(char::from_u32(ch as u32).unwrap_or('0'));}},_=>return (true,None)}(true,None)});
 if let Some((i,text,initial))=done{if !initial&&!text.is_empty(){if let Ok(value)=text.parse::<u32>(){let cmd=1000+i as u32*101+value.clamp(1,100);let owner=STATE.with(|s|s.borrow().owner);unsafe{let _=PostMessageW(Some(owner),PREFERENCE,WPARAM(cmd as usize),LPARAM(0));}}}}
 if handled{redraw(h);}handled
}
pub fn is_open()->bool{STATE.with(|s|{let s=s.borrow();!s.dash.0.is_null()||!s.hover.0.is_null()||s.target.is_some()})}
pub fn provider_data(snapshots:[Option<Snapshot>;2],points:[std::sync::Arc<Vec<Point>>;2]){
 STATE.with(|s|{let mut s=s.borrow_mut();s.providers=snapshots;s.provider_points=points;});
}
pub fn update(snapshot:Option<Snapshot>,status:String,stale:bool,busy:bool,xaml:bool,points:std::sync::Arc<Vec<Point>>,settings:Settings,identified:bool,history_error:bool,startup:quotahub::startup::View){let (a,b,lang_changed)=STATE.with(|s|{let mut s=s.borrow_mut();let lang_changed=s.data.settings.language!=settings.language;if s.data.settings.animations&&!settings.animations{let tab=s.tab.min(2);s.nav.underline=gui::Tween::new(36.+102.*tab as f32);s.nav.reveal=gui::Tween::new(1.);if !s.dash.0.is_null(){unsafe{let _=KillTimer(Some(s.dash),DASH_ANIM);}}}let providers=s.providers.clone();let provider_points=s.provider_points.clone();s.data=Data{snapshot,providers,provider_points,status,stale,busy,_xaml:xaml,points,settings,identified,history_error,startup};s.content=None;s.dirty=true;(s.dash,s.hover,lang_changed)});if lang_changed&&!a.0.is_null(){unsafe{let _=SetWindowTextW(a,&windows::core::HSTRING::from(tr("QuotaHub \u{b7} Usage")));}}redraw(a);redraw(b);}
fn inside(p:POINT,r:RECT)->bool{p.x>=r.left&&p.x<r.right&&p.y>=r.top&&p.y<r.bottom}
fn cursor()->POINT{let mut p=POINT::default();unsafe{let _=GetCursorPos(&mut p);}p}
// The hover window is a per-pixel layered surface, not a WM_PAINT/GDI window.
// Never erase the visible dashboard before presenting its completed back buffer.
fn paint(h:HWND,is_hover:bool){unsafe{
 let mut ps=PAINTSTRUCT::default();let dc=BeginPaint(h,&mut ps);
 if !is_hover{
  let t=Theme::current();let mut client=RECT::default();let _=GetClientRect(h,&mut client);
  let w=client.right-client.left;let ht=client.bottom-client.top;
  let mut presented=false;
  if let Some(v)=viewport(h){let l=v.dashboard_layout();
   presented=STATE.with(|state|{let mut state=state.borrow_mut();let s=&mut *state;
    let resized=s.base_scale!=v.scale||s.base.as_ref().is_none_or(|b|b.w!=v.w||b.h!=v.h);
    if resized{if s.base_scale!=v.scale{s.fonts.clear();}s.base_scale=v.scale;s.base=Buffer::new(v.w,v.h);s.overlay=None;}
    let dirty=DASH_DIRTY.with(|d|d.replace(false));
    let Some(mut base)=s.base.take()else{return false;};
    let reveal=s.nav.reveal.value();
    if resized||dirty{base.clear(t.bg);s.base_at=now();let mut c=Draw{b:&mut base,f:&mut s.fonts,t,s:v.scale,ox:0.,mouse:s.dash_mouse,reveal};dashboard(&mut c,&s.data,s.selected,s.tab,s.range,s.nav.underline.value(),s.base_at,l,&s.providers,&s.provider_points,&mut s.hover_fonts,s.threshold_edit.as_ref());}
    let area=visible_chart(&s.data,s.selected,s.tab,s.range,s.base_at,l).filter(|a|reveal>=0.999&&s.dash_mouse.is_some_and(|(x,y)|a.contains(x,y)));
    let mut shown=false;
    if let Some(area)=area{
     if s.overlay.as_ref().is_none_or(|b|b.w!=v.w||b.h!=v.h){s.overlay=Buffer::new(v.w,v.h);}
     if let Some(mut overlay)=s.overlay.take(){
      if BitBlt(overlay.dc,0,0,v.w,v.h,Some(base.dc),0,0,SRCCOPY).is_ok(){
       let mut c=Draw{b:&mut overlay,f:&mut s.fonts,t,s:v.scale,ox:0.,mouse:s.dash_mouse,reveal};c.chart_cursor(&s.data.points,s.selected,area,s.base_at,visible_projection(&s.data,s.selected,s.tab,s.base_at,area.span));
       shown=BitBlt(dc,v.x,v.y,v.w,v.h,Some(overlay.dc),0,0,SRCCOPY).is_ok();
      }
      s.overlay=Some(overlay);
     }
    }
    if !shown{shown=BitBlt(dc,v.x,v.y,v.w,v.h,Some(base.dc),0,0,SRCCOPY).is_ok();}
    s.base=Some(base);shown
   });
   // Paint only uncovered letterbox margins; never overlap the completed frame.
   if presented{let margins=v.margins(w,ht);if margins.iter().any(|r|r[2]>r[0]&&r[3]>r[1]){let brush=CreateSolidBrush(t.bg);if !brush.0.is_null(){for [left,top,right,bottom] in margins{if right>left&&bottom>top{let _=FillRect(dc,&RECT{left,top,right,bottom},brush);}}let _=DeleteObject(HGDIOBJ(brush.0));}}}
  }
  // Allocation/presentation failure: clear once rather than leave stale pixels.
  if !presented{DASH_DIRTY.with(|d|d.set(true));let brush=CreateSolidBrush(t.bg);if !brush.0.is_null(){let _=FillRect(dc,&client,brush);let _=DeleteObject(HGDIOBJ(brush.0));}}
 }
 let _=EndPaint(h,&ps);
}}
fn volume_slider(h:HWND,lp:LPARAM)->bool {
 let Some(v)=viewport(h) else{return false};
 if STATE.with(|s|s.borrow().tab)!=6 {return false;}
 let Some((x,y))=mouse_logical(v,lp) else{return false};
 let provider=if (385. ..=409.).contains(&y){0} else if (455. ..=479.).contains(&y){1} else{return false};
 if !(40. ..=400.).contains(&x){return false;}
 let volume=(((x-44.)/352.*100.).round() as i32).clamp(0,100) as u32;
 let owner=STATE.with(|s|s.borrow().owner);
 unsafe {let _=PostMessageW(Some(owner),PREFERENCE,WPARAM((if provider==0{300}else{401})+volume as usize),LPARAM(0));}
 true
}
unsafe extern "system" fn proc(h:HWND,msg:u32,wp:WPARAM,lp:LPARAM)->LRESULT{unsafe{let hover={let mut class=[0u16;64];let n=GetClassNameW(h,&mut class).max(0)as usize;crate::util::from_wide(&class[..n])=="QuotaHub.HoverCard"};match msg{WM_LBUTTONDOWN if !hover&&volume_slider(h,lp)=>LRESULT(0),
 WM_MOUSEMOVE if !hover&&(wp.0&1)!=0&&volume_slider(h,lp)=>LRESULT(0),
 EXPORT_CSV if !hover=>{export_dialog(h);LRESULT(0)},WM_CHAR if !hover&&threshold_edit_char(h,wp.0 as u16)=>LRESULT(0),WM_TIMER if !hover&&wp.0==DASH_ANIM=>{let running=STATE.with(|s|{let s=s.borrow();s.tab<3&&(s.nav.reveal.running()||s.nav.underline.running())});if !running&&STATE.with(|s|s.borrow().tab)!=6{let _=KillTimer(Some(h),DASH_ANIM);}redraw(h);LRESULT(0)},WM_ERASEBKGND=>LRESULT(1),WM_PAINT=>{paint(h,hover);LRESULT(0)},WM_MOUSEACTIVATE if hover=>LRESULT(MA_NOACTIVATE as isize),WM_MOUSEMOVE if hover=>{let p=cursor();STATE.with(|s|{let Ok(mut s)=s.try_borrow_mut()else{return;};if s.cross.is_some()||s.fade_out.is_some(){return;}let Some(target)=s.target else{return;};let mut prefs=s.data.settings;if !prefs.unified_hover{prefs.hover_providers=[target.index==0,target.index==1];}let card_height=if prefs.unified_hover||prefs.provider_widget{win_card::unified_height(&s.providers,&s.provider_points,prefs)}else{HH};let Some((_,scale,_))=placement(target,card_height)else{return;};let Some(origin)=s.drawn else{return;};let x=(p.x-origin.x)as f32/scale;let y=(p.y-origin.y)as f32/scale;let pick=motion::card_scrub(x,y);if s.scrub!=pick{s.scrub=pick;s.content=None;s.dirty=true;}});LRESULT(0)},WM_MOUSEMOVE if !hover=>{let Some(vp)=viewport(h)else{return LRESULT(0);};let l=vp.dashboard_layout();let pos=mouse_logical(vp,lp);let (hand,base_changed,overlay_changed)=STATE.with(|s|{let mut s=s.borrow_mut();if !s.dash_tracking{let mut tme=TRACKMOUSEEVENT{cbSize:size_of::<TRACKMOUSEEVENT>()as u32,dwFlags:TME_LEAVE,hwndTrack:h,dwHoverTime:0};s.dash_tracking=TrackMouseEvent(&mut tme).is_ok();}let hit=|p:Option<(f32,f32)>|p.and_then(|(x,y)|l.hit(x,y,s.tab,s.data.busy)).filter(|h|control_enabled(*h,&s.data));let current=hit(pos);let previous=hit(s.dash_mouse);let area=if s.tab==2{None}else{l.chart_area(s.tab,s.range)};let overlay=motion::chart_pointer_changed(area,s.dash_mouse,pos);s.dash_mouse=pos;(current.is_some(),current!=previous,overlay)});let _=SetCursor(LoadCursorW(None,if hand{IDC_HAND}else{IDC_ARROW}).ok());if base_changed{redraw(h);}else if overlay_changed{repaint(h);}LRESULT(0)},0x02A3 if !hover=>{STATE.with(|s|{let mut s=s.borrow_mut();s.dash_tracking=false;s.dash_mouse=None;});redraw(h);LRESULT(0)},WM_SETCURSOR if !hover&&(lp.0&0xffff)as u32==HTCLIENT=>LRESULT(1),WM_LBUTTONUP if !hover=>{let Some(vp)=viewport(h)else{return LRESULT(0);};let l=vp.dashboard_layout();let Some((x,y))=mouse_logical(vp,lp)else{return LRESULT(0);};if threshold_edit_click(h,x,y){return LRESULT(0);}STATE.with(|a|{let mut a=a.borrow_mut();match l.hit(x,y,a.tab,a.data.busy).filter(|hit|control_enabled(*hit,&a.data)){Some(motion::DashHit::Quota(i))=>{let (t,r)=(a.tab,a.range);a.navigate(h,i,t,r);},Some(motion::DashHit::Tab(i))=>{let (q,r)=(a.selected,a.range);a.navigate(h,q,i,r);},Some(motion::DashHit::Range(i))=>{let (q,t)=(a.selected,a.tab);a.navigate(h,q,t,i);},Some(motion::DashHit::Settings)=>{let (q,r)=(a.selected,a.range);a.navigate(h,q,3,r);},Some(motion::DashHit::SettingsPage(t))=>{let (q,r)=(a.selected,a.range);a.navigate(h,q,t,r);},Some(motion::DashHit::ExportCsv)=>{let _=PostMessageW(Some(h),EXPORT_CSV,WPARAM(0),LPARAM(0));},Some(motion::DashHit::ManageUsage)=>{let _=PostMessageW(Some(a.owner),MANAGE_USAGE,WPARAM(0),LPARAM(0));},Some(motion::DashHit::Back)=>{let (q,t,r)=(a.selected,a.nav.back,a.range);a.navigate(h,q,t,r);},Some(motion::DashHit::InstallUpdate)=>{let _=PostMessageW(Some(a.owner),INSTALL_UPDATE,WPARAM(0),LPARAM(0));},Some(motion::DashHit::Preference(cmd))=>{let _=PostMessageW(Some(a.owner),PREFERENCE,WPARAM(cmd as usize),LPARAM(0));},Some(motion::DashHit::Refresh)=>{let _=PostMessageW(Some(a.owner),REFRESH,WPARAM(0),LPARAM(0));},None=>{}}});redraw(h);LRESULT(0)},WM_KEYDOWN if wp.0==0x74=>{let owner=STATE.with(|s|s.borrow().owner);let _=PostMessageW(Some(owner),REFRESH,WPARAM(0),LPARAM(0));LRESULT(0)},WM_KEYDOWN if wp.0==0x1b&&STATE.with(|s|s.borrow().threshold_edit.is_some())=>{STATE.with(|s|{s.borrow_mut().threshold_edit=None;});redraw(h);LRESULT(0)},WM_KEYDOWN if wp.0==0x1b=>{let back=STATE.with(|s|{let mut s=s.borrow_mut();if s.tab<3{return false;}let (q,t,r)=(s.selected,s.nav.back,s.range);s.navigate(h,q,t,r);true});if back{redraw(h);}else{let _=DestroyWindow(h);}LRESULT(0)},WM_DPICHANGED if hover=>{STATE.with(|s|{if let Ok(mut s)=s.try_borrow_mut(){s.content=None;s.dirty=true;}});LRESULT(0)},WM_SIZE if !hover=>{STATE.with(|s|{if let Ok(mut s)=s.try_borrow_mut(){s.dash_mouse=None;}});redraw(h);LRESULT(0)},WM_GETMINMAXINFO if !hover=>{let m=&mut *(lp.0 as *mut MINMAXINFO);let dpi=windows::Win32::UI::HiDpi::GetDpiForWindow(h).max(96)as i32;let mut mi=MONITORINFO{cbSize:size_of::<MONITORINFO>()as u32,..Default::default()};let mon=MonitorFromWindow(h,MONITOR_DEFAULTTONEAREST);let mut w=740*dpi/96;let mut height=650*dpi/96;if GetMonitorInfoW(mon,&mut mi).as_bool(){w=w.min(mi.rcWork.right-mi.rcWork.left);height=height.min(mi.rcWork.bottom-mi.rcWork.top);}m.ptMinTrackSize=POINT{x:w,y:height};LRESULT(0)},WM_DPICHANGED=>{STATE.with(|s|{if let Ok(mut s)=s.try_borrow_mut(){s.base=None;s.overlay=None;s.fonts.clear();s.dash_mouse=None;}});let r=&*(lp.0 as *const RECT);let _=SetWindowPos(h,None,r.left,r.top,r.right-r.left,r.bottom-r.top,SWP_NOZORDER|SWP_NOACTIVATE);redraw(h);LRESULT(0)},WM_SETTINGCHANGE=>{if hover{STATE.with(|s|{if let Ok(mut s)=s.try_borrow_mut(){s.content=None;s.dirty=true;}});}else{gui::style_frame(h,&Theme::current());redraw(h);}LRESULT(0)},WM_DESTROY=>{STATE.with(|s|{let mut s=s.borrow_mut();if s.dash==h{let _=KillTimer(Some(h),DASH_ANIM);s.dash=HWND::default();s.fonts.clear();s.base=None;s.overlay=None;s.dash_mouse=None;s.dash_tracking=false;s.threshold_edit=None;}if s.hover==h{s.hover=HWND::default();}});if !hover&&std::env::var_os("QUOTAHUB_DESIGN_PREVIEW").is_some(){let owner=STATE.with(|s|s.borrow().owner);if !owner.0.is_null(){let _=PostMessageW(Some(owner),WM_CLOSE,WPARAM(0),LPARAM(0));}}LRESULT(0)},_=>DefWindowProcW(h,msg,wp,lp)}}}
fn make(owner:HWND,hover:bool,anchor:POINT)->Option<HWND>{unsafe{let inst=GetModuleHandleW(None).ok()?;let class=if hover{HOVER}else{DASH};let wc=WNDCLASSEXW{cbSize:size_of::<WNDCLASSEXW>()as u32,lpfnWndProc:Some(proc),hInstance:inst.into(),hCursor:LoadCursorW(None,IDC_ARROW).unwrap_or_default(),hIcon:if hover{HICON::default()}else{LoadIconW(Some(inst.into()),PCWSTR(std::ptr::without_provenance(1))).unwrap_or_default()},lpszClassName:class,..Default::default()};let _=RegisterClassExW(&wc);let mon=MonitorFromPoint(anchor,MONITOR_DEFAULTTONEAREST);let mut mi=MONITORINFO{cbSize:size_of::<MONITORINFO>()as u32,..Default::default()};if !GetMonitorInfoW(mon,&mut mi).as_bool(){return None;}let mut dx=96;let mut dy=96;let _=windows::Win32::UI::HiDpi::GetDpiForMonitor(mon,windows::Win32::UI::HiDpi::MDT_EFFECTIVE_DPI,&mut dx,&mut dy);let work=mi.rcWork;let ww=work.right-work.left;let wh=work.bottom-work.top;let (bw,bh)=if hover{(HW,HH)}else{(DW,DH)};let s=(dx as f32/96.).min((ww-32).max(1)as f32/bw).min((wh-80).max(1)as f32/bh);let w=(bw*s).round()as i32;let h=(bh*s).round()as i32;let style=if hover{WS_POPUP}else{WS_OVERLAPPED|WS_CAPTION|WS_SYSMENU|WS_MINIMIZEBOX|WS_THICKFRAME|WS_MAXIMIZEBOX};let preview=std::env::var_os("QUOTAHUB_DESIGN_PREVIEW").is_some();let ex=if hover{WS_EX_TOOLWINDOW|WS_EX_NOACTIVATE|WS_EX_TOPMOST|WS_EX_LAYERED}else if preview{WS_EX_TOOLWINDOW|WS_EX_NOACTIVATE}else{WS_EX_APPWINDOW};let mut r=rect(0,0,w,h);if !hover{let _=AdjustWindowRectEx(&mut r,style,false,ex);}let w=r.right-r.left;let h=r.bottom-r.top;let (x,y)=if hover{((anchor.x-w/2).clamp(work.left,(work.right-w).max(work.left)),(anchor.y-h-10).clamp(work.top,(work.bottom-h).max(work.top)))}else{if preview{(-32000,-32000)}else{(work.left+(ww-w)/2,work.top+(wh-h)/2)}};let hwnd=CreateWindowExW(ex,class,&windows::core::HSTRING::from(tr("QuotaHub \u{b7} Usage")),style,x,y,w,h,if hover{Some(owner)}else{None},None,Some(inst.into()),None).ok()?;if !hover{gui::style_frame(hwnd,&Theme::current());}Some(hwnd)}}
pub fn show(owner:HWND){show_index(owner,None);}
pub fn show_settings_page(owner:HWND,tab:usize){show_index(owner,None);STATE.with(|s|{let mut s=s.borrow_mut();let (h,q,r)=(s.dash,s.selected,s.range);s.navigate(h,q,tab.min(12),r);redraw(h);});}
pub fn preview_page(owner:HWND,name:&str){let tab=match name{"overview"=>Some(0),"history"=>Some(1),"statistics"=>Some(2),"general"=>Some(3),"providers"|"provider-five-hour"=>Some(4),"provider-weekly"=>Some(5),"widget"=>Some(7),"hover"=>Some(8),"notifications"=>Some(9),"reset-alerts"=>Some(6),"appearance"=>Some(10),"advanced"=>Some(11),"about"=>Some(12),_=>None};if let Some(tab)=tab{show_index(owner,None);STATE.with(|s|{let mut s=s.borrow_mut();let(h,q,r)=(s.dash,if matches!(tab,1|2){1}else{s.selected},if tab==1{5}else{s.range});s.navigate(h,q,tab,r);redraw(h);});}}
pub fn show_index(owner:HWND,index:Option<usize>){hide_hover(owner);let existing=STATE.with(|s|{let mut s=s.borrow_mut();s.owner=owner;if let Some(i)=index.filter(|i|*i<2){let (h,t,r)=(s.dash,if s.tab>=3{s.nav.back}else{s.tab},s.range);s.navigate(h,i,t,r);}s.dash});unsafe{if !existing.0.is_null(){let preview=std::env::var_os("QUOTAHUB_DESIGN_PREVIEW").is_some();let _=ShowWindow(existing,if preview{SW_SHOWNOACTIVATE}else if IsIconic(existing).as_bool(){SW_RESTORE}else{SW_SHOW});if !preview{let _=SetForegroundWindow(existing);};redraw(existing);return;}let display=STATE.with(|s|s.borrow().data.settings.dashboard_display);if let Some(h)=make(owner,false,crate::win_monitor::anchor(display,cursor())){STATE.with(|s|{let mut s=s.borrow_mut();s.dash=h;if s.tab<3&&animate(s.data.settings.animations){s.nav.reveal=gui::Tween::new(0.);s.nav.reveal.go(1.,450.);SetTimer(Some(h),DASH_ANIM,15,None);}});let preview=std::env::var_os("QUOTAHUB_DESIGN_PREVIEW").is_some();if std::env::var_os("QUOTAHUB_PREVIEW_OFFSCREEN").is_some(){let _=SetWindowPos(h,None,-32000,-32000,0,0,SWP_NOSIZE|SWP_NOZORDER|SWP_NOACTIVATE);}let _=ShowWindow(h,if preview{SW_SHOWNOACTIVATE}else{SW_SHOW});if !preview{let _=SetForegroundWindow(h);};redraw(h);}}}
#[cfg(feature="experimental-xaml")]
pub fn hover_enter(owner:HWND,index:usize,slot:RECT)->bool{
 let isolated_preview=std::env::var_os("QUOTAHUB_DESIGN_PREVIEW").is_some();if index>1||(!isolated_preview&&!inside(cursor(),slot)){return false;}
 let changed=STATE.with(|s|{let mut s=s.borrow_mut();let animated=animate(s.data.settings.animations);if !animated{s.cross=None;s.old_content=None;s.cross_from=None;s.fade_started=None;s.fade_out=None;}if let Some(t)=s.target{
  if t.index==index&&t.slot.left==slot.left&&t.slot.right==slot.right&&t.slot.top==slot.top&&t.slot.bottom==slot.bottom&&s.fade_out.is_none(){return false;}
  if animated&&t.index!=index&&!s.hover.0.is_null(){let outgoing=if s.cross.is_some_and(|(_,at)|at.elapsed()<Duration::from_millis(65)){s.old_content.clone().or_else(||s.content.clone())}else{s.content.clone().or_else(||s.old_content.clone())};s.old_content=outgoing;s.cross_from=s.drawn;s.cross=Some((t.index,Instant::now()));s.fade_started=None;s.fade_out=None;}
 }if s.fade_out.take().is_some(){s.fade_started=Some(Instant::now());s.fade_alpha=s.alpha;}s.target=Some(Target{index,slot});s.outside=None;s.scrub=None;s.content=None;s.dirty=true;true});
 if changed{hover_timer(owner,motion::FRAME_MS);}changed
}
fn hover_timer(owner:HWND,ms:u32){let change=STATE.with(|s|{let mut s=s.borrow_mut();if s.timer_ms==ms{false}else{s.timer_ms=ms;true}});if change{unsafe{let _=SetTimer(Some(owner),HOVER_TIMER,ms,None);}}}
fn anchor(t:Target)->POINT{POINT{x:(t.slot.left+t.slot.right)/2,y:t.slot.top}}
fn placement(target:Target,card_height:f32)->Option<(POINT,f32,i32)>{unsafe{
 let a=anchor(target);let mon=MonitorFromPoint(a,MONITOR_DEFAULTTONEAREST);let mut mi=MONITORINFO{cbSize:size_of::<MONITORINFO>()as u32,..Default::default()};if !GetMonitorInfoW(mon,&mut mi).as_bool(){return None;}
 let mut dx=96;let mut dy=96;let _=windows::Win32::UI::HiDpi::GetDpiForMonitor(mon,windows::Win32::UI::HiDpi::MDT_EFFECTIVE_DPI,&mut dx,&mut dy);
 let work=mi.rcWork;let scale=(dx as f32/96.).min((work.right-work.left-32).max(1)as f32/HW).min((work.bottom-work.top-80).max(1)as f32/card_height.max(1.));
 let w=(HW*scale).round()as i32;let h=(card_height*scale).round()as i32;let gap=(8.*scale)as i32;
 let x=(a.x-w/2).clamp(work.left+gap,(work.right-w-gap).max(work.left+gap));
 let mut bar=target.slot;if let Ok(tb)=FindWindowW(w!("Shell_TrayWnd"),None){let mut tr=RECT::default();if GetWindowRect(tb,&mut tr).is_ok()&&a.x>=tr.left&&a.x<tr.right&&a.y>=tr.top&&a.y<tr.bottom{bar=tr;}}
 let y=if bar.top-h-gap>=work.top{bar.top-h-gap}else{bar.bottom+gap};let y=y.clamp(work.top,(work.bottom-h).max(work.top));
 let slide=(10.*scale)as i32*if y<bar.top{1}else{-1};Some((POINT{x,y},scale,slide))
}}
fn present_hover(h:HWND,force:bool){if h.0.is_null(){return;}STATE.with(|s|{
 let mut s=s.borrow_mut();let Some(target)=s.target else{return;};
 let mut hover_settings=s.data.settings;if !hover_settings.unified_hover{hover_settings.hover_providers=[target.index==0,target.index==1];}
 let unified=hover_settings.unified_hover||hover_settings.provider_widget;
 let logical_height=if unified{win_card::unified_height(&s.providers,&s.provider_points,hover_settings)}else{HH};
 if logical_height<=0.{s.content=None;s.dirty=false;unsafe{let _=ShowWindow(h,SW_HIDE);}return;}
 let Some((mut pos,scale,slide))=placement(target,logical_height)else{return;};if std::env::var_os("QUOTAHUB_PREVIEW_OFFSCREEN").is_some(){pos.x=-32000;pos.y=-32000;}let expected_w=(HW*scale).round()as i32;let expected_h=(logical_height*scale).round()as i32;let light=crate::win_icons::taskbar_is_light();let minute=now()/60;
 if s.rendered_light!=Some(light)||s.rendered_minute!=minute{s.content=None;s.dirty=true;s.rendered_light=Some(light);s.rendered_minute=minute;}
 if !force&&!s.dirty&&s.fade_started.is_none()&&s.fade_out.is_none()&&s.cross.is_none()&&s.content.as_ref().is_some_and(|c|c.w==expected_w&&c.h==expected_h){return;}
 if s.content.as_ref().is_none_or(|c|c.w!=expected_w||c.h!=expected_h){
  if unified {
   let State{data,providers,provider_points,hover_fonts,content,..}=&mut *s;
   let mut settings=data.settings;
   if !settings.unified_hover {settings.hover_providers=[target.index==0,target.index==1];}
   *content=Some(win_card::unified(hover_fonts,scale,light,providers,provider_points,settings));
  } else {
  let State{data,hover_fonts,scrub,content,..}=&mut *s;let v=data.window(target.index);let reset=v.and_then(|v|v.reset_at_unix);let countdown=if reset.is_some_and(|r|r<=now()){"Reset due · awaiting refresh".into()}else if reset.is_some(){format!("{} {}",tr("Resets in"),remain(reset))}else{"Reset time unavailable".into()};
  *content=Some(win_card::content(hover_fonts,scale,light,target.index,v,&countdown,&data.points,*scrub,data.settings.threshold_for(target.index),data.settings.green_indicator,data.settings.red_indicator,!data.stale&&data.status=="Connected",data.settings.hover_graphs));
  }
 }
 let Some(content)=s.content.clone()else{return;};let (mut t,mut showing,mut initial)=(1.,true,255u8);let mut old=None;let mut bounds=None;
 if let Some((_,at))=s.cross{t=(at.elapsed().as_secs_f32()*1000./motion::CROSS_MS as f32).min(1.);let e=motion::cross_ease(t);old=s.old_content.clone().filter(|o|o.w==content.w&&o.h==content.h);if let (Some(from),Some(_))=(s.cross_from,old.as_ref()){bounds=Some((from,pos));pos.x=from.x+((pos.x-from.x)as f32*e).round()as i32;pos.y=from.y+((pos.y-from.y)as f32*e).round()as i32;}else{t=1.;}if t>=1.{s.cross=None;s.old_content=None;s.cross_from=None;old=None;bounds=None;}}
 else if let Some(at)=s.fade_out{t=(at.elapsed().as_secs_f32()*1000./motion::HIDE_MS as f32).min(1.);showing=false;initial=s.fade_alpha;}
 else if let Some(at)=s.fade_started{t=(at.elapsed().as_secs_f32()*1000./motion::SHOW_MS as f32).min(1.);initial=s.fade_alpha;pos.y+=(slide as f32*(1.-motion::show_ease(t))).round()as i32;if t>=1.{s.fade_started=None;}}
 let alpha=s.compositor.frame(h,pos,content,old,bounds,scale,light,t,showing,initial);s.alpha=alpha;s.drawn=Some(pos);s.dirty=false;
 });}
pub fn hide_hover(owner:HWND){let h=STATE.with(|s|{let mut s=s.borrow_mut();s.target=None;s.outside=None;s.fade_started=None;s.fade_out=None;s.scrub=None;s.cross=None;s.content=None;s.old_content=None;s.cross_from=None;s.drawn=None;s.alpha=0;s.fade_alpha=0;s.timer_ms=0;s.rendered_light=None;s.hover});unsafe{let _=KillTimer(Some(owner),HOVER_TIMER);if !h.0.is_null(){let _=DestroyWindow(h);}}}
/// Native XAML pointer-leave maps directly to BatteryHub hide_tip -> hide_card.
/// Do not wait for the legacy 300ms strip-to-card grace on a native leave.
#[cfg(feature="experimental-xaml")]
pub fn hover_leave(owner:HWND){
 if !STATE.with(|s|animate(s.borrow().data.settings.animations)){hide_hover(owner);return;}
 let has_card=STATE.with(|s|{let mut s=s.borrow_mut();if s.hover.0.is_null(){return false;}if s.fade_out.is_none(){s.fade_out=Some(Instant::now());s.fade_alpha=s.alpha;s.fade_started=None;s.cross=None;s.old_content=None;s.cross_from=None;s.scrub=None;s.dirty=true;}true});
 if has_card{hover_timer(owner,motion::FRAME_MS);}else{hide_hover(owner);}
}
pub fn hover_tick(owner:HWND){
 let (target,h)=STATE.with(|s|{let s=s.borrow();(s.target,s.hover)});let Some(target)=target else{hide_hover(owner);return;};let p=cursor();let mut r=RECT::default();if !h.0.is_null(){unsafe{let _=GetWindowRect(h,&mut r);}}
 // Explicit native leave cannot be cancelled by stale slot geometry; only a new enter can reopen.
 let fading=STATE.with(|s|s.borrow().fade_out);if let Some(at)=fading{present_hover(h,true);if at.elapsed()>=Duration::from_millis(motion::HIDE_MS){hide_hover(owner);}return;}
 let over_slot=inside(p,target.slot)||std::env::var_os("QUOTAHUB_DESIGN_PREVIEW").is_some();let over_card=!h.0.is_null()&&inside(p,r)&&unsafe{WindowFromPoint(p)==h};
 if over_slot||over_card{
  STATE.with(|s|{let mut s=s.borrow_mut();s.outside=None;if s.fade_out.take().is_some(){s.fade_started=Some(Instant::now());s.fade_alpha=s.alpha;}if over_slot&&s.scrub.take().is_some(){s.content=None;s.dirty=true;}});
  if h.0.is_null()&&over_slot{if let Some(w)=make(owner,true,anchor(target)){STATE.with(|s|{let mut s=s.borrow_mut();s.hover=w;s.fade_started=animate(s.data.settings.animations).then(Instant::now);s.fade_alpha=0;s.dirty=true;});present_hover(w,true);unsafe{let _=ShowWindow(w,SW_SHOWNOACTIVATE);}}}
  else if !h.0.is_null(){present_hover(h,false);}
  let animating=STATE.with(|s|{let s=s.borrow();s.fade_started.is_some()||s.fade_out.is_some()||s.cross.is_some()});hover_timer(owner,if animating{motion::FRAME_MS}else{motion::IDLE_MS});
  return;
 }
 if h.0.is_null(){hide_hover(owner);return;}
 if !STATE.with(|s|animate(s.borrow().data.settings.animations)){hide_hover(owner);return;}
 STATE.with(|s|{let mut s=s.borrow_mut();if s.scrub.take().is_some(){s.content=None;s.dirty=true;}});
 let fade=STATE.with(|s|{let mut s=s.borrow_mut();let expired=s.outside.get_or_insert_with(Instant::now).elapsed()>=Duration::from_millis(motion::AWAY_MS);if expired{if s.fade_out.is_none(){s.fade_out=Some(Instant::now());s.fade_alpha=s.alpha;s.fade_started=None;s.cross=None;s.old_content=None;}s.fade_out}else{None}});
 if let Some(f)=fade{hover_timer(owner,motion::FRAME_MS);present_hover(h,true);if f.elapsed()>=Duration::from_millis(motion::HIDE_MS){hide_hover(owner);}}else{present_hover(h,false);hover_timer(owner,motion::IDLE_MS);}
}

// Dialog runs outside the State borrow because modal Win32 calls dispatch messages.
fn export_dialog(h: HWND) {
    use std::os::windows::ffi::OsStringExt;
    use windows::{core::{HSTRING,PWSTR},Win32::UI::Controls::Dialogs::*};
    if EXPORTING.with(|v|v.replace(true)){return;}
    struct Guard;
    impl Drop for Guard {fn drop(&mut self){EXPORTING.with(|v|v.set(false));}}
    let _guard=Guard;
    let at=now();
    let points=STATE.with(|s|std::sync::Arc::clone(&s.borrow().data.points));
    if !export::available(&points,at){return;}
    let mut filename=vec![0u16;32768];
    let suggested=format!("QuotaHub-history-{}.csv",chrono::Local::now().format("%Y-%m-%d-%H%M%S"));
    for (dst,ch) in filename.iter_mut().zip(suggested.encode_utf16()){*dst=ch;}
    let filter:Vec<u16>=format!("{} (*.csv)\0*.csv\0\0",tr("CSV files")).encode_utf16().collect();
    let title=HSTRING::from(tr("Export recorded history (both quotas)"));
    let mut ofn=OPENFILENAMEW{lStructSize:std::mem::size_of::<OPENFILENAMEW>() as u32,hwndOwner:h,
        lpstrFilter:PCWSTR(filter.as_ptr()),nFilterIndex:1,lpstrFile:PWSTR(filename.as_mut_ptr()),nMaxFile:filename.len() as u32,
        lpstrTitle:PCWSTR(title.as_ptr()),lpstrDefExt:w!("csv"),Flags:OFN_EXPLORER|OFN_OVERWRITEPROMPT|OFN_PATHMUSTEXIST|OFN_NOCHANGEDIR|OFN_NOREADONLYRETURN,..Default::default()};
    let message=|s:&str,flags:MESSAGEBOX_STYLE|unsafe{let _=MessageBoxW(Some(h),&HSTRING::from(tr(s)),w!("QuotaHub"),MB_OK|flags);};
    unsafe {
        if !GetSaveFileNameW(&mut ofn).as_bool(){if CommDlgExtendedError().0!=0{message("Could not open the save dialog.",MB_ICONWARNING);}return;}
    }
    let n=filename.iter().position(|c|*c==0).unwrap_or(filename.len());
    let path=std::path::PathBuf::from(std::ffi::OsString::from_wide(&filename[..n]));
    if !path.is_absolute()||!path.extension().and_then(|s|s.to_str()).is_some_and(|s|s.eq_ignore_ascii_case("csv")){
        message("Choose a file with the .csv extension.",MB_ICONWARNING);return;
    }
    // If the active account/history was replaced while choosing a path, do not export the old scope.
    let still_current=STATE.with(|s|{let s=s.borrow();s.data.points.starts_with(points.as_slice())});
    if !still_current{message("History changed. Please export again.",MB_ICONWARNING);return;}
    match std::fs::write(&path,export::history_csv(&points,at)){
        Ok(())=>message("History exported successfully.",MB_ICONINFORMATION),
        Err(_)=>message("Could not write the CSV file.",MB_ICONWARNING),
    }
}

#[cfg(test)] mod reset_countdown_tests {
 use super::remain_at;
 #[test] fn countdown_boundaries(){
  assert_eq!(remain_at(None,100),"Unavailable");
  assert_eq!(remain_at(Some(100),100),"Reset due");
  assert_eq!(remain_at(Some(99),100),"Reset due");
  assert_eq!(remain_at(Some(101),100),"0h 1m");
  assert_eq!(remain_at(Some(3700),100),"1h 0m");
 }
}
