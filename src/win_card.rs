//! BatteryHub's original premultiplied Canvas, ClearType masks and layered surface.
//! Adapted quota content; original rendering primitives retained under GPL-3.0-or-later.
#![allow(dead_code)]
use std::{ffi::c_void,rc::Rc};
use windows::Win32::{Foundation::{COLORREF,HWND,POINT,SIZE},Graphics::Gdi::*,UI::WindowsAndMessaging::*};
use crate::{ui::{split,rgb},cardfx::{CardContent,CardBg,Layer,BlurScratch,compose_card}};
use quotahub::{history::Point,model::Window,i18n::{current,tr,Language}};
pub const WIDTH:f32=quotahub::motion::CARD_WIDTH;
pub const HEIGHT:f32=quotahub::motion::CARD_HEIGHT;
/// Premultiplied BGRA canvas.
pub(crate) struct Canvas {
    pub(crate) w: i32,
    pub(crate) h: i32,
    pub(crate) px: Vec<u32>,
}

impl Canvas {
    /// Filled rounded rectangle [x0, x1) x [y0, y1).
    #[allow(clippy::too_many_arguments)]
    fn fill_rrect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, radius: i32, c: COLORREF, a: u32) {
        let r = radius.max(0).min((x1 - x0) / 2).min((y1 - y0) / 2);
        for y in y0..y1 {
            for x in x0..x1 {
                let dx = if x < x0 + r {
                    x0 + r - x
                } else if x >= x1 - r {
                    x - (x1 - r - 1)
                } else {
                    0
                };
                let dy = if y < y0 + r {
                    y0 + r - y
                } else if y >= y1 - r {
                    y - (y1 - r - 1)
                } else {
                    0
                };
                if dx * dx + dy * dy <= r * r {
                    self.blend(x, y, c, a);
                }
            }
        }
    }

    /// Filled circle.
    fn disc(&mut self, cx: i32, cy: i32, r: i32, c: COLORREF) {
        let r = r.max(1);
        for y in cy - r..=cy + r {
            for x in cx - r..=cx + r {
                if (x - cx) * (x - cx) + (y - cy) * (y - cy) <= r * r {
                    self.blend(x, y, c, 255);
                }
            }
        }
    }

    /// Straight line of thickness `t` (horizontal and vertical lines are what the chart needs).
    fn line(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, t: i32, c: COLORREF) {
        let steps = (x1 - x0).abs().max((y1 - y0).abs()).max(1);
        let half = (t / 2).max(0);
        for i in 0..=steps {
            let x = x0 + (x1 - x0) * i / steps;
            let y = y0 + (y1 - y0) * i / steps;
            for oy in -half..t - half {
                for ox in -half..t - half {
                    self.blend(x + ox, y + oy, c, 255);
                }
            }
        }
    }

    /// Dashed straight line (the card's forecast): dashes and gaps of `dash` px along it.
    #[allow(clippy::too_many_arguments)]
    fn dashed(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, t: i32, c: COLORREF, dash: i32) {
        let steps = (x1 - x0).abs().max((y1 - y0).abs()).max(1);
        let dash = dash.max(2);
        let half = (t / 2).max(0);
        for i in 0..=steps {
            if (i / dash) % 2 == 1 {
                continue;
            }
            let x = x0 + (x1 - x0) * i / steps;
            let y = y0 + (y1 - y0) * i / steps;
            for oy in -half..t - half {
                for ox in -half..t - half {
                    self.blend(x + ox, y + oy, c, 255);
                }
            }
        }
    }

    /// Text mask at (x, y).
    pub(crate) fn draw(&mut self, m: &Mask, x: i32, y: i32, c: COLORREF, alpha: u32) {
        for yy in 0..m.h {
            for xx in 0..m.w {
                let a = m.a[(yy * m.w + xx) as usize] as u32 * alpha / 255;
                self.blend(x + xx, y + yy, c, a);
            }
        }
    }

    /// Fills the canvas with a rounded rectangle, `inset` from the top and bottom edge.
    fn round_rect(&mut self, inset: i32, radius: i32, c: COLORREF, a: u32) {
        self.round_rect_region(0, self.w, inset, radius, c, a);
    }

    /// Fills one horizontally clipped rounded plate without changing the canvas dimensions.
    pub(crate) fn round_rect_region(&mut self, left: i32, right: i32, inset: i32, radius: i32, c: COLORREF, a: u32) {
        let (h, r) = (self.h, radius.max(1));
        let left = left.clamp(0, self.w);
        let right = right.clamp(left, self.w);
        for y in inset..h - inset {
            for x in left..right {
                let local_x = x - left;
                let width = right - left;
                let dx = if local_x < r {
                    r - local_x
                } else if local_x >= width - r {
                    local_x - (width - r - 1)
                } else {
                    0
                };
                let dy = if y < inset + r {
                    inset + r - y
                } else if y >= h - inset - r {
                    y - (h - inset - r - 1)
                } else {
                    0
                };
                if dx * dx + dy * dy <= r * r {
                    self.blend(x, y, c, a);
                }
            }
        }
    }

    fn blend(&mut self, x: i32, y: i32, c: COLORREF, a: u32) {
        if x < 0 || y < 0 || x >= self.w || y >= self.h || a == 0 {
            return;
        }
        let (r, g, b) = split(c);
        let d = &mut self.px[(y * self.w + x) as usize];
        let inv = 255 - a;
        let ch = |src: u8, shift: u32| ((src as u32 * a + ((*d >> shift) & 0xFF) * inv) / 255) & 0xFF;
        let na = (a + ((*d >> 24) & 0xFF) * inv / 255).min(255);
        *d = na << 24 | ch(r, 16) << 16 | ch(g, 8) << 8 | ch(b, 0);
    }
}

/// Ink coverage of `text`, cropped to the drawn pixels. Same technique as the original widget:
impl Mask { pub(crate) fn empty()->Self {Self{w:0,h:0,a:Vec::new()}} }
pub(crate) fn logo_mask(i:usize, size:i32)->Mask {
    const OPENAI:&[u8]=include_bytes!("../res/reset-openai-mask.raw");
    const CLAUDE:&[u8]=include_bytes!("../res/reset-claude-mask.raw");
    const SOURCE:i32=48;
    let src=if i==0 {OPENAI} else {CLAUDE};
    let size=size.max(1);
    let mut bounds=(SOURCE,SOURCE,-1i32,-1i32);
    for y in 0..SOURCE {for x in 0..SOURCE {if src[(y*SOURCE+x)as usize]>8{bounds.0=bounds.0.min(x);bounds.1=bounds.1.min(y);bounds.2=bounds.2.max(x);bounds.3=bounds.3.max(y);}}}
    if bounds.2<bounds.0||bounds.3<bounds.1{return Mask::empty();}
    let inset=(size/12).max(0);let inner=(size-2*inset).max(1);
    let sw=bounds.2-bounds.0+1;let sh=bounds.3-bounds.1+1;
    let mut a=Vec::with_capacity((size*size) as usize);
    // Crop transparent padding from the official package marks and sample the
    // 48px source with bilinear coverage so small UI logos stay recognizable.
    for y in 0..size {for x in 0..size {
        if x<inset||y<inset||x>=inset+inner||y>=inset+inner{a.push(0);continue;}
        let fx=(bounds.0 as f32+((x-inset)as f32+0.5)*sw as f32/inner as f32-0.5).clamp(bounds.0 as f32,bounds.2 as f32);
        let fy=(bounds.1 as f32+((y-inset)as f32+0.5)*sh as f32/inner as f32-0.5).clamp(bounds.1 as f32,bounds.3 as f32);
        let x0=fx.floor()as i32;let y0=fy.floor()as i32;let x1=(x0+1).min(bounds.2);let y1=(y0+1).min(bounds.3);let tx=fx-x0 as f32;let ty=fy-y0 as f32;
        let at=|xx:i32,yy:i32|src[(yy*SOURCE+xx)as usize]as f32;
        let top=at(x0,y0)*(1.-tx)+at(x1,y0)*tx;let bottom=at(x0,y1)*(1.-tx)+at(x1,y1)*tx;
        a.push(((top*(1.-ty)+bottom*ty).round().clamp(0.,255.)as u8).saturating_mul(2));
    }}
    Mask{w:size,h:size,a}
}
pub(crate) fn draw_logo(buffer:&mut crate::gui::Buffer,i:usize,x:i32,y:i32,size:i32,color:COLORREF){
 let mark=logo_mask(i,size);
 buffer.mask(x,y,mark.w,&mark.a,color);
}

/// ClearType text, white on black (black on white for a light taskbar), coverage = RGB average.
pub(crate) struct Mask {
    pub(crate) w: i32,
    pub(crate) h: i32,
    a: Vec<u8>,
}

pub(crate) fn mask(text: &str, font: HFONT, dark_on_light: bool) -> Mask {
    unsafe {
        let dc = CreateCompatibleDC(None);
        let old_f = SelectObject(dc, HGDIOBJ(font.0));
        let wtext: Vec<u16> = text.encode_utf16().collect();
        let mut sz = SIZE::default();
        let _ = GetTextExtentPoint32W(dc, &wtext, &mut sz);
        let (w, h) = (sz.cx + 8, sz.cy + 8);
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut c_void = std::ptr::null_mut();
        let mut out = Mask { w: 0, h: 0, a: Vec::new() };
        if let Ok(bmp) = CreateDIBSection(Some(dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0) {
            let old_b = SelectObject(dc, HGDIOBJ(bmp.0));
            let px = std::slice::from_raw_parts_mut(bits as *mut u32, (w * h) as usize);
            px.fill(if dark_on_light { 0xFFFF_FFFF } else { 0 });
            SetBkMode(dc, TRANSPARENT);
            SetTextColor(dc, if dark_on_light { rgb(0, 0, 0) } else { rgb(255, 255, 255) });
            let _ = TextOutW(dc, 4, 4, &wtext);
            let _ = GdiFlush();
            let cover = |v: u32| -> u8 {
                let c = ((v & 0xFF) + ((v >> 8) & 0xFF) + ((v >> 16) & 0xFF)) / 3;
                (if dark_on_light { 255 - c } else { c }) as u8
            };
            let (mut x0, mut y0, mut x1, mut y1) = (w, h, -1, -1);
            for y in 0..h {
                for x in 0..w {
                    if cover(px[(y * w + x) as usize]) != 0 {
                        x0 = x0.min(x);
                        x1 = x1.max(x);
                        y0 = y0.min(y);
                        y1 = y1.max(y);
                    }
                }
            }
            if x1 >= 0 {
                out.w = x1 - x0 + 1;
                out.h = y1 - y0 + 1;
                out.a = Vec::with_capacity((out.w * out.h) as usize);
                for y in 0..out.h {
                    for x in 0..out.w {
                        out.a.push(cover(px[((y0 + y) * w + x0 + x) as usize]));
                    }
                }
            }
            SelectObject(dc, old_b);
            let _ = DeleteObject(HGDIOBJ(bmp.0));
        }
        SelectObject(dc, old_f);
        let _ = DeleteDC(dc);
        out
    }
}

/// Creates a ClearType font, falling back when the preferred face is not installed (GDI would
/// otherwise silently substitute another face).
pub(crate) fn make_font(px: i32, weight: i32, face: &str, fallback: &str, fallback_px: i32) -> HFONT {
    for (f, size) in [(face, px), (fallback, if fallback_px > 0 { fallback_px } else { px })] {
        unsafe {
            let h = CreateFontW(
                -size,
                0,
                0,
                0,
                weight,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                CLEARTYPE_QUALITY,
                0,
                &windows::core::HSTRING::from(f),
            );
            if f == fallback {
                return h;
            }
            let dc = CreateCompatibleDC(None);
            let o = SelectObject(dc, HGDIOBJ(h.0));
            let mut got = [0u16; 64];
            GetTextFaceW(dc, Some(&mut got));
            SelectObject(dc, o);
            let _ = DeleteDC(dc);
            if crate::util::from_wide(&got).eq_ignore_ascii_case(f) {
                return h;
            }
            let _ = DeleteObject(HGDIOBJ(h.0));
        }
    }
    unreachable!()
}

pub struct Surface {
    dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u32,
    w: i32,
    h: i32,
}

impl Surface {
    pub fn new(w: i32, h: i32) -> Option<Self> {
        unsafe {
            let dc = CreateCompatibleDC(None);
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits: *mut c_void = std::ptr::null_mut();
            match CreateDIBSection(Some(dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0) {
                Ok(bmp) if !bits.is_null() => {
                    let old = SelectObject(dc, HGDIOBJ(bmp.0));
                    Some(Surface { dc, bmp, old, bits: bits.cast(), w, h })
                }
                _ => {
                    let _ = DeleteDC(dc);
                    None
                }
            }
        }
    }

    pub fn pixels(&mut self) -> &mut [u32] {
        unsafe { std::slice::from_raw_parts_mut(self.bits, (self.w * self.h) as usize) }
    }

    /// Shows the top-left `size` of the bitmap at `pt` (screen coordinates) with opacity `alpha`.
    pub fn present(&self, hwnd: HWND, pt: POINT, size: SIZE, alpha: u8) {
        unsafe {
            let _ = GdiFlush();
            let src = POINT::default();
            let bf = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: alpha, AlphaFormat: AC_SRC_ALPHA as u8 };
            let _ = UpdateLayeredWindow(hwnd, None, Some(&pt), Some(&size), Some(self.dc), Some(&src), COLORREF(0), Some(&bf), ULW_ALPHA);
        }
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(HGDIOBJ(self.bmp.0));
            let _ = DeleteDC(self.dc);
        }
    }
}


#[derive(Default)]
pub struct CardFonts { dpi:i32, icon:HFONT,name:HFONT,big:HFONT,small:HFONT }
impl CardFonts {
    fn ensure(&mut self, s:f32) {
        let dpi=(s*96.).round() as i32;
        if self.dpi==dpi{return;} self.clear(); self.dpi=dpi;
        let px=|v:f32|(v*s).round()as i32;
        self.icon=make_font(px(16.),400,"Segoe Fluent Icons","Segoe MDL2 Assets",0);
        self.name=make_font(px(15.),600,"Segoe UI Variable Text","Segoe UI",0);
        self.big=make_font(px(30.),600,"Segoe UI Variable Display","Segoe UI",0);
        self.small=make_font(px(12.),400,"Segoe UI Variable Text","Segoe UI",0);
    }
    fn clear(&mut self){unsafe{for f in [self.icon,self.name,self.big,self.small]{if !f.0.is_null(){let _=DeleteObject(HGDIOBJ(f.0));}}}self.icon=HFONT::default();self.name=HFONT::default();self.big=HFONT::default();self.small=HFONT::default();self.dpi=0;}
}
impl Drop for CardFonts{fn drop(&mut self){self.clear();}}
pub fn colors(light:bool)->(COLORREF,COLORREF){if light{(rgb(249,249,249),rgb(214,214,214))}else{(rgb(44,44,44),rgb(70,70,70))}}
fn local(t:i64,fmt:&str)->String{use chrono::{Local,TimeZone};Local.timestamp_opt(t,0).single().map(|v|v.format(fmt).to_string()).unwrap_or_else(||"Unavailable".into())}
fn low(light:bool)->COLORREF{if light{rgb(196,30,40)}else{rgb(255,90,90)}}
fn level_color(v:i32,light:bool,threshold:i32)->COLORREF{if v<=threshold{low(light)}else if light{rgb(16,124,16)}else{rgb(108,203,95)}}
// Same padding, row offsets, chart lane height, label margins, fonts and color values as render_card.
// A quota has a known reset timestamp; chart guides never create measured history.
pub fn content(f:&mut CardFonts,s:f32,light:bool,i:usize,wnd:Option<&Window>,countdown:&str,points:&[Point],scrub:Option<i32>,threshold:i32,forecast_allowed:bool)->Rc<CardContent>{
 f.ensure(s);let px=|v:f32|(v*s).round()as i32;let w=px(WIDTH);let h=px(HEIGHT);let pad=px(16.);let x1=w-pad;
 let fg=if light{rgb(0,0,0)}else{rgb(255,255,255)};let dim=if light{rgb(96,96,96)}else{rgb(170,170,170)};let track=if light{rgb(214,214,214)}else{rgb(80,80,80)};let grid=if light{rgb(200,200,200)}else{rgb(84,84,84)};
 let mut cv=Canvas{w,h,px:vec![0;(w*h)as usize]};let mut y=pad;
 let label=if i==0{"5-hour limit"}else{"Weekly limit"};let glyph=quotahub::motion::QUOTA_ICONS[i];
 cv.draw(&mask(glyph,f.icon,light),pad,y+px(2.),fg,255);cv.draw(&mask(tr(label),f.name,light),pad+px(26.),y,fg,255);y+=px(34.);
 let text=wnd.map(|v|format!("{}%",v.remaining_percent)).unwrap_or_else(||"—".into());let color=wnd.map(|v|level_color(v.remaining_percent,light,threshold)).unwrap_or(dim);
 cv.draw(&mask(&text,f.big,light),pad,y,if wnd.is_some_and(|v|v.remaining_percent<=threshold){color}else{fg},255);y+=px(40.);
 cv.draw(&mask(tr(countdown),f.small,light),pad,y,if wnd.is_some(){fg}else{dim},255);y+=px(22.);
 cv.fill_rrect(pad,y,x1,y+px(6.),px(3.),track,255);
 if let Some(v)=wnd.filter(|v|v.remaining_percent>0){let fill=(x1-pad)*v.remaining_percent/100;cv.fill_rrect(pad,y,pad+fill.max(px(6.)).min(x1-pad),y+px(6.),px(3.),color,255);}
 y+=px(18.);let reset=wnd.and_then(|v|v.reset_at_unix).map(|t|local(t,if current()==Language::English {"%d %b, %H:%M:%S"}else{"%d/%m, %H:%M:%S"})).unwrap_or_else(||"Reset time unavailable".into());cv.draw(&mask(tr(&reset),f.small,light),pad,y,dim,255);y+=px(30.);let title_y=y;y+=px(22.);
 let top=y;let bottom=top+px(80.);let end=chrono::Utc::now().timestamp();let span=if i==0{18000}else{86400};let start=end-span;
 let projection=wnd.filter(|_|forecast_allowed).and_then(|v|quotahub::forecast::projection(points,i,end,v.remaining_percent,v.reset_at_unix,end+span));
 // BatteryHub-style past/now/future axis only when a usable forecast exists.
 let axis_span=if projection.is_some(){span*2}else{span};
 let to_x=|t:i64|pad+((x1-pad)as f32*(t-start)as f32/axis_span as f32).round()as i32;
 let to_y=|v:i32|bottom-(bottom-top)*v.clamp(0,100)/100;
 for gy in [top,(top+bottom)/2,bottom]{for x in (pad..x1).step_by(px(4.).max(1)as usize){cv.blend(x,gy,grid,200);}}
 for y in (top..bottom).step_by(px(4.).max(1)as usize){cv.blend((pad+x1)/2,y,grid,200);}
 let lw=px(2.).max(1);
 for step in quotahub::chart::steps(points,i,start,end){let xa=to_x(step.start);let xb=to_x(step.end);let ya=to_y(step.level);let yb=to_y(step.end_level);cv.line(xa,ya,xb,ya,lw,level_color(step.level,light,threshold));if ya!=yb{cv.line(xb,ya,xb,yb,lw,level_color(step.end_level,light,threshold));}}
 let blue=if light{rgb(0,103,192)}else{rgb(132,157,165)};
 for (list,ink) in [(quotahub::chart::bridges(points,i,start,end),dim),(quotahub::chart::long_bridges(points,i,start,end),dim),(quotahub::chart::renewals(points,i,start,end),blue)]{for b in list{cv.dashed(to_x(b.start),to_y(b.from),to_x(b.end),to_y(b.to),lw,ink,px(3.));}}
 if let Some(p)=projection{cv.dashed(to_x(p.start),to_y(p.from),to_x(p.end),to_y(p.to.round() as i32),lw,level_color(p.to.round() as i32,light,threshold),px(3.));}
 let count=points.iter().filter(|p|p.at>=start&&p.at<=end&&p.remaining[i].is_some()).count();
 let marks=quotahub::chart::markers(points,i,start,end);let last=marks.last().map(|m|m.0);for (at,v) in marks{cv.disc(to_x(at),to_y(v),px(if Some(at)==last{3.}else{1.}).max(1),level_color(v,light,threshold));}
 if count<2{let text=mask(tr("Collecting readings…"),f.small,light);cv.draw(&text,(w-text.w)/2,(top+bottom-text.h)/2,dim,255);}
 let mut title=if i==0{"Last 5 hours · remaining".to_string()}else{"Last 24 hours · remaining".to_string()};
 if projection.is_some(){title="History · forecast".into();}
 if let Some(x)=scrub{let at=quotahub::motion::card_scrub_time(x,start,axis_span);if at>end{title=if projection.is_some_and(|p|at<=p.end){"Forecast · estimated".into()}else{"No reading at this time".into()};}else if let Some(p)=quotahub::history::nearest_reading(points,i,start,end,at){let v=p.remaining[i].unwrap_or(0);let x=to_x(p.at);for yy in (top..=bottom).step_by(px(4.).max(1)as usize){cv.blend(x,yy,dim,200);}cv.disc(x,to_y(v),px(3.),fg);title=format!("{}   {v}% {}",local(p.at,"%H:%M"),tr("remaining"));}else{title="No reading at this time".into();}}
 cv.draw(&mask(tr(&title),f.small,light),pad,title_y,if scrub.is_some(){fg}else{dim},255);
 y=bottom+px(10.);let ago=mask(tr(if i==0{"5h ago"}else{"24h ago"}),f.small,light);let mid=mask(tr(if projection.is_some(){"Now"}else if i==0{"2h 30m ago"}else{"12h ago"}),f.small,light);let now=mask(tr(if projection.is_none(){"Now"}else if i==0{"in 5h"}else{"in 24h"}),f.small,light);cv.draw(&ago,pad,y,dim,255);cv.draw(&mid,(w-mid.w)/2,y,dim,255);cv.draw(&now,x1-now.w,y,dim,255);
 Rc::new(CardContent{sig:0,key:i.to_string(),w,h,px:cv.px,half:Default::default()})
}
pub(crate) fn upcoming(e:&quotahub::reset_alerts::Entry,now:i64)->bool {
 !e.is_test() && e.message.to_lowercase().contains("announced") &&
    e.announced_at().is_none_or(|t|t>now)
}
pub fn unified(f:&mut CardFonts,s:f32,light:bool,providers:&[Option<quotahub::model::Snapshot>;2],points:&[std::sync::Arc<Vec<Point>>;2],settings:quotahub::settings::Settings)->Rc<CardContent>{
 f.ensure(s);let px=|v:f32|(v*s).round() as i32;
 let w=px(WIDTH);let h=px(HEIGHT);let pad=px(16.);
 let fg=if light{rgb(0,0,0)}else{rgb(255,255,255)};
 let dim=if light{rgb(96,96,96)}else{rgb(170,170,170)};
 let blue=if light{rgb(0,103,192)}else{rgb(96,205,255)};
 let mut cv=Canvas{w,h,px:vec![0;(w*h) as usize]};
 let mut y=pad;let now=chrono::Utc::now().timestamp();
 let shown=settings.hover_providers.iter().filter(|v|**v).count().max(1) as i32;
 let section=(h-2*pad)/shown;
 for i in 0..2 {
  if !settings.hover_providers[i]{continue;}
  let top=y;let name=if i==0{"Codex"}else{"Claude"};
  cv.draw(&logo_mask(i,px(18.)),pad,y,fg,255);
  cv.draw(&mask(name,f.name,light),pad+px(26.),y,fg,255);y+=px(22.);
  let snap=providers[i].as_ref().filter(|p|now.saturating_sub(p.fetched_at_unix)<=settings.interval_secs.max(300) as i64*3);
  for (j,label) in ["5-hour limit","Weekly limit"].iter().enumerate(){
   let val=snap.and_then(|p|if j==0{p.five_hour.as_ref()}else{p.weekly.as_ref()}).map(|v|format!("{}%",v.remaining_percent)).unwrap_or_else(||"-".into());
   cv.draw(&mask(tr(label),f.small,light),pad,y,dim,255);
   let m=mask(&val,f.name,light);cv.draw(&m,w-pad-m.w,y,fg,255);y+=px(17.);
  }
  let credits=snap.and_then(|p|p.available_reset_credits).map(|n|n.to_string()).unwrap_or_else(||tr("Unavailable").to_owned());
  cv.draw(&mask(tr("Banked resets"),f.small,light),pad,y,dim,255);
  let credit=mask(&credits,f.name,light);cv.draw(&credit,w-pad-credit.w,y,fg,255);y+=px(17.);
  let bottom=top+section;
  if settings.hover_resets {
   let view=quotahub::reset_alerts::view();
   if let Some(e)=view.entries.iter().rev().find(|e|e.provider==i&&!e.is_test()&&(upcoming(e,now)||e.is_local_account_event()||e.is_public_application())){
    let local=e.is_local_account_event();
    let applied=e.is_public_application();
    let status=tr(if local{"Applied in your account"}else if applied{"Applied publicly"}else if e.announced_at().is_some() {"Reset confirmed"}else{"Reset announced"});
    cv.draw(&mask(status,f.small,light),pad,y,fg,255);y+=px(14.);
    let timestamp=if local {Some(e.observed)}else{e.announced_at()};
    let date=timestamp.and_then(quotahub::reset_alerts::local_datetime).unwrap_or_else(||tr("Date pending").to_owned());
    cv.draw(&mask(&date,f.small,light),pad,y,dim,255);y+=px(14.);
    if let Some(t)=e.announced_at().filter(|_|!local&&!applied){let m=(t-now).max(0)/60;let remaining=format!("{} {}h {}m",tr("Time remaining"),m/60,m%60);
     cv.draw(&mask(&remaining,f.small,light),pad,y,dim,255);y+=px(14.);}
   }
  }
  if settings.hover_graphs && bottom-y>=px(18.) {
   let end=now;let start=end-18000;let x1=w-pad;let base=(y+px(32.)).min(bottom-px(4.));let high=y+px(2.);
   for step in quotahub::chart::steps(&points[i],0,start,end){
    let x=|t:i64|pad+((x1-pad) as i64*(t-start)/18000) as i32;
    let yy=|v:i32|base-(base-high)*v.clamp(0,100)/100;
    cv.line(x(step.start),yy(step.level),x(step.end),yy(step.level),px(1.),blue);
    cv.line(x(step.end),yy(step.level),x(step.end),yy(step.end_level),px(1.),blue);
   }
  }
  y=bottom;
  if y<h-pad {cv.line(pad,y,w-pad,y,1,dim);}
 }
 Rc::new(CardContent{sig:0,key:"unified".into(),w,h,px:cv.px,half:Default::default()})
}
#[derive(Default)]
pub struct Compositor {surface:Option<Surface>,scratch:BlurScratch}
impl Compositor {
 pub fn frame(&mut self,hwnd:HWND,at:POINT,content:Rc<CardContent>,old:Option<Rc<CardContent>>,bounds:Option<(POINT,POINT)>,scale:f32,light:bool,t:f32,showing:bool,start_alpha:u8)->u8{
  let t=t.clamp(0.,1.);let (w,h)=(content.w,content.h);let (bg,border)=colors(light);
  let e=quotahub::motion::cross_ease(t);let ease=quotahub::motion::show_ease(t);
  let (layers,alpha): (Vec<Layer>,u8)=if let Some(old)=old{(vec![(old,1.-e,(6.*e*scale).round()as i32),(content,e,(6.*(1.-e)*scale).round()as i32)],255)}else{let blur=if showing{6.*(1.-ease)}else{6.*0.6*t};(vec![(content,1.,(blur*scale).round()as i32)],quotahub::motion::card_alpha(start_alpha,t,showing))};
  // Same horizontal union surface as BatteryHub's card_frame; the visible plate moves inside it.
  let (left,full_w,bx)=bounds.filter(|_|t<1.).map(|(a,b)|quotahub::motion::union_surface(a.x,b.x,at.x,w)).unwrap_or((at.x,w,0));
  if self.surface.as_ref().is_none_or(|v|v.w<full_w||v.h<h){self.surface=Surface::new(full_w+w/4,h);}
  if let Some(surface)=self.surface.as_mut(){let stride=surface.w as usize;compose_card(surface.pixels(),stride,full_w,h,&CardBg{bx,bw:w,h,radius:(8.*scale).round()as i32,bg,border},&layers,&mut self.scratch);surface.present(hwnd,POINT{x:left,y:at.y},SIZE{cx:full_w,cy:h},alpha);}
  alpha
 }
}

#[cfg(test)] mod upcoming_tests {
 use super::*;
 #[test] fn only_future_or_undated_announcements_are_highlighted(){
  let mut e=quotahub::reset_alerts::Entry{provider:0,message:"announced: reset pending".into(),observed:0};
  assert!(upcoming(&e,0));
  e.message="announced: PRUEBA de entrega".into();assert!(!upcoming(&e,0));
  e.message="applied: reset".into();assert!(!upcoming(&e,0));
  e.message="announced: 2030-01-01T12:00:00Z".into();
  let at=e.announced_at().unwrap();assert!(upcoming(&e,at-1));assert!(!upcoming(&e,at));
 }
}
