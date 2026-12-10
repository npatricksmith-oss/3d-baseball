//! Diagnostic (2026-12-10, send-home thread): second to home on outfield singles and first to home
//! on doubles, split by outs before the play: [opportunities, scored, put out] and the out rate on a
//! send (out / (scored + out)). Compare with `analysis/retrosheet/sends_home_by_outs.py`.
//! `-- [games] [first seed]`.
use bb_game::{game::Game,play::FielderAttrs};
use bb_rules::{Event,Input};
use bb_stats::scorer::{score_play,Outcome,DEFAULT_CHOICE_MARGIN_S};
fn main(){
 let a:Vec<String>=std::env::args().collect(); let n:u64=a.get(1).map(|x|x.parse().unwrap()).unwrap_or(100); let first:u64=a.get(2).map(|x|x.parse().unwrap()).unwrap_or(0);
 // [kind 0: R2 on 1B, 1: R1 on 2B][outs] -> [opp, scored, out]
 let mut c=[[[0usize;3];3];2];
 for seed in first..first+n {
  let mut g=Game::new(seed,false).with_fielders(core::array::from_fn(FielderAttrs::average));
  let mut data=Vec::new();
  loop {
   let (bases,outs_before)=(g.st.bases,g.st.outs);
   let Some(s)=g.step_pitch() else {break};
   let outed:Vec<u16>=s.rules_events.iter().filter_map(|e| if let Event::RunnerOut{runner,..}=e {Some(*runner)} else {None}).collect();
   data.push((s.play,bases,outs_before,s.facts,outed));
  }
  let res=g.finish(); let log=bb_schema::log::read(&res.log).unwrap();
  for (ix,bases,ob,facts,outed) in data {
   let Some(sc)=score_play(log.plays[ix as usize],ob as u32,DEFAULT_CHOICE_MARGIN_S) else {continue};
   let Outcome::Hit(hb)=sc.outcome else {continue};
   for (k,start,hitbase) in [(0usize,2usize,1u8),(1,1,2)] {
    if hb!=hitbase {continue}
    let Some(id)=bases[start-1] else {continue};
    let o=&mut c[k][(ob as usize).min(2)];
    o[0]+=1;
    if facts.iter().any(|f|matches!(f,Input::BaseTouched{agent,base,holding_ball:false,..} if *agent==id && *base>=4)){o[1]+=1}
    if outed.contains(&id){o[2]+=1}
   }
  }
 }
 for (k,name) in ["R2 home on 1B","R1 home on 2B"].iter().enumerate() {
  for o in 0..3 { let [n,s,x]=c[k][o]; println!("{name} outs {o}: opp {n} scored {s} out {x}  taken {:.1}%  out/send {:.1}%",100.0*s as f64/n.max(1) as f64,100.0*x as f64/(s+x).max(1) as f64); }
 }
}
