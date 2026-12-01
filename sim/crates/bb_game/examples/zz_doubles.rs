use bb_game::game::Game;
use bb_game::live::choice_trace;
use bb_game::play::{FielderAttrs, base_pos};
use bb_rules::{Event, Input};
use bb_stats::scorer::Outcome;
fn main(){
 let a:Vec<String>=std::env::args().collect();
 let n:u64=a[1].parse().unwrap(); let s0:u64=a[2].parse().unwrap();
 println!("seed,play,outs,scored,out,t_secure,sec_x,sec_y,t_r3,t_r4,t_b2,first_throw_t,first_throw_base,first_through,home_throw_t,ball_home_t,b2_after_home_throw,cut_or_relay");
 for seed in s0..s0+n {
  let mut g=Game::new(seed,true).with_fielders(core::array::from_fn(FielderAttrs::average));
  loop {
   let (outs,bases)=(g.st.outs,g.st.bases);
   if bases[0].is_none(){ if g.step_pitch().is_none(){break} continue; }
   let (step,choices)=choice_trace::capture(||g.step_pitch());
   let Some(step)=step else {break};
   if !step.scorer_ruling.is_some_and(|r| r.outcome==Outcome::Hit(2)) {continue}
   let id=bases[0].unwrap(); let batter=step.batter;
   let touch=|agent:u16,b:u8| step.facts.iter().find_map(|f| match *f { Input::BaseTouched{t,agent:a,base,holding_ball:false} if a==agent && base==b => Some(t), _=>None});
   let scored=step.rules_events.iter().any(|e| matches!(*e, Event::RunScored{runner} if runner==id));
   let out=step.rules_events.iter().any(|e| matches!(*e, Event::RunnerOut{runner,..} if runner==id));
   let Some(&(t_sec,_))=step.viz.secured.first() else {continue};
   let sec_pos=step.facts.iter().find_map(|f| match *f { Input::GloveSecured{t,x,y,..} if (t-t_sec).abs()<1e-6 => Some((x,y)), _=>None}).unwrap_or((0.0,0.0));
   let throws:Vec<_>=choices.iter().filter(|c| c.action=="throw").collect();
   let ft=throws.first();
   let home=throws.iter().find(|c| c.base==4);
   let ball_home=home.and_then(|h| step.facts.iter().find_map(|f| match *f { Input::GloveSecured{t,x,y,..} if t>h.t && (x*x+y*y).sqrt()<4.0 => Some(t), _=>None}));
   let tb2=touch(batter,2);
   let after=match (home,tb2){(Some(h),Some(b))=> (b>h.t) as u8, _=>0};
   let o=|x:Option<f64>| x.map_or(String::new(),|v|format!("{v:.3}"));
   println!("{seed},{},{outs},{},{},{:.3},{:.1},{:.1},{},{},{},{},{},{},{},{},{},{}",step.play,scored as u8,out as u8,t_sec,sec_pos.0,sec_pos.1,o(touch(id,3)),o(touch(id,4)),o(tb2),o(ft.map(|c|c.t)),ft.map_or(0,|c|c.base),ft.map_or(0,|c|c.through as u8),o(home.map(|c|c.t)),o(ball_home),after, throws.len());
  }
  let _=g.finish();
 }
 let _=base_pos(1);
}
