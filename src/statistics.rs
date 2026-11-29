//! Measured consumption over seven rolling 24-hour periods. No forecasts or visual bridges.
use crate::history::{connected, Point};
pub const PERIOD: i64 = 86_400;
pub const DAYS: usize = 7;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Bucket {
    pub drop_pp: u64,
    pub pairs: u64,
    pub covered_seconds: u64,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Usage {
    pub buckets: [Bucket; DAYS],
}
impl Usage {
    pub fn total(&self) -> Bucket {
        self.buckets.iter().fold(Bucket::default(), |mut sum, b| {
            sum.drop_pp += b.drop_pp;
            sum.pairs += b.pairs;
            sum.covered_seconds += b.covered_seconds;
            sum
        })
    }
    pub fn rate_pp_hour(&self) -> Option<f64> {
        let t = self.total();
        (t.covered_seconds > 0).then(|| t.drop_pp as f64 * 3600.0 / t.covered_seconds as f64)
    }
}
/// Attribute each fully observed adjacent interval to the bucket of its later reading.
/// Buckets are (start, end]; boundary-crossing pairs are not split or interpolated.
/// The first pair must lie fully within the seven-day range.
pub fn usage(points: &[Point], index: usize, end: i64) -> Usage {
    let mut result = Usage::default();
    if index >= 2 { return result; }
    let start = end.saturating_sub(PERIOD * DAYS as i64);
    for pair in points.windows(2) {
        let [a,b] = [pair[0],pair[1]];
        if a.at < start || b.at > end || !connected(a,b,index) { continue; }
        let offset = b.at.saturating_sub(start).saturating_sub(1);
        let slot = (offset / PERIOD) as usize;
        let Some(bucket) = result.buckets.get_mut(slot) else { continue; };
        bucket.drop_pp += (a.remaining[index].unwrap() - b.remaining[index].unwrap()) as u64;
        bucket.pairs += 1;
        bucket.covered_seconds += (b.at - a.at) as u64;
    }
    result
}
#[cfg(test)]
mod tests {
    use super::*;
    const END: i64 = 10 * PERIOD;
    fn p(at:i64, a:i32,b:i32,reset:i64) -> Point {Point{cadence:60,at,remaining:[Some(a),Some(b)],resets:[Some(reset),Some(reset)]}}
    #[test] fn distinguishes_zero_from_unknown() {
        let u=usage(&[p(END-60,80,70,END+1),p(END,80,70,END+1)],0,END);
        assert_eq!(u.buckets[6],Bucket{drop_pp:0,pairs:1,covered_seconds:60});
        assert_eq!(u.buckets[5],Bucket::default()); assert_eq!(u.rate_pp_hour(),Some(0.));
        assert_eq!(usage(&[],0,END).rate_pp_hour(),None);
    }
    #[test] fn never_counts_gaps_resets_or_missing() {
        let a=p(END-600,90,80,END+1);let b=p(END-540,87,78,END+1);
        let c=p(END-300,70,70,END+1);let d=p(END-240,99,99,END+200);
        let e=Point{remaining:[None,Some(98)],..p(END-180,96,98,END+200)};
        let f=p(END-120,90,97,END+200);
        let u=usage(&[a,b,c,d,e,f],0,END);assert_eq!(u.total(),Bucket{drop_pp:3,pairs:1,covered_seconds:60});
        assert_eq!(u.rate_pp_hour(),Some(180.));
    }
    #[test] fn buckets_assign_boundary_to_later_reading_without_double_counting() {
        let boundary=END-PERIOD;let r=END+100;
        let pts=[p(boundary-60,90,80,r),p(boundary,88,77,r),p(boundary+60,85,77,r)];
        let u=usage(&pts,0,END);assert_eq!(u.buckets[5].drop_pp,2);assert_eq!(u.buckets[6].drop_pp,3);assert_eq!(u.total().drop_pp,5);
        let w=usage(&pts,1,END);assert_eq!(w.total().drop_pp,3);
    }
    #[test] fn excludes_outside_range_and_invalid_counter() {
        let start=END-PERIOD*7;let r=END+100;
        let pts=[p(start-60,100,100,r),p(start,95,95,r),p(start+60,94,94,r),p(END,90,90,r),p(END+60,80,80,r)];
        assert_eq!(usage(&pts,0,END).total().drop_pp,1);assert_eq!(usage(&pts,2,END),Usage::default());
    }
    #[test] fn sums_multiple_windows_without_capping_at_one_hundred() {
        let r=END+100;let pts=[p(END-240,100,100,r),p(END-180,0,0,r),p(END-120,100,100,r+100),p(END-60,0,0,r+100)];
        assert_eq!(usage(&pts,0,END).total().drop_pp,200);
    }
}
