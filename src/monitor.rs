//! Dashboard monitor preference. 0 follows the cursor; nonzero is a Windows GDI display number.
pub const COMMAND:u32=73;
pub fn display_number(name:&str)->Option<u32>{
    let n=name.strip_prefix(r"\\.\DISPLAY")?.parse::<u32>().ok()?;
    (n>0).then_some(n)
}
/// Cycle through connected display IDs in numeric order, then return to automatic.
/// An unplugged saved display does not change the persisted preference until the user clicks.
pub fn next(current:u32,ids:&[u32])->Option<u32>{
    if !ids.iter().any(|&n|n>0){return None;}
    Some(ids.iter().copied().filter(|&n|n>current).min().unwrap_or(0))
}
pub fn selected(current:u32,ids:&[u32])->Option<u32>{
    (current!=0&&ids.contains(&current)).then_some(current)
}
#[cfg(test)]mod tests{use super::*;
 #[test]fn parses_gdi_device_names(){assert_eq!(display_number(r"\\.\DISPLAY12"),Some(12));assert_eq!(display_number(r"\\.\DISPLAY0"),None);assert_eq!(display_number("monitor1"),None);}
 #[test]fn cycles_sorted_unique_displays_and_auto(){let ids=[4,1,4,2];assert_eq!(next(0,&ids),Some(1));assert_eq!(next(1,&ids),Some(2));assert_eq!(next(2,&ids),Some(4));assert_eq!(next(4,&ids),Some(0));}
 #[test]fn disconnected_selection_falls_back(){assert_eq!(selected(3,&[1,2]),None);assert_eq!(selected(0,&[1,2]),None);assert_eq!(selected(2,&[1,2]),Some(2));assert_eq!(next(3,&[1,2]),Some(0));assert_eq!(next(0,&[]),None);}
}
