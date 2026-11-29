//! Pure chart geometry: a single stepped area per observed run, never extrapolate.
use crate::history::{connected, Point};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step { pub start: i64, pub end: i64, pub level: i32, pub end_level: i32 }

/// Merge equal adjacent levels; preserve resets, missing data and sampling gaps.
/// A segment crossing the left viewport boundary is clipped, not discarded.
pub fn steps(points: &[Point], index: usize, start: i64, end: i64) -> Vec<Step> {
    let mut out: Vec<Step> = Vec::new();
    if index >= 2 || end <= start { return out; }
    for pair in points.windows(2) {
        let (a,b) = (pair[0],pair[1]);
        if a.at >= end || b.at <= start || !connected(a,b,index) { continue; }
        let lo = a.at.max(start);
        let hi = b.at.min(end);
        let level = a.remaining[index].unwrap();
        let end_level = if hi == b.at { b.remaining[index].unwrap() } else { level };
        if let Some(last) = out.last_mut().filter(|v| v.end == lo && v.level == level && v.end_level == level) {
            last.end = hi; last.end_level = end_level;
        } else { out.push(Step {start:lo,end:hi,level,end_level}); }
    }
    out
}

/// Display-only bridges for brief sampling interruptions. No changes to history,
/// statistics, or cursor readings. Never join missing quota values, renewals,
/// increases, or intervals with an unknown reset identity.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bridge { pub start: i64, pub end: i64, pub from: i32, pub to: i32 }

pub fn bridges(points: &[Point], index: usize, start: i64, end: i64) -> Vec<Bridge> {
    if index >= 2 || end <= start { return Vec::new(); }
    points.windows(2).filter_map(|pair| {
        let (a,b) = (pair[0],pair[1]);
        if a.at < start || b.at > end || connected(a,b,index) { return None; }
        let (av,bv) = (a.remaining[index]?,b.remaining[index]?);
        let (ar,br) = (a.resets[index]?,b.resets[index]?);
        let elapsed = b.at.saturating_sub(a.at);
        // Up to five minutes at normal cadence; tolerate an extra 90s at
        // the five-minute adaptive cadence. Do not cross the actual reset.
        let maximum = a.cadence.max(b.cadence).saturating_add(90).clamp(300,390) as i64;
        if elapsed <= 0 || elapsed > maximum || ar.abs_diff(br)>5 || b.at>=ar.min(br) || bv>av { return None; }
        Some(Bridge{start:a.at,end:b.at,from:av,to:bv})
    }).collect()
}

/// Longer display-only gaps: a muted, dashed guide, with no synthetic area.
/// A half-hour maximum keeps overnight/offline periods visually distinct.
pub fn long_bridges(points: &[Point], index: usize, start: i64, end: i64) -> Vec<Bridge> {
    if index >= 2 || end <= start { return Vec::new(); }
    points.windows(2).filter_map(|pair| {
        let (a,b) = (pair[0],pair[1]);
        let (av,bv) = (a.remaining[index]?, b.remaining[index]?);
        let (ar,br) = (a.resets[index]?, b.resets[index]?);
        let elapsed = b.at.saturating_sub(a.at);
        let short = a.cadence.max(b.cadence).saturating_add(90).clamp(300,390) as i64;
        if a.at < start || b.at > end || elapsed <= short || elapsed > 1800 || ar.abs_diff(br)>5 || b.at>=ar.min(br) || bv>av { return None; }
        Some(Bridge{start:a.at,end:b.at,from:av,to:bv})
    }).collect()
}

/// Observed change of quota window with increased remaining balance. The
/// dashed connector represents the observation interval, NOT the reset time.
pub fn renewals(points: &[Point], index: usize, start: i64, end: i64) -> Vec<Bridge> {
    if index >= 2 || end <= start { return Vec::new(); }
    points.windows(2).filter_map(|pair| {
        let (a,b) = (pair[0],pair[1]);
        let (av,bv) = (a.remaining[index]?, b.remaining[index]?);
        let (ar,br) = (a.resets[index]?, b.resets[index]?);
        let elapsed = b.at.saturating_sub(a.at);
        if a.at<start || b.at>end || elapsed<=0 || elapsed>1800 || br.saturating_sub(ar)<=5 || bv<=av || b.at>=br {return None;}
        Some(Bridge{start:a.at,end:b.at,from:av,to:bv})
    }).collect()
}

/// Keep the latest observation and truly isolated samples visible, not dots
/// at every bridged boundary. All observed runs retain their line endpoints.
pub fn markers(points:&[Point], index:usize, start:i64,end:i64) -> Vec<(i64,i32)> {
    if index>=2 || end<=start{return Vec::new();}
    let latest=points.iter().rposition(|p|p.at>=start&&p.at<=end&&p.remaining[index].is_some());
    let mut out=Vec::new();
    for (n,p) in points.iter().enumerate(){
        if p.at<start||p.at>end{continue;}
        let Some(v)=p.remaining[index] else{continue;};
        let before=n.checked_sub(1).and_then(|k|points.get(k)).is_some_and(|&a|connected(a,*p,index));
        let after=points.get(n+1).is_some_and(|&b|connected(*p,b,index));
        if Some(n)==latest||(!before&&!after){out.push((p.at,v));}
    }
    out
}

/// A continuous area under unchanged endpoint readings is a visual guide only;
/// its top edge is drawn dashed. Changing gaps use a separate interpolated fill.
pub fn area_steps(observed: &[Step], bridges: &[Bridge]) -> Vec<Step> {
    let mut out=observed.to_vec();
    out.extend(bridges.iter().filter(|b|b.from==b.to).map(|b|Step{start:b.start,end:b.end,level:b.from,end_level:b.to}));
    out.sort_unstable_by_key(|s|s.start);
    out
}

/// Interpolate the fill only for short gaps with different endpoint values.
/// The dashed trace and legend distinguish it from observed data. Use the
/// same half-open pixel-center intervals as the measured area.
pub fn changing_bridge_columns(bridges:&[Bridge], start:i64,end:i64,left:f32,right:f32,reveal:f32)->Vec<(i32,f32)> {
    if end<=start || right<=left || !left.is_finite() || !right.is_finite(){return Vec::new();}
    let limit=left+(right-left)*reveal.clamp(0.,1.);
    let mut out=Vec::new();let mut k=0;
    for x in (left-0.5).ceil() as i32..(limit-0.5).ceil() as i32 {
        let at=start as f64+((x as f64+0.5-left as f64)/(right-left) as f64)*(end-start) as f64;
        while k<bridges.len() && at>=bridges[k].end as f64{k+=1;}
        if let Some(b)=bridges.get(k).filter(|b|b.from!=b.to && at>=b.start as f64){
            let f=((at-b.start as f64)/(b.end-b.start) as f64) as f32;
            out.push((x,b.from as f32+(b.to-b.from) as f32*f));
        }
    }
    out
}

/// Pixel centers, with a half-open interval at each boundary. Adjacent steps
/// cover each column exactly once, even when samples are closer than one pixel.
pub fn columns(steps: &[Step], start: i64, end: i64, left: f32, right: f32, reveal: f32) -> Vec<(i32,i32)> {
    if end <= start || right <= left || !left.is_finite() || !right.is_finite() { return Vec::new(); }
    let limit = left + (right-left)*reveal.clamp(0.,1.);
    let mut out = Vec::new();
    let mut k = 0;
    for x in (left-0.5).ceil() as i32..(limit-0.5).ceil() as i32 {
        let at = start as f64 + ((x as f64+0.5-left as f64)/(right-left) as f64)*(end-start) as f64;
        while k < steps.len() && at >= steps[k].end as f64 { k += 1; }
        if let Some(v) = steps.get(k).filter(|v| at >= v.start as f64) { out.push((x,v.level)); }
    }
    out
}

/// Expand recent data without filling in unobserved history. At least one hour.
/// The overview remains capped at 24h; explicit Observed can show up to 7d.
pub fn observed_span(points: &[Point], index: usize, end: i64, maximum: i64) -> i64 {
    if index >= 2 { return maximum; }
    let oldest = points.iter().find(|p| p.at >= end.saturating_sub(maximum) && p.at <= end && p.remaining[index].is_some());
    oldest.map_or(maximum, |p| {
        let age = end.saturating_sub(p.at);
        ((age.saturating_add(3599)/3600)*3600).max(3600).min(maximum)
    })
}

/// Mark isolated observations and the final observation of each continuous run.
pub fn endpoint(points: &[Point], n: usize, index: usize) -> bool {
    let Some(&p) = points.get(n) else { return false; };
    !points.get(n+1).is_some_and(|&next| connected(p,next,index))
}

#[cfg(test)] mod tests {
    use super::*;
    fn p(at:i64,level:i32,reset:i64)->Point {Point{at,cadence:60,remaining:[Some(level),Some(level)],resets:[Some(reset),Some(reset)]}}
    #[test] fn merges_dense_plateau_without_seams(){
        let points:Vec<_>=(0..121).map(|n|p(n*60,99,10000)).collect();
        let s=steps(&points,1,0,7200);
        assert_eq!(s,vec![Step{start:0,end:7200,level:99,end_level:99}]);
        let c=columns(&s,0,7200,10.25,110.25,1.);
        assert_eq!(c.len(),100);assert!(c.windows(2).all(|a|a[1].0==a[0].0+1));
    }
    #[test] fn step_boundary_has_no_empty_column(){
        let s=steps(&[p(0,99,1000),p(60,95,1000),p(120,95,1000)],0,0,120);
        let c=columns(&s,0,120,0.,12.,1.);
        assert_eq!(c.len(),12);assert_eq!(c[5],(5,99));assert_eq!(c[6],(6,95));
        assert_eq!(columns(&s,0,120,0.,12.,0.5).len(),6);
    }
    #[test] fn preserves_gap_and_reset(){
        let points=[p(0,95,100),p(60,94,100),p(300,90,100),p(360,89,100),p(420,100,1000),p(480,99,1000)];
        let s=steps(&points,0,0,480);let c=columns(&s,0,480,0.,48.,1.);
        assert_eq!(c.len(),18);assert!(!c.iter().any(|&(x,_)|(6..30).contains(&x)||(36..42).contains(&x)));
        assert!(endpoint(&points,1,0));assert!(!endpoint(&points,0,0));
    }
    #[test] fn clips_at_view_bounds(){let s=steps(&[p(0,99,1000),p(60,98,1000),p(120,97,1000)],0,30,90);assert_eq!(s,vec![Step{start:30,end:60,level:99,end_level:98},Step{start:60,end:90,level:98,end_level:98}]);}
    #[test] fn observed_range_uses_real_samples(){let points=[p(100,99,1000),p(160,98,1000)];assert_eq!(observed_span(&points,0,400,86400),3600);assert_eq!(observed_span(&points,0,7300,86400),7200);assert_eq!(observed_span(&[],0,7300,86400),86400);assert_eq!(observed_span(&points,0,100000,86400),86400);}
    #[test] fn no_future_extrapolation(){let s=steps(&[p(0,99,1000),p(60,98,1000)],0,0,120);assert_eq!(columns(&s,0,120,0.,12.,1.).len(),6);}
}

#[cfg(test)] mod bridge_tests {
    use super::*;
    fn p(at:i64,v:i32,reset:i64)->Point{Point{at,cadence:60,remaining:[Some(v),Some(v)],resets:[Some(reset),Some(reset)]}}
    #[test] fn short_plateau_is_visual_only_and_has_no_empty_columns(){
        let pts=[p(0,95,2000),p(60,95,2000),p(240,95,2000),p(300,95,2000)];
        let s=steps(&pts,0,0,300);let b=bridges(&pts,0,0,300);
        assert_eq!(b,vec![Bridge{start:60,end:240,from:95,to:95}]);
        assert_eq!(columns(&s,0,300,0.,30.,1.).len(),12);
        assert_eq!(columns(&area_steps(&s,&b),0,300,0.,30.,1.).len(),30);
        assert!(!connected(pts[1],pts[2],0));
        assert!(crate::history::nearest_reading(&pts,0,0,300,150).is_none());
    }
    #[test] fn changed_value_uses_separate_interpolated_fill(){let pts=[p(0,95,2000),p(180,90,2000)];let b=bridges(&pts,0,0,180);assert_eq!(b.len(),1);assert!(area_steps(&[],&b).is_empty());let c=changing_bridge_columns(&b,0,180,0.,18.,1.);assert_eq!(c.len(),18);assert!(c.windows(2).all(|v|v[1].0==v[0].0+1 && v[1].1<v[0].1));assert!(c[0].1<95. && c[17].1>90.);assert_eq!(changing_bridge_columns(&b,0,180,0.,18.,0.5).len(),9);}
    #[test] fn does_not_bridge_long_missing_renewed_or_increasing(){
        let a=p(0,95,2000);
        for b in [p(301,95,2000),p(180,95,3000),p(180,96,2000),Point{remaining:[None,Some(95)],..p(180,95,2000)},Point{resets:[None,Some(2000)],..p(180,95,2000)}] {assert!(bridges(&[a,b],0,0,500).is_empty());}
        assert!(bridges(&[p(0,95,180),p(180,95,180)],0,0,500).is_empty());
    }
    #[test] fn adaptive_and_viewport_limits(){let a=Point{cadence:300,..p(0,95,2000)};let b=p(360,95,2000);assert_eq!(bridges(&[a,b],0,0,400).len(),1);assert!(bridges(&[a,b],0,1,400).is_empty());assert!(bridges(&[a,b],0,0,359).is_empty());assert!(bridges(&[a,p(391,95,2000)],0,0,400).is_empty());}
}

#[cfg(test)] mod visual_tests {
 use super::*;
 fn p(at:i64,v:i32,r:i64)->Point{Point{at,cadence:60,remaining:[Some(v),Some(v)],resets:[Some(r),Some(r)]}}
 #[test] fn longer_gaps_have_guides_but_not_measured_area(){let a=p(100,76,5000);let b=p(1000,75,5000);let pts=[a,b];assert_eq!(long_bridges(&pts,0,0,2000).len(),1);assert!(steps(&pts,0,0,2000).is_empty());assert!(bridges(&pts,0,0,2000).is_empty());assert!(long_bridges(&[a,p(1901,75,5000)],0,0,2000).is_empty());assert!(long_bridges(&[a,p(1000,75,6000)],0,0,2000).is_empty());}
 #[test] fn renewal_is_not_consumption(){let pts=[p(100,0,5000),p(160,100,10000)];assert_eq!(renewals(&pts,1,0,300).len(),1);assert!(steps(&pts,1,0,300).is_empty());assert!(renewals(&[pts[0],p(160,100,5000)],1,0,300).is_empty());assert!(renewals(&[pts[0],p(2000,100,10000)],1,0,3000).is_empty());}
 #[test] fn markers_reduce_plateau_noise(){let pts=[p(0,90,5000),p(60,90,5000),p(240,90,5000),p(300,90,5000)];assert_eq!(markers(&pts,0,0,300),vec![(300,90)]);assert_eq!(markers(&[p(0,90,5000),p(300,80,5000)],0,0,300).len(),2);}
}
