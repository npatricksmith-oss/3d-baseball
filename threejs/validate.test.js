import test from 'node:test'
import assert from 'node:assert/strict'
import { exportReplay, savedPlays } from './replay-fixtures.js'
import { md5Hex, parseReplayText, sha256Hex, validateReplay } from './validate.js'

function clone(value) {
  return structuredClone(value)
}

test('md5Hex matches RFC 1321 test vectors and sha256Hex produces 64-char hex', async () => {
  assert.equal(md5Hex(''), 'd41d8cd98f00b204e9800998ecf8427e')
  assert.equal(md5Hex('abc'), '900150983cd24fb0d6963f7d28e17f72')
  assert.equal(md5Hex('message digest'), 'f96b697d7cb7938d525a2f31aaf161d0')

  const digest = await sha256Hex('abc')
  assert.equal(digest, 'ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad')
})

test('real exported replays and savedPlays fixtures pass validation cleanly', async () => {
  const reel = exportReplay(1)
  const inning = exportReplay(1, 1)
  assert.ok(reel.plays.length > 0)
  assert.ok(inning.plays.length > 0)
  assert.ok(savedPlays.pickoffs.length > 0 && savedPlays.feeds.length > 0)

  const reelResult = await validateReplay(reel)
  assert.deepEqual(reelResult, { ok: true, errors: [], warnings: [] })

  const inningResult = await validateReplay(inning)
  assert.deepEqual(inningResult, { ok: true, errors: [], warnings: [] })

  const savedPickoffs = await validateReplay({
    park: inning.park,
    seed: 1,
    plays: savedPlays.pickoffs,
  })
  assert.equal(savedPickoffs.ok, true, savedPickoffs.errors.join('; '))
  assert.equal(savedPickoffs.errors.length, 0)

  const savedFeeds = await validateReplay({
    park: inning.park,
    seed: 1,
    plays: savedPlays.feeds,
  })
  assert.equal(savedFeeds.ok, true, savedFeeds.errors.join('; '))
  assert.equal(savedFeeds.errors.length, 0)
})

test('parseReplayText rejects empty, malformed, and non-object JSON in plain English', async () => {
  for (const bad of ['', '   ', '{broken', '[]', '"text"', '42']) {
    const res = await parseReplayText(bad)
    assert.equal(res.ok, false)
    assert.equal(res.data, null)
    assert.ok(res.errors.length > 0)
  }
})

test('validateReplay enforces supported format version', async () => {
  const base = exportReplay(1)
  for (const field of ['schemaVersion', 'formatVersion', 'version']) {
    assert.equal((await validateReplay({ ...clone(base), [field]: 1 })).ok, true)
    assert.equal((await validateReplay({ ...clone(base), [field]: '1.4' })).ok, true)
    const bad = await validateReplay({ ...clone(base), [field]: 2 })
    assert.equal(bad.ok, false)
    assert.ok(bad.errors.some((e) => e.includes('format version')))
    const unreadable = await validateReplay({ ...clone(base), [field]: 'future' })
    assert.equal(unreadable.ok, false)
  }
})

test('validateReplay rejects missing park, empty plays, and bad play numbers', async () => {
  const base = exportReplay(1)

  const noPark = clone(base)
  delete noPark.park
  assert.equal((await validateReplay(noPark)).ok, false)

  const badPark = clone(base)
  badPark.park.base = -1
  badPark.park.rubber = NaN
  badPark.park.fence = [[0, 100], [10, NaN]]
  const parkRes = await validateReplay(badPark)
  assert.equal(parkRes.ok, false)
  assert.ok(parkRes.errors.length >= 3)

  const emptyPlays = await validateReplay({ ...clone(base), plays: [] })
  assert.equal(emptyPlays.ok, false)

  const missingIdx = clone(base)
  missingIdx.plays[0].index = null
  assert.equal((await validateReplay(missingIdx)).ok, false)

  const negIdx = clone(base)
  negIdx.plays[0].index = -3
  assert.equal((await validateReplay(negIdx)).ok, false)

  const dupIdx = clone(base)
  dupIdx.plays[1].index = dupIdx.plays[0].index
  const dupRes = await validateReplay(dupIdx)
  assert.equal(dupRes.ok, false)
  assert.ok(dupRes.errors.some((e) => e.includes('Duplicate play number')))

  const wrongExpected = await validateReplay(base, { expectedPlay: 9999 })
  assert.equal(wrongExpected.ok, false)
  assert.ok(wrongExpected.errors.some((e) => e.includes('9999')))
})

test('validateReplay rejects invalid durations, empty tracks, and non-finite coordinates', async () => {
  const base = exportReplay(1)

  for (const dur of [0, -1, 120.5, NaN, Infinity]) {
    const copy = clone(base)
    copy.plays[0].duration = dur
    const res = await validateReplay(copy)
    assert.equal(res.ok, false, `expected duration ${dur} to fail`)
  }

  const noBall = clone(base)
  noBall.plays[0].ball = []
  assert.equal((await validateReplay(noBall)).ok, false)

  const badBallPos = clone(base)
  badBallPos.plays[0].ball[0][1][2] = NaN
  assert.equal((await validateReplay(badBallPos)).ok, false)

  const badBallVel = clone(base)
  badBallVel.plays[0].ball[0][2][0] = Infinity
  assert.equal((await validateReplay(badBallVel)).ok, false)

  const noActors = clone(base)
  noActors.plays[0].actors = []
  assert.equal((await validateReplay(noActors)).ok, false)

  const badActorPos = clone(base)
  badActorPos.plays[0].actors[0].track[0][1][1] = NaN
  assert.equal((await validateReplay(badActorPos)).ok, false)

  const badActorTrack = clone(base)
  badActorTrack.plays[0].actors[0].track = []
  assert.equal((await validateReplay(badActorTrack)).ok, false)
})

test('validateReplay verifies SHA-256 and MD5 checksums when present', async () => {
  const base = exportReplay(1)
  const raw = JSON.stringify(base)
  const expectedSha = await sha256Hex(raw)
  const expectedMd5 = md5Hex(raw)

  assert.equal((await parseReplayText(raw, { expectedChecksum: expectedSha })).ok, true)
  assert.equal((await parseReplayText(raw, { expectedChecksum: expectedMd5 })).ok, true)
  assert.equal((await validateReplay(base, { expectedChecksum: expectedSha })).ok, true)

  const badExpected = await parseReplayText(raw, { expectedChecksum: '0'.repeat(64) })
  assert.equal(badExpected.ok, false)
  assert.ok(badExpected.errors.some((e) => e.includes('checksum mismatch')))

  // Embedded sha256 and MD5 checksum over the recording without the checksum key.
  const withSha = { ...clone(base), sha256: expectedSha }
  assert.equal((await validateReplay(withSha)).ok, true)
  const tamperedSha = { ...withSha, seed: 999 }
  assert.equal((await validateReplay(tamperedSha)).ok, false)

  const withMd5 = { ...clone(base), checksum: expectedMd5 }
  assert.equal((await validateReplay(withMd5)).ok, true)
  const tamperedMd5 = { ...withMd5, seed: 999 }
  assert.equal((await validateReplay(tamperedMd5)).ok, false)

  // timeline_md5 bound to raw timeline bytes.
  const bytes = new Uint8Array([1, 2, 3, 4, 5])
  const tlMd5 = md5Hex(bytes)
  const withTl = clone(base)
  withTl.plays[0].timeline_md5 = tlMd5
  withTl.plays[0].timelineBytes = bytes
  assert.equal((await validateReplay(withTl)).ok, true)

  const badTl = clone(withTl)
  badTl.plays[0].timelineBytes = new Uint8Array([1, 2, 3, 4, 9])
  const tlRes = await validateReplay(badTl)
  assert.equal(tlRes.ok, false)
  assert.ok(tlRes.errors.some((e) => e.includes('timeline_md5')))

  const malformed = { ...clone(base), checksum: 'not-hex' }
  assert.equal((await validateReplay(malformed)).ok, false)
})

test('validateReplay warns without blocking on older saves missing scenery, heights, names, or uniforms', async () => {
  const inning = exportReplay(1, 1)
  const old = clone(inning)
  delete old.park.foulWalls
  delete old.park.heights
  old.game = 1
  old.plays[0].pitch.batter = ''
  delete old.plays[0].pitch.after

  const res = await validateReplay(old)
  assert.equal(res.ok, true, res.errors.join('; '))
  assert.ok(res.warnings.some((w) => w.includes('foul-wall')))
  assert.ok(res.warnings.some((w) => w.includes('fence-height')))
  assert.ok(res.warnings.some((w) => w.includes('player names')))
  assert.ok(res.warnings.some((w) => w.includes('scoreboard state')))
  assert.ok(res.warnings.some((w) => w.includes('uniform colors')))
})
