//! Conservative current-window estimate, independent of chart interpolation.
use crate::history::{connected,Point};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Estimate { Insufficient, Exhausted, BeforeReset(i64), BeyondReset }
/// Use only the contiguous measured suffix (max 60 min, at least 15 min,
/// 5 observations and 3 percentage points of drop). Reject stale observations,
/// unknown reset identity and data inconsistent with the displayed snapshot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Projection { pub start: i64, pub end: i64, pub from: i32, pub to: f64 }
impl Projection {
    /// Display-only estimate at a timestamp. Never return a value outside the projection.
    pub fn value_at(self, at: i64) -> Option<f64> {
        if self.end <= self.start || at < self.start || at > self.end { return None; }
        let f = (at - self.start) as f64 / (self.end - self.start) as f64;
        Some(self.from as f64 + (self.to - self.from as f64) * f)
    }
}
/// The overview shares one time mapping for historical rendering and cursor hit testing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Axis { pub start: i64, pub now: i64, pub end: i64 }
impl Axis {
    pub fn new(now: i64, history_span: i64, projected: bool) -> Self {
        let span = history_span.max(1);
        Self { start: now.saturating_sub(span), now, end: if projected { now.saturating_add(span) } else { now } }
    }
    pub fn fraction(self, at: i64) -> f32 {
        ((at.saturating_sub(self.start)) as f64 / self.end.saturating_sub(self.start).max(1) as f64) as f32
    }
    pub fn time_at(self, fraction: f32) -> i64 {
        self.start.saturating_add((self.end.saturating_sub(self.start) as f64 * fraction.clamp(0., 1.) as f64).round() as i64)
    }
}

#[derive(Clone, Copy)]
struct Trend { at:i64, remaining:i32, reset:i64, elapsed:i64, drop:i32 }
fn trend(points:&[Point], index:usize, now:i64, remaining:i32, reset:Option<i64>)->Option<Trend> {
    if index>=2 || !(0..=100).contains(&remaining){return None;}
    let reset=reset.filter(|r|*r>now)?;
    let last=points.last().copied()?;
    if last.at>now || now.saturating_sub(last.at)>last.cadence.saturating_add(30) as i64 || last.remaining[index]!=Some(remaining) || last.resets[index].is_none_or(|r|r.abs_diff(reset)>5) {return None;}
    if remaining==0{return Some(Trend{at:last.at,remaining,reset,elapsed:0,drop:0});}
    let mut first=last;let mut samples=1;
    for &p in points[..points.len()-1].iter().rev(){
        if last.at.saturating_sub(p.at)>3600 || !connected(p,first,index) || p.resets[index].is_none_or(|r|r.abs_diff(reset)>5){break;}
        first=p;samples+=1;
    }
    let elapsed=last.at-first.at;let drop=first.remaining[index].unwrap_or(remaining)-remaining;
    if elapsed<900 || samples<5 || drop<3{return None;}
    Some(Trend{at:last.at,remaining,reset,elapsed,drop})
}
fn exhaustion(t:Trend)->i64 {t.at.saturating_add((t.remaining as i64*t.elapsed+t.drop as i64-1)/t.drop as i64)}
pub fn estimate(points:&[Point], index:usize, now:i64, remaining:i32, reset:Option<i64>)->Estimate {
    let Some(t)=trend(points,index,now,remaining,reset) else{return Estimate::Insufficient;};
    if t.remaining==0{return Estimate::Exhausted;}
    let projected=exhaustion(t);
    if projected>=t.reset {Estimate::BeyondReset}
    else if projected<=now {Estimate::Insufficient}
    else {Estimate::BeforeReset(projected-now)}
}
/// Draw a forecast only while the current window is known and the measured trend
/// is fresh. Never extrapolate past renewal, exhaustion or the selected horizon.
pub fn projection(points:&[Point],index:usize,now:i64,remaining:i32,reset:Option<i64>,horizon:i64)->Option<Projection>{
    let t=trend(points,index,now,remaining,reset)?;
    if remaining==0 || horizon<=now{return None;}
    let zero=exhaustion(t);
    let end=zero.min(t.reset).min(horizon);
    if end<=now{return None;}
    let to=(remaining as f64-(end-t.at) as f64*t.drop as f64/t.elapsed as f64).clamp(0.,100.);
    Some(Projection{start:t.at,end,from:remaining,to})
}
#[cfg(test)] mod tests {
 use super::*;
 fn pts(reset:i64)->Vec<Point>{(0..=20).map(|n|Point{at:1000+n*60,cadence:60,remaining:[Some(30-(n/5) as i32),None],resets:[Some(reset),None]}).collect()}
 #[test] fn estimate_current_window(){let p=pts(20000);assert_eq!(estimate(&p,0,2200,26,Some(20000)),Estimate::BeforeReset(7800));}
 #[test] fn renewal_before_exhaustion(){let p=pts(3000);assert_eq!(estimate(&p,0,2200,26,Some(3000)),Estimate::BeyondReset);}
 #[test] fn rejects_stale_and_mismatched(){let p=pts(20000);assert_eq!(estimate(&p,0,2300,26,Some(20000)),Estimate::Insufficient);assert_eq!(estimate(&p,0,2200,25,Some(20000)),Estimate::Insufficient);assert_eq!(estimate(&p,0,2200,26,Some(21000)),Estimate::Insufficient);}
 #[test] fn rejects_gaps_and_small_drop(){let mut p=pts(20000);p.remove(12);assert_eq!(estimate(&p,0,2200,26,Some(20000)),Estimate::Insufficient);let p:Vec<_>=pts(20000).into_iter().map(|p|Point{remaining:[Some(99),None],..p}).collect();assert_eq!(estimate(&p,0,2200,99,Some(20000)),Estimate::Insufficient);}
 #[test] fn projection_stops_at_renewal(){let p=pts(3000);let v=projection(&p,0,2200,26,Some(3000),20000).unwrap();assert_eq!(v.end,3000);assert!((v.to-23.333333).abs()<0.001);}
 #[test] fn projection_stops_at_zero_or_horizon(){let p=pts(20000);let v=projection(&p,0,2200,26,Some(20000),20000).unwrap();assert_eq!(v.end,10000);assert_eq!(v.to,0.);let v=projection(&p,0,2200,26,Some(20000),2800).unwrap();assert_eq!(v.end,2800);assert_eq!(v.to,24.);}
 #[test] fn projection_rejects_stale_and_empty(){let p=pts(20000);assert!(projection(&p,0,2300,26,Some(20000),4000).is_none());assert!(projection(&p,0,2200,26,Some(20000),2200).is_none());}
 #[test] fn zero_is_not_estimated(){let mut p=pts(20000);p.last_mut().unwrap().remaining[0]=Some(0);assert_eq!(estimate(&p,0,2200,0,Some(20000)),Estimate::Exhausted);}
}

#[cfg(test)] mod dashboard_tests {
 use super::*;
 #[test] fn shared_axis_maps_history_and_future() {
     let a=Axis::new(2000,1000,true);
     assert_eq!(a.fraction(2000),0.5);assert_eq!(a.time_at(0.5),2000);
     assert_eq!(a.time_at(0.),1000);assert_eq!(a.time_at(1.),3000);
     assert_eq!(a.time_at(a.fraction(2500)),2500);
     let a=Axis::new(2000,1000,false);assert_eq!(a.fraction(2000),1.);assert_eq!(a.time_at(1.),2000);
 }
 #[test] fn projected_cursor_is_bounded_and_fractional() {
     let p=Projection{start:1000,end:2000,from:60,to:30.};
     assert_eq!(p.value_at(1500),Some(45.));assert_eq!(p.value_at(1250),Some(52.5));
     assert_eq!(p.value_at(999),None);assert_eq!(p.value_at(2001),None);
     assert_eq!(p.value_at(2000),Some(30.));
 }
}
