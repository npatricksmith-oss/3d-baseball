//! Review probe (Opus base-path review, 2026-12-08): runners who go on past a bag: on the curved path or not, and how fast.
use bb_game::{game::Game,play::{FielderAttrs,base_pos},live::runner_trace};
use bb_math::Vec3;
const L: f64 = 27.432;
fn seg_dist(p:Vec3,a:Vec3,b:Vec3)->f64{ let ab=Vec3::new(b.x-a.x,b.y-a.y,0.0); let ap=Vec3::new(p.x-a.x,p.y-a.y,0.0); let u=(ab.dot(ap)/ab.dot(ab)).clamp(0.0,1.0); (ap-ab*u).norm() }
fn main(){
 let a:Vec<String>=std::env::args().collect(); let n:u64=a[1].parse().unwrap(); let first:u64=a[2].parse().unwrap();
 let b:Vec<Vec3>=(0..=4u8).map(base_pos).collect();
 // [bag][class] -> (count, sum speed); class 0 path, 1 off-path goal beyond before (late decide), 2 off-path decided at bag
 let mut c=[[(0usize,0.0f64);3];3];
 let mut ex=0; let mut fastc=[[0usize;3];3];
 for seed in first..first+n {
  let mut g=Game::new(seed,true).with_fielders(core::array::from_fn(FielderAttrs::average));
  loop {
   let (step,ticks)=runner_trace::capture(|| g.step_pitch());
   let Some(step)=step else {break};
   let ids:std::collections::BTreeSet<u16>=ticks.iter().map(|t|t.runner).collect();
   for id in ids {
    let Some((_,tr))=step.viz.actors.iter().find(|(x,_)|*x==id) else {continue};
    let tk:Vec<_>=ticks.iter().filter(|t|t.runner==id).collect();
    for i in 1..tk.len() {
     for k in 1..=3usize {
      let bs=k as f64*L;
      if !(tk[i-1].s<bs-1e-9 && tk[i].s>=bs-1e-9) || tk[i].signed_mps<=0.0 {continue}
      // goes on: reaches bs+8 before turning back
      let mut on=false; for j in i..tk.len() { if tk[j].signed_mps<0.0 {break} if tk[j].s>=bs+8.0 {on=true;break} }
      if !on {continue}
      let path=tr.iter().any(|(t,p)| { let x=tk.iter().min_by(|a,b|(a.t-t).abs().partial_cmp(&(b.t-t).abs()).unwrap()).unwrap(); x.s>bs-7.0 && x.s<bs-3.0 && [seg_dist(*p,b[k-1],b[k]),seg_dist(*p,b[k],b[k+1])].into_iter().fold(f64::INFINITY,f64::min)>1.0 });
      let cls= if path {0} else if tk[i-1].goal as usize>k {1} else {2};
      let v=tk[i].signed_mps; c[k-1][cls].0+=1; c[k-1][cls].1+=v; if v>7.3 {fastc[k-1][cls]+=1}
      if cls>0 && v>7.5 && ex<6 {ex+=1; eprintln!("ex seed {seed} play {} id {id} bag {k} class {cls} v {v:.2} ball_down {}",step.play,tk[i].ball_down)}
     }
    }
   }
  }
  let _=g.finish();
 }
 println!("over 7.3 m/s by bag [path, late, at bag]: {fastc:?}");
 for k in 0..3 { println!("bag {}: on path {} (mean {:.2} m/s), off path goal already beyond {} ({:.2}), off path decided at bag {} ({:.2})",k+1,c[k][0].0,c[k][0].1/c[k][0].0.max(1) as f64,c[k][1].0,c[k][1].1/c[k][1].0.max(1) as f64,c[k][2].0,c[k][2].1/c[k][2].0.max(1) as f64); }
}
