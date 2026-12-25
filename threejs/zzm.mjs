import { momentAt, stagedPlay } from './moment.js'
import { wholeGame } from './replay-fixtures.js'
import { review } from './review.js'
let jump=0,duck=0,n=0,sumdz=0; const big=[]
for (const g of [2,5]) { const { park, plays } = wholeGame(g)
for (let i=0;i<plays.length;i++){ if(!plays[i].pitch||!(g===2&&plays[i].index===255)&&i%3) continue
 const play=stagedPlay(plays[i],park,plays[i+1]),info=review(play); if(!info.batting||info.batting.take)continue
 const h=play.actors.find(a=>a.id===play.batter); let last,d=0,lowest=9;const b=info.batting
 for(let t=b.launch-0.1;t<b.finish+0.35;t+=1/60){const p=momentAt(play,t,info,park).poseOf(h);if(last)d=Math.max(d,p.neck.distanceTo(last.neck));last=p;if(t<b.contact)lowest=Math.min(lowest,p.neck.z)}
 n++;jump=Math.max(jump,d);sumdz+=lowest; if(d>0.11)big.push(plays[i].index+':'+d.toFixed(3))}}
console.log(process.argv[2],n,'max',jump.toFixed(3),'mean lowest neck',(sumdz/n).toFixed(4),'over .11:',big.length,big.slice(0,12).join(' '))
