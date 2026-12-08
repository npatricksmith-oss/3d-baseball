//! Review probe (Opus base-path review, 2026-12-08): runners' times from contact to the touch of a base, by scorer's hit.
use bb_game::{game::Game,play::FielderAttrs};
use bb_rules::Input;
use bb_stats::scorer::{score_play,Outcome,DEFAULT_CHOICE_MARGIN_S};
fn med(v:&mut Vec<f64>)->String{ if v.is_empty(){return "n0".into()} v.sort_by(|a,b|a.partial_cmp(b).unwrap()); let mean=v.iter().sum::<f64>()/v.len() as f64; format!("n{} mean {:.3} median {:.3}",v.len(),mean,v[v.len()/2])}
fn main(){
 let a:Vec<String>=std::env::args().collect(); let n:u64=a[1].parse().unwrap(); let first:u64=a[2].parse().unwrap();
 // [batter to 1st on 1B, batter to 2nd on 2B, batter to 3rd on 3B, R1 to 3rd on 1B, R1 to home on 2B, R2 to home on 1B, R1 to 2nd on 1B (stops)]
 let mut t:Vec<Vec<f64>>=vec![Vec::new();7];
 for seed in first..first+n {
  let mut g=Game::new(seed,false).with_fielders(core::array::from_fn(FielderAttrs::average));
  let mut data=Vec::new();
  loop { let (bases,ob)=(g.st.bases,g.st.outs); let Some(s)=g.step_pitch() else {break}; data.push((s.play,bases,ob,s.batter,s.facts)); }
  let res=g.finish(); let log=bb_schema::log::read(&res.log).unwrap();
  for (ix,bases,ob,bat,facts) in data {
   let Some(c)=facts.iter().find_map(|f| if let Input::BatContact{t}=*f {Some(t)} else {None}) else {continue};
   let Some(sc)=score_play(log.plays[ix as usize],ob as u32,DEFAULT_CHOICE_MARGIN_S) else {continue};
   let Outcome::Hit(hb)=sc.outcome else {continue};
   let touch=|id:u16,b:u8| facts.iter().find_map(|f| match *f {Input::BaseTouched{t,agent,base,holding_ball:false} if agent==id && base==b => Some(t-c), _=>None});
   let maxb=|id:u16| facts.iter().filter_map(|f| match *f {Input::BaseTouched{agent,base,holding_ball:false,..} if agent==id => Some(base), _=>None}).max().unwrap_or(0);
   match hb { 1=>{ if let Some(x)=touch(bat,1){t[0].push(x)} }, 2=>{ if let Some(x)=touch(bat,2){t[1].push(x)} }, 3=>{ if let Some(x)=touch(bat,3){t[2].push(x)} }, _=>{} }
   if hb==1 { if let Some(r1)=bases[0] { if let Some(x)=touch(r1,3){t[3].push(x)} else if maxb(r1)==2 { if let Some(x)=touch(r1,2){t[6].push(x)} } } }
   if hb==2 { if let Some(r1)=bases[0] { if let Some(x)=touch(r1,4){t[4].push(x)} } }
   if hb==1 { if let Some(r2)=bases[1] { if let Some(x)=touch(r2,4){t[5].push(x)} } }
  }
 }
 for (name,v) in ["bat->1st on 1B","bat->2nd on 2B","bat->3rd on 3B","R1->3rd on 1B","R1->home on 2B","R2->home on 1B","R1->2nd only on 1B"].iter().zip(t.iter_mut()) { println!("{name}: {}",med(v)); }
}
