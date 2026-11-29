//! Bounded quota-only history, optionally persisted under a pseudonymous account scope.
use crate::model::Snapshot;
use serde::{Deserialize,Serialize};
use std::sync::Arc;
const DAY: i64 = 7*86_400;
const MAX_SAMPLES: usize = 20_160;
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Point { #[serde(default="default_cadence")] pub cadence:u64, pub at: i64, pub remaining: [Option<i32>; 2], pub resets: [Option<i64>; 2] }
#[derive(Default)]
pub struct History { points: Arc<Vec<Point>> }
fn default_cadence()->u64{60}
impl History {
    pub fn record(&mut self, s: &Snapshot) {self.record_with_cadence(s,60);}
    pub fn record_with_cadence(&mut self,s:&Snapshot,cadence:u64){
        let p = Point { cadence:if [30,60,120,300].contains(&cadence){cadence}else{60}, at: s.fetched_at_unix,
            remaining: [s.five_hour.as_ref().map(|w| w.remaining_percent), s.weekly.as_ref().map(|w| w.remaining_percent)],
            resets: [s.five_hour.as_ref().and_then(|w|w.reset_at_unix), s.weekly.as_ref().and_then(|w|w.reset_at_unix)] };
        let points = Arc::make_mut(&mut self.points);
        if let Some(last) = points.last() {
            if p.at < last.at { points.clear(); }
            else if p.at == last.at { points.pop(); }
        }
        points.push(p);
        let cutoff = p.at.saturating_sub(DAY);
        let remove = points.partition_point(|p|p.at < cutoff).max(points.len().saturating_sub(MAX_SAMPLES));
        points.drain(..remove);
    }
    pub fn points(&self) -> &[Point] { &self.points }
    pub fn shared_points(&self) -> Arc<Vec<Point>> { Arc::clone(&self.points) }
    pub fn load(scope:&str, now:i64)->Self {let Some(path)=history_path(scope)else{return Self::default()};let points=crate::settings::read_json::<Vec<Point>>(&path).unwrap_or_default();Self::validated(points,now)}
    fn validated(mut points:Vec<Point>,now:i64)->Self {points.retain(|p|[30,60,120,300].contains(&p.cadence)&&p.at>=now.saturating_sub(DAY)&&p.at<=now&&p.remaining.iter().flatten().all(|n|(0..=100).contains(n))&&p.resets.iter().flatten().all(|r|*r>0));points.sort_by_key(|p|p.at);points.dedup_by_key(|p|p.at);let remove=points.len().saturating_sub(MAX_SAMPLES);points.drain(..remove);Self{points:Arc::new(points)}}
    pub fn save(&self,scope:&str)->std::io::Result<()> {let path=history_path(scope).ok_or_else(||std::io::Error::new(std::io::ErrorKind::InvalidInput,"History scope unavailable"))?;crate::settings::write_json(&path,self.points.as_ref())}
    pub fn clear_saved()->std::io::Result<()> {if let Some(root)=crate::settings::root(){let dir=root.join("history");if dir.exists(){for entry in std::fs::read_dir(dir)?{let entry=entry?;let name=entry.file_name();let name=name.to_string_lossy();if let Some((stem,ext))=name.rsplit_once('.') {if valid_scope(stem)&&matches!(ext,"json"|"tmp")&&entry.file_type()?.is_file(){std::fs::remove_file(entry.path())?;}}}}}Ok(())}
}
/// Do not draw across a missing reading, long outage or reset boundary.
fn valid_scope(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_hexdigit())}
fn history_path(scope:&str)->Option<std::path::PathBuf>{if !valid_scope(scope){return None;}Some(crate::settings::root()?.join("history").join(format!("{scope}.json")))}
pub fn connected(a: Point, b: Point, index: usize) -> bool {
    if index>=2{return false;}
    let (Some(av), Some(bv)) = (a.remaining[index], b.remaining[index]) else { return false; };
    let (Some(ar), Some(br)) = (a.resets[index], b.resets[index]) else { return false; };
    b.at > a.at && b.at.saturating_sub(a.at) <= (a.cadence.max(b.cadence).saturating_add(30)) as i64 && (ar.saturating_sub(br)).unsigned_abs() <= 5 && bv <= av
}

/// Nearest observed reading only within its actual sampling cadence.
pub fn nearest_reading(points:&[Point],index:usize,start:i64,end:i64,at:i64)->Option<&Point>{
    if index>=2||at<start||at>end{return None;}
    points.iter().filter(|p|p.at>=start&&p.at<=end&&p.remaining[index].is_some()&&p.at.abs_diff(at)<=p.cadence/2+15).min_by_key(|p|p.at.abs_diff(at))
}

/// Observed statistics only, without extrapolating gaps or reset boundaries.
#[derive(Debug, Default, PartialEq)]
pub struct Observed { pub count: usize, pub minimum: Option<i32>, pub maximum: Option<i32>, pub drop_pp: Option<u64> }
pub fn observed(points: &[Point], index: usize) -> Observed {
    if index >= 2 { return Observed::default(); }
    let mut out = Observed::default();
    for v in points.iter().filter_map(|p| p.remaining[index]) {
        out.count += 1;
        out.minimum = Some(out.minimum.map_or(v, |n| n.min(v)));
        out.maximum = Some(out.maximum.map_or(v, |n| n.max(v)));
    }
    for pair in points.windows(2) {
        if connected(pair[0], pair[1], index) {
            let delta = (pair[0].remaining[index].unwrap() - pair[1].remaining[index].unwrap()) as u64;
            out.drop_pp = Some(out.drop_pp.unwrap_or(0) + delta);
        }
    }
    out
}

#[cfg(test)] mod tests {
    use super::*;
    use crate::model::Window;
    fn s(at:i64, value:i32, reset:i64) -> Snapshot { Snapshot {fetched_at_unix:at, five_hour:Some(Window{used_percent:100-value,remaining_percent:value,duration_minutes:300,reset_at_unix:Some(reset)}),..Default::default()} }
    #[test] fn observed_excludes_gaps_and_resets() {
        let mut h=History::default();
        h.record(&s(100,90,1000)); h.record(&s(160,80,1000)); h.record(&s(220,99,2000)); h.record(&s(600,95,2000));
        assert_eq!(observed(h.points(),0),Observed{count:4,minimum:Some(80),maximum:Some(99),drop_pp:Some(10)});
        assert_eq!(observed(h.points(),1),Observed::default());
        assert_eq!(observed(&h.points()[..1],0).drop_pp,None);
    }
    #[test] fn bounded_and_duplicate() { let mut h=History::default(); h.record(&s(10,90,100)); h.record(&s(10,80,100)); assert_eq!(h.points().len(),1); assert_eq!(h.points()[0].remaining[0],Some(80)); h.record(&s(604811,90,900000)); assert_eq!(h.points().len(),1); }
    #[test] fn variable_cadence() {let a=Point{cadence:300,at:100,remaining:[Some(80),None],resets:[Some(1000),None]};let b=Point{at:400,..a};assert!(connected(a,b,0));assert!(!connected(Point{cadence:60,..a},Point{cadence:60,..b},0));}
    #[test] fn rejects_bad_saved_points() {let valid=Point{cadence:60,at:100,remaining:[Some(50),None],resets:[Some(1000),None]};let bad=Point{remaining:[Some(101),None],..valid};let future=Point{at:200,..valid};let h=History::validated(vec![valid,bad,valid,future],100);assert_eq!(h.points(),&[valid]);assert!(!valid_scope("../bad"));}
    #[test] fn resets_and_gaps_are_not_connected() { let mut h=History::default(); h.record(&s(100,90,1000)); h.record(&s(160,80,1001)); h.record(&s(220,99,2000)); h.record(&s(600,95,2000)); let p=h.points(); assert!(connected(p[0],p[1],0)); assert!(!connected(p[1],p[2],0)); assert!(!connected(p[2],p[3],0)); assert!(!connected(p[0],p[1],1)); }
}

#[cfg(test)] mod cursor_tests {use super::*;
 #[test] fn nearest_respects_cadence_and_gaps(){let a=Point{cadence:30,at:100,remaining:[Some(80),None],resets:[Some(1000),None]};let b=Point{cadence:300,at:400,..a};let points=[a,b];assert_eq!(nearest_reading(&points,0,0,1000,129),Some(&a));assert_eq!(nearest_reading(&points,0,0,1000,150),None);assert_eq!(nearest_reading(&points,0,0,1000,260),Some(&b));assert_eq!(nearest_reading(&points,1,0,1000,400),None);assert_eq!(nearest_reading(&points,0,0,300,400),None);}
}

#[cfg(test)] mod sharing_tests {
    use super::*;
    #[test] fn shared_views_only_copy_when_history_changes() {
        let mut h = History::default();
        h.record(&Snapshot { fetched_at_unix: 100, ..Default::default() });
        let a = h.shared_points();
        let b = h.shared_points();
        assert!(Arc::ptr_eq(&a, &b));
        h.record(&Snapshot { fetched_at_unix: 160, ..Default::default() });
        let c = h.shared_points();
        assert!(!Arc::ptr_eq(&a, &c));
        assert_eq!(a.len(), 1);
        assert_eq!(c.len(), 2);
        assert_eq!(c[0], a[0]);
        assert_eq!(serde_json::to_value(c.as_ref()).unwrap(), serde_json::to_value(h.points()).unwrap());
    }
}
