import { findRoom } from './moment.js'

// See room-ahead.js.
self.onmessage = ({ data: { park, jobs } }) => {
  for (const { i, play, next } of jobs) self.postMessage({ i, room: findRoom(play, park, next) })
}
