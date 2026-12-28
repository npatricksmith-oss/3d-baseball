import { across, angle, clamp, course, ease, forward, lerp, point, receiving, turn } from './motion.js'
import { ballAt, poseAt } from './tracks.js'
import { Vector3 as V } from 'three'

// Where a runner stands still the longest beside this base from `from` on, or null. One who came
// round it can stop half a metre past it, on the side of the man who covers it (#1024).
const ELBOW_ROOM = 0.95 // between the middles of two men who stand side by side, m
function restsNear(play, bag, from) {
  let best = null
  for (const { fielding, track } of play.actors) {
    if (fielding) continue
    let since = null
    for (let t = from; t <= play.duration; t += 0.1) {
      const here = poseAt(track, t).position.setZ(0)
      const still = here.distanceTo(bag) < 1 && here.distanceTo(poseAt(track, t - 0.1).position.setZ(0)) < 0.03
      since = still ? since ?? t : null
      if (still && t - since > (best?.time ?? 0.2)) best = { time: t - since, here }
    }
  }
  return best?.here ?? null
}

// A defender backing up a base and a runner can share an exact final
// knot. Treat the bag as the inside edge of the covering stance. Only
// use this for players without a catch, throw or recorded base touch.
const covers = new WeakMap()
const LANE = 2.5
export function coveringStance(play, track, base) {
  if (covers.has(track)) return covers.get(track)
  const d = base / Math.SQRT2
  const destination = new V(...track.at(-1)[1])
  const bag = [new V(d, d), new V(0, 2 * d), new V(-d, d), new V()].find(
    (b) => b.distanceTo(destination) < 0.45,
  )
  const home = bag?.lengthSq() === 0
  const radius = home ? 0.58 : 1.03
  const outside = bag && track.findLast(([, p]) => bag.distanceTo(new V(...p)) > radius)
  const shared =
    outside &&
    play.actors.some(
      (a) =>
        !a.fielding &&
        a.track.some(([t, p]) => t > Math.max(1, outside[0]) && bag.distanceTo(new V(...p)) < 0.56),
    )
  let cover = null
  if (shared) {
    const at = outside[0] + 0.25
    const outward = bag.clone().sub(new V(0, d)).normalize()
    // A hitter who runs straight through first goes by just outside the bag,
    // so there the man covering stands on the infield side and leaves him the lane.
    const through = bag.x > 1 && play.actors.some((a) => !a.fielding && a.track.some(([t, [x, y]]) =>
      t > at && x + y > 2 * d + 1.5 && Math.abs(x - y) < 1))
    // One who comes back to first uses the line from second. Between the two lanes is room for him.
    const comesBack = through && play.actors.some((a) => !a.fielding && a.track.some(([t, [x, y]]) =>
      t > at && y - x > 0.5 && y - x < 5 && Math.abs(x + y - 2 * d) < 0.8))
    const middle = bag.clone()
    const stance = comesBack ? bag.add(new V(-0.85, 0, 0)) : bag.addScaledVector(through ? new V(-1, 1).normalize() : outward, 0.74)
    if (!home) {
      const runner = restsNear(play, middle, at)
      const off = runner && stance.clone().sub(runner)
      if (off && off.length() < ELBOW_ROOM && off.length() > 0.05) stance.addScaledVector(off.normalize(), ELBOW_ROOM - stance.distanceTo(runner))
    }
    const usual = angle(outward) + Math.PI / 2 + 0.34
    // With a throw on its way from behind his back he stands the other way round.
    const ball = play.ball?.length ? ballAt(play.ball, at + 0.3) : null
    const thrown = ball && play.catches?.some((c) => c.throwAt < at + 0.3)
    const from = thrown ? angle(ball.sub(stance)) : usual
    const other = angle(outward) - Math.PI / 2 - 0.34
    const watch = !home && !through && Math.abs(turn(0, from - usual, 1)) > 2.3 &&
      Math.abs(turn(0, from - other, 1)) < 1.2 ? other : usual
    // If it goes by, he turns with it.
    let by = watch === other ? at : Infinity
    const past = (t) => {
      const way = angle(ballAt(play.ball, t).sub(stance))
      return Math.abs(turn(0, way - usual, 1)) < Math.abs(turn(0, way - other, 1))
    }
    while (by < play.ball?.at(-1)[0] && !past(by)) by += 0.05
    if (!(by < play.ball?.at(-1)[0])) by = Infinity
    const last = course(track, at - 0.49, 0.486)?.heading ?? watch
    let end = turn(last, watch, 1)
    if (watch === other && Math.abs(end - last) > 2.3) {
      // To turn his back on the infield he goes round either way. He turns back
      // the way he came, not on round in a full circle.
      const ways = []
      for (let t = track[0][0]; t < at - 0.49; t += 0.1) ways.push(course(track, t, 0.486).heading)
      const spread = (to) => Math.max(to, last, ...ways) - Math.min(to, last, ...ways)
      const back = end - 2 * Math.PI * Math.sign(end - last)
      if (spread(back) < spread(end)) end = back
    }
    // Once no runner needs the lane past the bag any more, he turns with the
    // ball as any man standing still does. The catcher has the plate in front of
    // him and the throw to wait for, so he watches the ball all the time.
    const settled = home ? at + 0.2 : Math.max(at + 0.2, ...play.actors.filter((a) => !a.fielding).map((a) => {
      // A runner who has stopped on the bag is done with it too.
      const last = a.track.findLastIndex(([when, p], i) => i && bag.distanceTo(new V(...p)) < LANE &&
        new V(...p).distanceTo(new V(...a.track[i - 1][1])) > 0.3 * (when - a.track[i - 1][0]))
      return last < 0 ? -Infinity : a.track[last][0] + 0.4
    }))
    // How far round he has come already since he stood ready for the pitch.
    const run = course(track, at - 0.49, 0.486)
    const ready = angle(new V(...track[0][1]).negate())
    const wound = run ? end - run.first + turn(ready, run.first, 1) - ready : 0
    cover = {
      brace: (t) => ease(t, at - 0.67, at + 0.08),
      facing(t) {
        const approach = course(track, Math.min(t, at - 0.36), 0.486)?.heading ?? end
        const set = lerp(approach, end, ease(t, at - 0.7, at + 0.18)) + turn(0, usual - watch, 1) * ease(t, by - 0.15, by + 0.55)
        const now = t > settled ? course(track, t, 0.486)?.heading : null
        if (now == null) return set
        const then = course(track, settled, 0.486).heading
        // With the ball behind him he turns back the way he came, not on
        // round in a full circle.
        let to = turn(end, then, 1)
        if (Math.abs(to - end) > 2.3 && (to - end) * wound > 0) to -= 2 * Math.PI * Math.sign(wound)
        // A long way round takes longer: his shoes have to go round with him.
        const turns = Math.max(0.5, 0.35 * Math.abs(to - end))
        return lerp(set, now + to - then, ease(t, settled, settled + turns))
      },
      center(t) {
        const root = poseAt(track, t).position
        const step = stance.clone().sub(root).clampLength(0, 0.77)
        return root.addScaledVector(step, this.brace(t))
      },
    }
  }
  covers.set(track, cover)
  return cover
}

// For a set stretch, turn on the approach, put the throwing-side
// cleat on the bag, then stride out with the glove. A moving relay
// or a carry onto the bag has different steps after the catch.
const stretches = new WeakMap()
// When each foot swings to its place for a man still running in, in s from the catch.
const RUSH = { glove: [-0.27, -0.02], bag: [-0.32, -0.08] }
// How long before the usual step a first baseman takes a long one, in s. Read from
// video of a stretch for a close play (MOTION-REFERENCES.md).
const EARLY = 0.15
// The quickest turn at second base with room for his two steps. The game lets
// him throw 0.45 s after the catch, and sooner if the feed was slow.
const PIVOT_MIN_S = 0.26
// He makes the turn from the bag if he is on it at the catch and about there
// as he lets go or right after it, in metres. The recording often takes him off
// it with the throw. One who comes across it on the run can be back on it by then.
const PIVOT_M = [0.15, 0.3]
// How long after the catch he comes up from his stretch and off the bag. On film a man is
// upright after about 0.7 s, and his feet are still well apart (MOTION-REFERENCES.md).
export const COMES_UP_S = [0.1, 0.58]
// After the longest ones his chest comes up first, over feet that stay where they are. Votto
// still has his foot at the bag 0.45 s after the catch (MOTION-REFERENCES.md).
// A man who runs in with the ball at once does not wait for that.
export const comesUp = (event) => {
  const { at, actor: { track } } = event
  const gone = poseAt(track, at + 0.9).position.distanceTo(poseAt(track, at).position)
  const long = ease(event.stretchDistance, 1.25, 1.7) * (1 - ease(gone, 0.5, 1.1))
  const late = 0.32 * long
  return { long, late, times: COMES_UP_S.map((s) => s + late) }
}
export function receivingStance(event) {
  if (!event?.bag || event.reachOnly || event.touches?.length) return null
  if (stretches.has(event)) return stretches.get(event)
  const { actor, at, bag } = event
  const track = actor.track
  const center = (t) => poseAt(track, t).position
  const relay =
    event.throwAt != null &&
    event.target &&
    event.throwAt - at >= PIVOT_MIN_S &&
    center(at).distanceTo(bag) < PIVOT_M[0] &&
    [0, 0.32].some((s) => center(event.throwAt + s).distanceTo(bag) < PIVOT_M[1])
  // A toss directly over the bag keeps the ordinary square plant.
  // A high throw can be within normal reach. The force still needs a
  // planted cleat and a step away from the runner after the catch.
  // At any base, not only first.
  const stepThrough = event.stretchDistance > 0.25 && event.throwAt == null && !event.tags?.length &&
    !event.diving && center(at).distanceTo(bag) < 0.45 && center(at + 0.6).distanceTo(bag) < 0.9
  // A man who runs in and on past the bag touches it in stride.
  const inward = center(at - 0.36).distanceTo(bag)
  const through = inward > 1.2 && center(at + 0.6).distanceTo(bag) > 0.9
  if (!relay && !stepThrough && (through || event.throwAt != null || !(event.stretchDistance > 1.1))) {
    stretches.set(event, null)
    return null
  }
  const incoming = angle(event.facing)
  const end = receiving(track, at, incoming, course(track, at - 0.98)?.heading ?? incoming)
  // Players still running into position take the last two steps later.
  const late = ease(center(at - 0.56).distanceTo(bag), 0.27, 0.79)
  const delay = 0.105 * late
  // Still two or three strides away as the ball comes, he has no time to set
  // up first. He runs until each foot can reach the place where it is to stand.
  const rush = relay ? ease(inward, 0.25, 0.8) : ease(inward, 1, 1.6)
  const ready = center(at - 0.467 + delay)
    .sub(bag)
    .addScaledVector(forward(incoming), 0.206 * late)
  const length = ease(event.stretchDistance, 1.1, 2.1)
  // On a long stretch the lead foot is down well before the ball comes. Then his
  // weight goes out over it, and his chest and glove last. One who only just gets
  // to the bag has no time for that.
  const early = relay ? 0 : (1 - late) * (1 - rush)
  const soon = EARLY * length * early
  // Get the lead foot out before the torso reaches full extension.
  const short = stepThrough ? 1 - ease(event.stretchDistance, 1.05, 1.7) : 0
  // Step out long and low, but stay taller over a shorter step for a
  // throw above the shoulders. The leg cannot reach that far from there.
  const tall = ease(event.height, 1.5, 1.7)
  const strideLength = 0.532 + 0.664 *
    ease(event.stretchDistance, lerp(0.7, 1.1, tall), lerp(1.55, 1.85, tall)) +
    // With the time to set it he goes out as far as his legs open.
    (stepThrough ? 0.21 * early * ease(event.stretchDistance, 1.4, 1.75) : 0)
  // His legs open to the glove side too: the front foot comes down outside the line
  // of the ball, not straight ahead of the other one.
  const wide = stepThrough ? 0.14 * early * length : 0
  // A low stretch rolls the heel right up. Start the studs farther
  // back so that the tip of the boot still presses on the bag.
  const edge = (0.125 - 0.182 * (1 - ease(event.height, 0.83, 1.29))) * length
  const leave = center(at + 0.81)
    .sub(bag)
    .clampLength(0, 0.47)
  const carry = event.terminal || relay ? 0 : ease(leave.length(), 0.07, 0.18)
  const lateral = leave.dot(across(incoming))
  // For a throw right over the bag, open the step toward the infield.
  // The shoulders can still face the incoming ball independently.
  const mound = angle(new V(-bag.x, 18.44 - bag.y, 0))
  // Throws from near home come straight down the running lane. Open
  // the stride into fair ground so the runner can pass the planted leg.
  // Only first base has that lane. Elsewhere step straight at the throw.
  const open = event.base === 1 ? turn(incoming, Math.PI / 4, 1) - incoming : 0
  const square = short * (1 - ease(event.stretchDistance, 0.85, 1.1))
  const room = stepThrough ? clamp(open - 0.6, 0, 0.65) * (1 - ease(open, 1.3, 1.6)) : 0
  const turnIn = square * clamp(open, -0.55, 1)
  const stepHeading = incoming + (room ? Math.max(room, turnIn) : turnIn)
  const gloveWidth = 0.299
  // He takes the ball in front of his chest. When it comes in over the
  // bag or behind it, that puts his body behind the bag. Set the free
  // foot back under him instead of stepping out and leaning away.
  const body = event.point.clone().sub(bag).dot(forward(incoming)) - 0.39
  const ahead = strideLength * Math.cos(stepHeading - incoming)
  const under = forward(incoming).multiplyScalar(stepThrough ? clamp(body + 0.4 - ahead, -1.1, 0) : 0)
  // At first the hitter runs straight through the bag. On a throw close
  // to it, take the free foot to the infield side and leave him the lane.
  const infield = stepThrough && event.base === 1 ? new V(-1, 1, 0).normalize() : null
  // He does the same however far he stretches down the line for a throw
  // that comes up the lane, where the hitter is running at him.
  const upLane = infield ? ease(forward(incoming).dot(new V(-1, -1, 0).normalize()), 0.9, 0.98) : 0
  const aside = Math.max(short, upLane)
  // How far his body is on the hitter's side of the bag, from 0 to 1.
  let near = 0
  if (infield) {
    const land = point(bag, stepHeading, -(event.throwingSide ?? 1) * (0.174 + wide), strideLength, 0).add(under).sub(bag)
    // A ball on the hitter's side of the bag takes his body there too. A foot far out
    // on the other side would make him bend over backwards.
    const over = event.point.clone().sub(bag).addScaledVector(forward(incoming), -0.39).dot(infield)
    near = 1 - ease(over, -0.4, -0.1)
    under.addScaledVector(infield, aside * Math.max(0, lerp(0.5, 0.2, near) - land.dot(infield)))
  }
  // After a force the back foot still comes well clear of the bag. Go
  // off its front or back, not far out to the side: that would leave his
  // feet too wide apart and his knees falling in.
  const clearOf = (print) => {
    const from = print.clone().sub(bag).setZ(0)
    if (from.length() >= 0.42) return print
    const ahead = forward(stepHeading)
    const out = across(stepHeading)
    const wide = clamp(from.setLength(0.42).dot(out), -0.23, 0.23)
    const deep = Math.sqrt(0.42 ** 2 - wide ** 2) * (from.dot(ahead) < -0.05 ? -1 : 1)
    return bag.clone().addScaledVector(out, wide).addScaledVector(ahead, deep).setZ(print.z)
  }
  const straddle = relay ? onTheEdge(event, incoming, center(at)) : null
  const plan = {
    early,
    stepThrough,
    infield,
    stepHeading,
    short,
    aside,
    near,
    mound,
    straddle,
    pivot: relay && (straddle
      ? (dt, side, glove) => straddle.foot(dt, side, glove)
      : (dt, side, glove, depth) => doublePlay(event, incoming, dt, side, glove, depth)),
    center,
    brace: (t) => ease(t, at - 1.04, at - 0.56),
    facing(t) {
      return lerp(course(track, t, 0.45)?.heading ?? end, end, ease(t, at - 1.15, at - 0.49))
    },
    // After the force, take the back foot off first. Leaving it
    // pinned under the next step would cross the ankles.
    anchor(side, dt) {
      if (stepThrough) {
        const u = ease(dt, ...comesUp(event).times)
        const ankle = point(bag, incoming, side * 0.063, edge, 0.092)
        // He stops with his feet still apart. The longer the stretch, the farther behind.
        const behind = lerp(0.09, 0.42, ease(strideLength, 0.7, 1.2))
        ankle.lerp(clearOf(point(bag, stepHeading, side * 0.2, strideLength - behind, 0.092).add(under)), u)
        ankle.z += 0.14 * Math.sin(Math.PI * u)
        return ankle
      }
      const step = carry * ease(dt, 0.324, 0.543)
      // The glove foot is still planted on the other side.
      // Leave at least 0.21 m between the prints on a sideways exit.
      const width = Math.max(0.211, 0.21 - gloveWidth - side * lateral)
      const land = point(bag, incoming, side * width, -0.169, 0.092).add(leave)
      const ankle = point(bag, incoming, side * 0.063, edge, 0.092).lerp(land, step)
      ankle.z += 0.145 * Math.sin(Math.PI * step)
      return ankle
    },
    plant(dt, glove) {
      const [from, to] = glove ? [-0.83, -0.569] : [-0.565, -0.365]
      const [start, land] = glove ? RUSH.glove : RUSH.bag
      return ease(dt, lerp(from + delay - soon, start, rush), lerp(to + delay - soon, land, rush))
    },
    stride(dt, side) {
      const out = ease(dt, lerp(-0.365 + 0.085 * late - soon, -0.6, rush), lerp(-0.046 - soon, -0.4, rush))
      const back = event.terminal || stepThrough ? 0 : ease(dt, 0.049, 0.311)
      const stride = out - back
      const settle = stepThrough ? 0 : carry * ease(dt, 0.547, 0.758)
      return point(
        bag,
        stepHeading,
        side * (gloveWidth - (0.125 - wide) * stride - 0.068 * settle),
        strideLength * stride - 0.148 * back,
        0.092 + 0.156 * Math.sin(Math.PI * stride) + 0.108 * Math.sin(Math.PI * settle),
      )
        .addScaledVector(ready, 1 - out)
        .addScaledVector(leave, settle)
        .addScaledVector(under, stride)
    },
  }
  stretches.set(event, plan)
  return plan
}

// A man who opens to his glove side for the throw, as a second baseman does with a
// feed from the left side of the infield, waits behind the bag and not on it: his glove-side
// foot on its near edge, the other one wide behind him. He turns on that back foot and
// steps to the target with the front one. Read from video (MOTION-REFERENCES.md).
const EDGE = {
  opens: [0.7, 2.5], // rad from the feed to the target
  low: 0.6, // he bends down between his knees for a feed lower than this
  behind: 0.33, // the hips from the ball, in metres like all below
  over: 0.12, // and to the throwing side
  front: [0.29, 0.1], // the foot on the bag from the hips: to the side, ahead
  back: [0.36, -0.03],
  reach: 0.28, // from the middle of the bag to its corners, less the edge of the shoe
  clear: 0.46,
  release: [0.5, -0.34], // the hips behind the ball as he lets go, and to the side of it
  stride: 0.27,
  push: 0.36,
  near: [0.4, 0.52], // the back foot stays if it is this near to where he pushes off
}
function onTheEdge(event, incoming, root) {
  const side = event.throwingSide ?? 1
  const aim = turn(incoming, angle(event.target), 1)
  const opens = (incoming - aim) * side
  if (opens < EDGE.opens[0] || opens > EDGE.opens[1] || !event.releasePoint || event.height < EDGE.low) return null
  const { bag } = event
  const span = event.throwAt - event.at
  const at = (from, heading, wide, ahead) => from.clone()
    .addScaledVector(across(heading), side * wide).addScaledVector(forward(heading), ahead).setZ(0.092)
  // For a ball well in front of him he reaches. His hips do not go out to it.
  const ahead = Math.min(-EDGE.behind, root.clone().sub(event.point).dot(forward(incoming)))
  const hips = at(event.point, incoming, EDGE.over, ahead)
  // Without this stance they are behind the ball, but straight over his recorded spot.
  const usual = at(hips, incoming, side * root.clone().sub(hips).dot(across(incoming)), 0)
  // The nearest place on the bag, whose corners are on the lines from home to second and first to third.
  const front = at(hips, incoming, -EDGE.front[0], EDGE.front[1])
  const off = front.clone().sub(bag)
  const past = Math.max(0, Math.abs(off.x) + Math.abs(off.y) - EDGE.reach) / 2
  const on = front.clone()
  on.x -= Math.sign(off.x) * Math.min(past, Math.abs(off.x))
  on.y -= Math.sign(off.y) * Math.min(past, Math.abs(off.y))
  // Past a corner, that corner.
  on.sub(bag).setZ(0).multiplyScalar(Math.min(1, EDGE.reach / Math.max(1e-6, Math.abs(on.x) + Math.abs(on.y)))).add(bag).setZ(0.092)
  hips.add(on).sub(front)
  const back = at(hips, incoming, EDGE.back[0], EDGE.back[1])
  const lets = at(event.releasePoint, aim, EDGE.release[1], -EDGE.release[0])
  const stride = at(lets, aim, -0.17, EDGE.stride)
  // It comes down on the dirt, clear of the bag.
  const [x, y] = [stride.x - bag.x, stride.y - bag.y]
  const onto = Math.max(0, EDGE.clear - Math.abs(x) - Math.abs(y)) / 2
  stride.x += Math.sign(x) * onto
  stride.y += Math.sign(y) * onto
  const push = at(lets, aim, 0.1, -EDGE.push)
  const steps = ease(push.distanceTo(back), ...EDGE.near)
  push.lerp(back, 1 - steps)
  return {
    shift: hips.sub(usual).setZ(0),
    foot(dt, _, glove) {
      const u = dt / span
      if (glove) {
        const step = ease(u, lerp(0.2, 0.47, steps), lerp(0.6, 0.84, steps))
        const ankle = on.clone().lerp(stride, step)
        ankle.z += 0.11 * Math.sin(Math.PI * step)
        return { ankle, toe: lerp(incoming - side * 0.25, aim - side * 0.05, step) }
      }
      // A short step takes less time: it is down before the glove foot goes.
      const step = ease(u, 0.08, lerp(0.2, 0.46, steps))
      const release = dt - span
      const kick = ease(release, 0.02, 0.24)
      const land = ease(release, 0.24, 0.46)
      const ankle = back.clone().lerp(push, step).lerp(at(lets, aim, 0.22, 0.42), kick)
      ankle.z += 0.12 * steps * Math.sin(Math.PI * step) + 0.2 * (kick - land)
      // He is up on the toes of it as the ball goes.
      return { ankle, heel: 0.8 * ease(release, -0.12, 0.02) * (1 - land), toe: lerp(incoming + side * 0.3, aim + side * lerp(1.25, 0.3, kick), ease(u, 0.1, 0.5)) }
    },
  }
}

// Changing the lead foot twice keeps the ball-side cleat at the bag
// until the catch, and puts the weight over the front leg at release.
function doublePlay(event, incoming, dt, side, glove, depth) {
  const pivot = event.throwAt - event.at
  const aim = turn(incoming, angle(event.target), 1)
  const f = (heading, width, stride) => point(event.bag, heading, side * width, stride, 0.092)
  const mid = lerp(incoming, aim, 0.49)
  const u = dt / pivot
  const release = dt - pivot
  // Three steps do not fit between the catch and a quick throw. He then takes
  // the first one as the ball comes, with his other foot on the bag.
  const quick = 1 - ease(pivot, 0.35, 0.5)
  const step = ([from, to], [soon, by]) => ease(u, lerp(from, soon, quick), lerp(to, by, quick))
  if (glove) {
    const gather = step([0.043, 0.327], [-0.3, 0.1])
    const drive = step([0.613, 0.86], [0.47, 0.79])
    const ankle = f(incoming, 0.435, 0.047)
      .lerp(f(mid, 0.276, -0.035), gather)
      .lerp(f(aim, 0.21, 0.322 - depth), drive)
    ankle.z += 0.152 * Math.sin(Math.PI * (gather - drive))
    return { ankle, toe: lerp(lerp(incoming, mid, gather), aim, drive) + side * 0.13 }
  }
  const turnStep = step([0.329, 0.607], [0.1, 0.46])
  const kick = ease(release, -0.034, 0.167)
  const land = ease(release, 0.167, 0.408)
  const ankle = f(incoming, 0.063, 0)
    .lerp(f(aim, 0.207, -0.235 - depth * 0.737), turnStep)
    .lerp(f(aim, 0.261, 0.107 - depth * 0.281), kick)
  ankle.z += 0.174 * Math.sin(Math.PI * turnStep) + 0.235 * (kick - land)
  return { ankle, toe: lerp(incoming + side * 0.62, aim + side * 0.32, turnStep) }
}
