import { knowRoom } from './moment.js'

// The plays with a runner who dives back are few, and known as soon as a game is
// loaded. Find the room for the men at the bag then, in a worker, so that the
// play starts at once when its turn comes. Without a worker, or before it is
// done, moment.js does it when the play is chosen.
let worker = null
export function findRoomAhead({ plays, park }) {
  worker?.terminate()
  worker = null
  const jobs = plays.flatMap((play, i) => (play.divesBack?.length ? [{ i, play, next: plays[i + 1] ?? null }] : []))
  if (!jobs.length || typeof Worker === 'undefined') return
  try {
    const mine = worker = new Worker(new URL('./room-worker.js', import.meta.url), { type: 'module' })
    mine.onmessage = ({ data: { i, room } }) => {
      knowRoom(plays[i], plays[i + 1] ?? null, room)
      if (i === jobs.at(-1).i) mine.terminate()
    }
    mine.onerror = (event) => event.preventDefault()
    mine.postMessage({ park, jobs })
  } catch {
    worker = null
  }
}
