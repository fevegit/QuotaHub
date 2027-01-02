//! Isolated, opt-in XAML publisher. Traditional notification icons remain the fallback.
use crate::{experimental_xaml::{Publisher, Rect}, win_card::{Canvas,Mask,mask,make_font}, win_icons as icons};
use quotahub::layout::{Layout,StripPose,IndividualPose,same_individual_slots,STRIP_SLIDE_MS};
use std::time::{Duration, Instant};
use windows::{core::w, Win32::{Foundation::{HWND, RECT}, Graphics::Gdi::*, UI::{HiDpi::GetDpiForWindow, WindowsAndMessaging::{FindWindowW,GetClientRect,SetTimer,KillTimer}}}};
pub const INPUT: u32 = 0x8000 + 0x45A;
pub const STRIP_TIMER: usize = 34;
#[derive(Clone,Copy,PartialEq,Eq)]
struct FrameKey { providers:Option<[[i32;2];2]>, modes:[u8;2], indicator:[bool;2], levels:[i32;2],green_indicator:bool,red_indicator:bool,light:bool,dpi:u32,height:i32,used:[bool;2],icons:[bool;2],thresholds:[i32;2],layout:Layout,hover:Option<usize> }
pub struct Bridge { publisher: Publisher, taskbar: HWND, pid:u32, last:Option<FrameKey>, rects:[Rect;2], width:i32, retry:Instant, enabled:bool, hover:Option<usize>, plan:Option<(FrameKey,Paint)>, shown:Option<SurfacePose>, flight:Option<(SurfacePose,Instant)> }
#[derive(Clone,Copy,PartialEq,Eq)]
enum SurfacePose { Grouped(StripPose), Individual(IndividualPose) }
impl SurfacePose {
    fn towards(self,target:Self,ink:[i32;2],elapsed:u64)->Self {
        match (self,target) {
            (Self::Grouped(a),Self::Grouped(b))=>Self::Grouped(a.towards(b,ink,elapsed)),
            (Self::Individual(a),Self::Individual(b))=>Self::Individual(a.towards(b,ink,elapsed)),
            _=>target,
        }
    }
}
fn scale(v:i32,dpi:u32)->i32 {((v as i64*dpi as i64+48)/96) as i32}
impl Bridge {
    pub fn new()->Self {Self{publisher:Publisher::default(),taskbar:HWND::default(),pid:0,last:None,rects:[Rect::default();2],width:0,retry:Instant::now(),enabled:std::env::args().any(|a|a=="--xaml-preview"),hover:None,plan:None,shown:None,flight:None}}
    pub fn animating(&self)->bool {
        self.flight.is_some()||self.plan.as_ref().is_some_and(|(k,p)|self.last==Some(*k)&&self.shown.is_some_and(|shown|shown!=p.pose(*k)))
    }
    fn cancel_motion(&mut self,owner:HWND){self.flight=None;unsafe{let _=KillTimer(Some(owner),STRIP_TIMER);}}
    pub fn hovered(&self)->Option<usize>{self.hover}
    pub fn set_hover(&mut self,item:Option<usize>)->bool {let item=item.filter(|i|*i<2);if self.hover==item{return false;}self.hover=item;true}
    pub fn target_rect(&self,item:usize,module_center:Option<i32>)->Option<RECT>{
        if item>=2||self.animating(){return None;}let slot=self.publisher.ready_slot()?;let key=self.last?;
        let (w,h)=(self.width,key.height);if w<=0||h<=0{return None;}let r=self.rects[item];
        if key.layout.individual {let cx=module_center?;let width=r.right-r.left;return Some(RECT{left:cx-width/2,right:cx-width/2+width,top:slot.top,bottom:slot.bottom});}
        let sw=slot.right-slot.left;let sh=slot.bottom-slot.top;
        Some(RECT{left:slot.left+sw*r.left/w,right:slot.left+sw*r.right/w,top:slot.top+sh*r.top/h,bottom:slot.top+sh*r.bottom/h})
    }
    pub fn ready(&mut self,owner:HWND,levels:[i32;2],light:bool,prefs:quotahub::settings::Settings,providers:Option<[[i32;2];2]>,indicator:[bool;2])->bool {
        let layout=prefs.layout; if !self.enabled{self.cancel_motion(owner);return false;}
        let Ok(taskbar)=(unsafe{FindWindowW(w!("Shell_TrayWnd"),None)})else{self.cancel_motion(owner);return false;};let mut pid=0;unsafe{windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(taskbar,Some(&mut pid));}if taskbar.0.is_null()||pid==0{self.cancel_motion(owner);return false;}
        if taskbar!=self.taskbar||pid!=self.pid {self.cancel_motion(owner);if Instant::now()<self.retry{return false;}self.retry=Instant::now()+Duration::from_secs(5);if !self.publisher.restart(owner,taskbar){return false;}self.publisher.set_requested(true);self.taskbar=taskbar;self.pid=pid;self.last=None;self.hover=None;self.plan=None;self.shown=None;}
        let dpi=unsafe{GetDpiForWindow(taskbar)}.clamp(96,480);
        // Match BatteryHub: derive strip height from the actual taskbar client rect.
        let mut client=RECT::default();let measured=if unsafe{GetClientRect(taskbar,&mut client)}.is_ok(){client.bottom-client.top}else{0};
        let height=quotahub::layout::taskbar_surface_height(measured,dpi);
        let key=FrameKey{providers,modes:prefs.widget_modes,indicator,levels,green_indicator:prefs.green_indicator,red_indicator:prefs.red_indicator,light,dpi,height,used:[prefs.used_for(0),prefs.used_for(1)],icons:[prefs.icons_for(0),prefs.icons_for(1)],thresholds:[prefs.threshold_for(0),prefs.threshold_for(1)],layout,hover:self.hover};
        let allowed=crate::win_panel::animate(prefs.animations);
        let changed=self.plan.as_ref().is_none_or(|(k,_)|*k!=key);
        if changed {
            let paint=prepare(key);
            let target=paint.pose(key);
            let same_group=self.last.is_some_and(|old| !old.layout.individual&&!old.layout.stacked()&&!layout.individual&&!layout.stacked()
                &&old.dpi==dpi&&old.height==height&&old.light==light&&old.layout.group_anchor==layout.group_anchor
                &&old.hover.is_none()&&key.hover.is_none());
            let same_modules=self.last.is_some_and(|old| same_individual_slots(old.layout,layout)
                &&old.dpi==dpi&&old.height==height&&old.light==light
                &&old.hover.is_none()&&key.hover.is_none());
            self.flight=if allowed&&(same_group||same_modules)&&self.publisher.ready_slot().is_some(){self.shown.filter(|p|*p!=target).map(|p|(p,Instant::now()))}else{None};
            self.plan=Some((key,paint));
        }
        if !allowed {self.flight=None;}
        let Some((_,paint))=self.plan.as_ref() else {return false;};
        let target=paint.pose(key);
        let pose=self.flight.map_or(target,|(from,at)|from.towards(target,paint.identity_ink(key),at.elapsed().as_millis().min(u64::MAX as u128) as u64));
        if self.last!=Some(key)||self.shown!=Some(pose) {
            let (pixels,width,height,rects)=render(key,paint,pose);
            let order=layout.order();let ids=order.map(|i|i as u64+1);let anchors=order.map(|i|layout.anchors[i]);
        if self.publisher.publish(&pixels,width,height,dpi,&rects,&ids,&anchors,layout.individual,light,key.hover.is_some(),!layout.unlocked,if layout.central_position {layout.app_gap}else{layout.group_anchor},layout.central_position){self.last=Some(key);self.rects=rects;self.width=width as i32;self.shown=Some(pose);}
        }
        if self.flight.is_some_and(|(_,at)|at.elapsed()>=Duration::from_millis(STRIP_SLIDE_MS)){self.flight=None;}
        let ready=self.publisher.ready_slot().is_some();
        if ready&&self.flight.is_some(){unsafe{SetTimer(Some(owner),STRIP_TIMER,15,None);}}else{
            let was_flying=self.flight.is_some();
            self.cancel_motion(owner);
            if was_flying&&layout.individual&&self.shown.is_some_and(|p|p!=target){
                // Finish at final size promptly if the native resize temporarily
                // loses its verified slot. Do not keep animating an unready host.
                unsafe{SetTimer(Some(owner),STRIP_TIMER,15,None);}
            }
        }
        ready
    }
}
struct Paint { masks:[(Mask,Mask);2], ink:[i32;2], width:i32, rects:[Rect;2], origins:[i32;2], plates:[(i32,i32);2] }
impl Paint {
    fn pose(&self,k:FrameKey)->SurfacePose {
        let order=k.layout.order();
        if k.layout.individual {
            SurfacePose::Individual(IndividualPose::from_order(
                self.rects.map(|r|r.right-r.left),
                std::array::from_fn(|i|self.origins[i]-self.rects[i].left),order))
        }else{SurfacePose::Grouped(StripPose::from_order(self.width,self.origins,order))}
    }
    fn identity_ink(&self,k:FrameKey)->[i32;2] {let order=k.layout.order();let mut out=[0;2];for slot in 0..2{out[order[slot]]=self.ink[slot];}out}
}
/// BatteryHub's taskbar strip uses 5 DIP between each provider mark and value.
fn mark_gap(_:FrameKey)->i32{5}
fn prepare(k:FrameKey)->Paint{
    let height=k.height;let s=|v|scale(v,k.dpi);let order=k.layout.order();let stacked=k.layout.stacked();
    let font=make_font(s(if stacked{12}else{13}),400,"Segoe UI Variable Text","Segoe UI",s(12));
    let symbol=make_font(s(if stacked{13}else{16}),400,"Segoe Fluent Icons","Segoe MDL2 Assets",0);
    let masks=order.map(|i|{
      if let Some(values)=k.providers {
        let v=values[i];
        if v==[-2;2] {return (Mask::empty(),Mask::empty());}
        let fmt=|n:i32| if n<0 {"-".to_owned()} else {format!("{n}%")};
        let value=match k.modes[i] {0=>fmt(v[0]),1=>fmt(v[1]),2=>fmt(v.into_iter().filter(|n|*n>=0).min().unwrap_or(-1)),_=>format!("{}/{}",fmt(v[0]),fmt(v[1]))};
        let value=if k.indicator[i] {format!("{value} *")} else {value};
        let mark=if stacked{crate::win_card::logo_mask_tight(i,s(14))}else{crate::win_card::logo_mask(i,s(16))};
        return (mark,crate::win_card::tabular_mask(&value,font,k.light));
      }
      let label=if k.icons[i]{quotahub::motion::QUOTA_ICONS[i]}else if i==0{"5h"}else{"7d"};
      let level=k.levels[i];let value=if level<0{"–".to_owned()}else{format!("{}%",if k.used[i]{100-level}else{level})};
      (mask(label,if k.icons[i]{symbol}else{font},k.light),crate::win_card::tabular_mask(&value,font,k.light))
    });
    unsafe{let _=DeleteObject(HGDIOBJ(font.0));let _=DeleteObject(HGDIOBJ(symbol.0));}
    let gap=s(mark_gap(k));let ink=masks.each_ref().map(|(a,b)|a.w+gap+b.w);
    let geo=quotahub::layout::strip_geometry(ink,s(8),s(8));
    let (width,rects,origins)=if stacked{
       let w=ink[0].max(ink[1])+2*s(8);let split=height/2;
       (w,[Rect{left:0,top:0,right:w,bottom:split},Rect{left:0,top:split,right:w,bottom:height}],[(w-ink[0])/2,(w-ink[1])/2])
    }else{(geo.width,geo.hits.map(|(left,right)|Rect{left,top:0,right,bottom:height}),geo.ink_x)};
    Paint{masks,ink,width,rects,origins,plates:geo.plates}
}
fn render(k:FrameKey,p:&Paint,pose:SurfacePose)->(Vec<u32>,u32,u32,[Rect;2]){
    let height=k.height;let s=|v|scale(v,k.dpi);let order=k.layout.order();let gap=s(mark_gap(k));
    let (pose,module_split)=match pose {
        SurfacePose::Grouped(p)=>(p,None),
        SurfacePose::Individual(p)=>{let (atlas,split)=p.atlas(order);(atlas,Some(split))},
    };
    let width=pose.width;
    let fg=if k.light{icons::rgb(0,0,0)}else{icons::rgb(255,255,255)};
    let dim=if k.light{icons::rgb(96,96,96)}else{icons::rgb(170,170,170)};
    let mut rects=p.rects;
    // During grouped slides hit regions stay ordered and bounded by the surface.
    // The owner suppresses per-counter activation while the pixels are moving.
    if let Some(split)=module_split {
        // Exact crop boundaries, even when the total atlas width is unchanged.
        rects[0].right=split;rects[1].left=split;rects[1].right=width;
    }else if width!=p.width {let split=(p.rects[0].right*width/p.width).clamp(1,width-1);rects[0].right=split;rects[1].left=split;rects[1].right=width;}
    let mut cv=Canvas{w:width,h:height,px:vec![0x0100_0000;(width*height)as usize]};
    for (slot,r) in rects.iter().enumerate(){let i=order[slot];let level=k.levels[i];let (a,b)=&p.masks[slot];let x=pose.x[i];
      let y=|h:i32|r.top+(r.bottom-r.top-h)/2;
      let values=k.providers.map(|providers|providers[i]).unwrap_or([level;2]);
      let color=crate::win_card::widget_value_color(values,k.modes[i],k.light,k.thresholds,k.green_indicator,k.red_indicator);
      cv.draw(a,x,y(a.h),if k.icons[i]{fg}else{dim},255);cv.draw(b,x+a.w+gap,y(b.h),color,255);
    }
    // Same composition order as BatteryHub::hover_pixels: content over a separate plate.
    if let Some(item)=k.hover{let (c,a)=if k.light{(icons::rgb(0,0,0),14)}else{(icons::rgb(255,255,255),21)};
      let mut plate=Canvas{w:width,h:height,px:vec![0;(width*height)as usize]};
      if k.layout.individual{if let Some(&(l,r))=p.plates.get(item){plate.round_rect_region(l,r,s(4),s(4),c,a);}}
      else{plate.round_rect_region(0,width,s(4),s(4),c,a);}
      for (c,p) in cv.px.iter_mut().zip(plate.px){let src=*c;let inv=255-(src>>24);let ch=|sh:u32|(((src>>sh)&255)+((p>>sh)&255)*inv/255).min(255);*c=ch(24)<<24|ch(16)<<16|ch(8)<<8|ch(0);}
    }
    (cv.px,width as u32,height as u32,rects)
}

/// Render the exact taskbar widget pipeline for a Settings preview.
pub(crate) fn preview_frame(settings:quotahub::settings::Settings,values:[[i32;2];2],levels:[i32;2],indicator:[bool;2],light:bool,dpi:u32)->(Vec<u32>,i32,i32){
 let dpi=dpi.clamp(96,480);
 let key=FrameKey{providers:Some(values),modes:settings.widget_modes,indicator,levels,green_indicator:settings.green_indicator,red_indicator:settings.red_indicator,light,dpi,height:scale(40,dpi),used:[settings.used_for(0),settings.used_for(1)],icons:[settings.icons_for(0),settings.icons_for(1)],thresholds:[settings.threshold_for(0),settings.threshold_for(1)],layout:settings.layout,hover:None};
 let paint=prepare(key);let (pixels,width,height,_)=render(key,&paint,paint.pose(key));
 (pixels,width as i32,height as i32)
}

#[cfg(test)] mod widget_tests {
 use super::*;
 #[test] fn settings_preview_uses_the_native_surface_renderer(){
  let settings=quotahub::settings::Settings{provider_widget:true,widget_visible:[true;2],widget_modes:[3,3],..Default::default()};
  for layout in [quotahub::layout::Layout::default(),quotahub::layout::Layout{vertical:true,..Default::default()},quotahub::layout::Layout{individual:true,..Default::default()}]{
   let settings=quotahub::settings::Settings{layout,..settings};let (pixels,width,height)=preview_frame(settings,[[75,52],[31,84]],[52,31],[false;2],false,96);
   assert_eq!(height,40);assert!(width>0);assert_eq!(pixels.len(),(width*height)as usize);assert!(pixels.iter().any(|pixel|pixel>>24>1));
  }
 }
 #[test] fn native_widget_preview_covers_modes_and_dpi_scales(){
  for dpi in [96,120,144,192] {for (mode,vertical) in [(0,false),(3,false),(3,true)] {
   let settings=quotahub::settings::Settings{provider_widget:true,widget_modes:[mode;2],layout:Layout{vertical,..Layout::default()},green_indicator:false,red_indicator:true,..Default::default()};
   let (pixels,width,height)=preview_frame(settings,[[8,75],[35,92]],[8,35],[false;2],false,dpi);
   assert_eq!(height,scale(40,dpi));assert!(width>0);assert_eq!(pixels.len(),(width*height)as usize);assert!(pixels.iter().any(|pixel|pixel>>24>1));
  }}
 }
 #[test] fn taskbar_mark_gap_matches_batteryhub_strip(){
  let k=FrameKey{providers:None,modes:[0;2],indicator:[false;2],levels:[-1;2],green_indicator:true,red_indicator:true,light:false,dpi:96,height:40,used:[false;2],icons:[true;2],thresholds:[10;2],layout:Layout::default(),hover:None};
  assert_eq!(mark_gap(k),5);
  let g=quotahub::layout::strip_geometry([40,40],8,8);assert_eq!(g.ink_x[1]-g.ink_x[0]-40,8);
  assert_eq!(crate::win_card::logo_mask_tight(1,14).w,14);
 }
 #[test] fn provider_percentages_use_tabular_digit_cells(){
  let font=make_font(13,400,"Segoe UI Variable Text","Segoe UI",12);
  let widths=["8","88","100","-"].map(|text|crate::win_card::tabular_mask(text,font,false).w);
  assert!(widths.iter().all(|w|*w==widths[0]));
  let percents=["8%","88%","100%"].map(|text|crate::win_card::tabular_mask(text,font,false).w);
  assert!(percents.iter().all(|w|*w==percents[0]));
  unsafe{let _=windows::Win32::Graphics::Gdi::DeleteObject(windows::Win32::Graphics::Gdi::HGDIOBJ(font.0));}
 }
 #[test] fn render_provider_modes(){
  let dir=std::env::var_os("QUOTAHUB_RENDER_DIR").map(std::path::PathBuf::from);
  if let Some(d)=&dir {std::fs::create_dir_all(d).unwrap();}
  for mode in 0..4 {for light in [false,true] {
   let k=FrameKey{providers:Some([[43,78],[65,24]]),modes:[mode;2],indicator:[true,false],
    levels:[43,65],green_indicator:true,red_indicator:true,light,dpi:96,height:40,used:[false;2],icons:[true;2],thresholds:[10;2],layout:Layout::default(),hover:None};
   let p=prepare(k);let (pixels,w,h,_)=render(k,&p,p.pose(k));
   assert_eq!(pixels.len(),(w*h) as usize);assert!(w>0);
   if let Some(d)=&dir {
    let mut bytes=Vec::new();bytes.extend(w.to_le_bytes());bytes.extend(h.to_le_bytes());
    for pixel in pixels {bytes.extend(pixel.to_le_bytes());}
    std::fs::write(d.join(format!("mode-{mode}-{}.raw",if light{"light"}else{"dark"})),bytes).unwrap();
   }
  }}
 }
}
