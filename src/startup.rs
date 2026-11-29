//! Current-user startup registration, independent of quota settings.
use std::path::{Path,PathBuf};

pub const COMMAND:u32=72;
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct View { pub registered:Option<bool>, pub available:bool, pub busy:bool, pub error:bool }
impl View {
    pub fn can_toggle(self)->bool { self.available && !self.busy && self.registered.is_some() }
    pub fn desired(self)->Option<bool> { self.can_toggle().then(|| !self.registered.unwrap_or(false)) }
    pub fn message(self)->&'static str {
        if self.busy {"Updating startup…"} else if self.error {"Could not change startup."} else if !self.available || self.registered.is_none() {"Startup unavailable in this build."} else if self.registered==Some(true) {"Startup shortcut registered."} else {"Startup shortcut not registered."}
    }
}
/// Only accept the known preview layout, never search arbitrary parent directories.
pub fn preview_root(exe:&Path)->Option<PathBuf> {
    let root=exe.parent()?.parent()?.parent()?.parent()?.parent()?;
    (root.join("target").join("xaml-preview").join("candidate").join("run").join("QuotaHub-Xaml.exe").as_path()==exe).then(||root.to_path_buf())
}
#[cfg(test)]mod tests{use super::*;
 #[test]fn opt_in_and_busy(){let s=View{registered:Some(false),available:true,..Default::default()};assert_eq!(s.desired(),Some(true));assert_eq!(View{registered:Some(true),..s}.desired(),Some(false));assert_eq!(View{busy:true,..s}.desired(),None);}
 #[test]fn unknown_status_never_enables(){assert_eq!(View::default().desired(),None);assert_eq!(View{available:true,..Default::default()}.desired(),None);assert_eq!(View{registered:Some(false),..Default::default()}.desired(),None);}
 #[test]fn only_exact_preview_layout(){let p=PathBuf::from("project").join("target").join("xaml-preview").join("candidate").join("run").join("QuotaHub-Xaml.exe");assert_eq!(preview_root(&p),Some(PathBuf::from("project")));assert_eq!(preview_root(&p.with_file_name("other.exe")),None);assert_eq!(preview_root(Path::new("other.exe")),None);}
}
