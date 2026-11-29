//! Enumerate active desktop monitors only when the user changes the selection or opens a window.
use windows::Win32::{Foundation::{POINT,RECT,LPARAM},Graphics::Gdi::{HMONITOR,HDC,MONITORINFO,MONITORINFOEXW,GetMonitorInfoW}};
use quotahub::monitor;
#[derive(Clone,Copy)]struct Display { id:u32, center:POINT }
// Exact Win32 ABI: BOOL EnumDisplayMonitors(HDC,LPCRECT,MONITORENUMPROC,LPARAM).
#[link(name="user32")]
unsafe extern "system" {
    #[link_name="EnumDisplayMonitors"]
    fn enum_monitors(dc:HDC,clip:*const RECT,callback:unsafe extern "system" fn(HMONITOR,HDC,*mut RECT,LPARAM)->i32,data:LPARAM)->i32;
}
unsafe extern "system" fn collect(mon:HMONITOR,_:HDC,_:*mut RECT,data:LPARAM)->i32{unsafe{
    let mut info=MONITORINFOEXW::default();
    info.monitorInfo.cbSize=std::mem::size_of::<MONITORINFOEXW>() as u32;
    if GetMonitorInfoW(mon,&mut info.monitorInfo as *mut MONITORINFO).as_bool(){
        let end=info.szDevice.iter().position(|&v|v==0).unwrap_or(info.szDevice.len());
        let name=String::from_utf16_lossy(&info.szDevice[..end]);
        let r=info.monitorInfo.rcWork;
        if let Some(id)=monitor::display_number(&name){if r.right>r.left&&r.bottom>r.top{
            let displays=&mut *(data.0 as *mut Vec<Display>);
            displays.push(Display{id,center:POINT{x:r.left+(r.right-r.left)/2,y:r.top+(r.bottom-r.top)/2}});
        }}
    }
    1
}}
fn displays()->Vec<Display>{
    let mut out=Vec::<Display>::new();
    let ok=unsafe{enum_monitors(HDC::default(),std::ptr::null(),collect,LPARAM((&mut out as *mut Vec<Display>) as isize))};
    if ok==0{out.clear();}out
}
pub fn next(current:u32)->Option<u32>{monitor::next(current,&displays().iter().map(|d|d.id).collect::<Vec<_>>())}
pub fn anchor(current:u32,fallback:POINT)->POINT{
    if current==0{return fallback;}
    displays().into_iter().find(|d|d.id==current).map(|d|d.center).unwrap_or(fallback)
}
