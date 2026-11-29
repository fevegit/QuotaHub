//! Reuse the existing explicit opt-in Startup-folder launcher. No registry writes,
//! scheduled tasks, elevation, execution-policy bypass or compilation at sign-in.
use std::{path::PathBuf,process::{Command,Stdio},os::windows::process::CommandExt,time::{Duration,Instant}};
use quotahub::startup::{self,View};

#[link(name="shell32")]
unsafe extern "system" {
    fn SHGetFolderPathW(hwnd:*mut core::ffi::c_void,csidl:i32,token:*mut core::ffi::c_void,flags:u32,path:*mut u16)->i32;
}
fn startup_link()->Option<PathBuf>{
    // CSIDL_STARTUP, current user, current location; respects folder redirection.
    let mut buf=[0u16;260];
    let hr=unsafe{SHGetFolderPathW(std::ptr::null_mut(),7,std::ptr::null_mut(),0,buf.as_mut_ptr())};
    if hr<0{return None;}
    let len=buf.iter().position(|&v|v==0)?;
    use std::os::windows::ffi::OsStringExt;
    let path=PathBuf::from(std::ffi::OsString::from_wide(&buf[..len]));
    path.is_absolute().then(||path.join("QuotaHub.lnk"))
}
#[derive(Clone,Default)]
pub struct Context{link:Option<PathBuf>,script:Option<PathBuf>,powershell:Option<PathBuf>}
impl Context{
    pub fn new()->Self{
        let root=std::env::current_exe().ok().and_then(|p|startup::preview_root(&p));
        let script=root.map(|r|r.join("Set-QuotaHub-Startup.ps1"));
        let powershell=std::env::var_os("SystemRoot").map(PathBuf::from).filter(|p|p.is_absolute()).map(|p|p.join("System32").join("WindowsPowerShell").join("v1.0").join("powershell.exe"));
        Self{link:startup_link(),script,powershell}
    }
    fn registered(&self)->Option<bool>{match std::fs::symlink_metadata(self.link.as_ref()?){Ok(m) if m.is_file()=>Some(true),Ok(_)=>None,Err(e) if e.kind()==std::io::ErrorKind::NotFound=>Some(false),Err(_)=>None}}
    pub fn view(&self,busy:bool,error:bool)->View{View{registered:self.registered(),available:self.script.as_ref().is_some_and(|p|p.is_file())&&self.powershell.as_ref().is_some_and(|p|p.is_file()),busy,error}}
    pub fn set(&self,desired:bool)->bool{
        let v=self.view(false,false);if !v.can_toggle(){return false;}if v.registered==Some(desired){return true;}
        let (Some(ps),Some(script))=(&self.powershell,&self.script)else{return false;};
        let Ok(mut child)=Command::new(ps).args(["-NoProfile","-NonInteractive","-File"]).arg(script).args(["-Action",if desired{"Enable"}else{"Disable"}]).current_dir(script.parent().unwrap_or(std::path::Path::new("."))).creation_flags(0x08000000).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()else{return false;};
        let start=Instant::now();
        loop{match child.try_wait(){Ok(Some(status))=>return status.success()&&self.registered()==Some(desired),Ok(None) if start.elapsed()<Duration::from_secs(20)=>std::thread::sleep(Duration::from_millis(50)),_=>{let _=child.kill();let _=child.wait();return false;}}}
    }
}
