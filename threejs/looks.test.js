import assert from 'node:assert/strict'
import { statSync } from 'node:fs'
import test from 'node:test'
import { Color } from 'three'
import { dugoutRoster } from './dugouts.js'
import { lookFrom } from './looks.js'
import { playerFacts } from './league-stats.js'
import { profile } from './profiles.js'

const COUNTRIES = ['US', 'CA', 'AU', 'DO', 'VE', 'CU', 'PR', 'MX', 'PA', 'CO', 'JP', 'KR']
const crowd = (code, count = 3000) => Array.from({ length: count }, (_, id) => lookFrom(id, code))
const light = (skin) => new Color(skin).getHSL({}).l

test('every country gives finished looks, and each has more than a few', () => {
  for (const code of COUNTRIES) {
    const looks = crowd(code)
    for (const { face, skin, hair, beard, jaw, features } of looks) {
      assert.ok(Number.isInteger(face) && statSync(`public/models/skin${face}.webp`).size > 0)
      assert.match(skin, /^#[0-9a-f]{6}$/)
      assert.match(hair, /^#[0-9a-f]{6}$/)
      assert.ok(['beard', 'none', 'goatee', 'stubble', 'moustache'].includes(beard))
      assert.ok(jaw >= 0.93 && jaw <= 1.12)
      assert.ok(features.length === 4 && features.every((x) => x >= -1 && x <= 1))
    }
    assert.ok(new Set(looks.map((x) => x.face)).size >= 3, code)
    assert.ok(new Set(looks.map((x) => x.skin)).size > 100, code)
  }
})

test('skin tones follow the measured mean and spread of a country', () => {
  // Telles and Flores 2013, Table 1. Cutting the tones off at 1 and 11 narrows the spread a little.
  const measured = { DO: [5, 1.8], VE: [4.4, 1.7], MX: [4.1, 1.5], PA: [5, 2], CO: [4.1, 1.4] }
  for (const [code, [mean, spread]] of Object.entries(measured)) {
    const tones = crowd(code, 20000).map((x) => x.tone)
    const average = tones.reduce((a, b) => a + b) / tones.length
    const deviation = Math.sqrt(tones.reduce((a, b) => a + (b - average) ** 2, 0) / tones.length)
    assert.ok(Math.abs(average - mean) < 0.12, `${code} ${average}`)
    assert.ok(Math.abs(deviation - spread) < 0.2, `${code} ${deviation}`)
  }
  // A higher tone is a darker shade.
  const byTone = crowd('PA').sort((a, b) => a.tone - b.tone)
  for (let i = 1; i < byTone.length; i++) assert.ok(light(byTone[i].skin) <= light(byTone[i - 1].skin) + 0.004)
})

test('a player keeps his look in every role, and his neighbours have others', () => {
  for (const country of COUNTRIES) {
    for (let playerId = 1; playerId < 60; playerId++) {
      const { face, skin, hair, features } = profile({ id: 0x80 | 6, fielding: true, playerId, country })
      const again = profile({ id: 0x100 | 3, playerId, country })
      assert.deepEqual([again.face, again.skin, again.hair, again.features], [face, skin, hair, features])
      const next = profile({ id: 0x80 | 7, fielding: true, playerId: playerId + 1, country })
      assert.notDeepEqual(next.features, features)
    }
  }
})

test('the dugout draws a player with the look he has on the field', () => {
  const players = [1, 2, 3].map((slot) => ({ id: slot, playerId: 500 + slot, number: slot, country: COUNTRIES[3 * slot] }))
  const [away] = dugoutRoster([{ actors: players }]).teams ?? []
  const bench = (away?.lineup ?? []).filter((x) => x.playerId != null)
  assert.ok(bench.length > 0)
  for (const man of bench) {
    const same = players.find((p) => p.playerId === man.playerId)
    assert.equal(man.country, same.country)
    assert.equal(profile(man).skin, profile(same).skin)
  }
})

test('without a known country a player keeps the look he always had', () => {
  assert.equal(lookFrom(12, undefined), null)
  assert.equal(lookFrom(undefined, 'US'), null)
  for (const code of ['ZZ', 'constructor', '', 7]) assert.equal(lookFrom(12, code), null)
  const old = profile({ id: 5, fielding: true, playerId: 12 })
  assert.equal(profile({ id: 5, fielding: true, playerId: 12, country: 'ZZ' }).skin, old.skin)
  assert.equal(old.features, undefined)
})

test('a player card says where he is from', () => {
  assert.deepEqual(playerFacts({ club: 'Alphas', position: 'C', age: 20, country: 'Venezuela' }),
    ['Alphas', 'C', 'From Venezuela', 'Age 20'])
  assert.ok(playerFacts({ club: null, retired: 7, position: 'SS', country: 'United States' }).includes('From the United States'))
  assert.deepEqual(playerFacts({ club: null, position: 'C', country: null }), ['Free agent', 'C'])
})
