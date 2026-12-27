import { average, batterDay } from './scoreboard.js'
import { batterChanged } from './batter-pa.js'

// The next pitch may not exist yet while managing a live game. A fresh
// count after a real pitch ends the turn, a throw to a base need not.
export function betweenHitters(play, next, t) {
  if (t < play.duration) return false
  if (next) return batterChanged(play, next)
  const { after, lineScore, call } = play.pitch ?? {}
  if (lineScore || after?.outs === 3) return true
  return after?.balls === 0 && after.strikes === 0 && !['Pickoff', 'Time', 'Timeout'].includes(call)
}

// Use the same entrance as the announcer, even if the sound is muted.
// Give the line score or pitching change the first part of a long break.
export function walkUpIndex(plays, index, t, duration, opening, change, rate) {
  if (opening && t >= opening.at && t < -.4) return index
  const depart = change?.walkUp?.depart ?? change?.walkUpAt
  if (depart == null || t <= duration || t >= duration + change.duration) return null
  const start = change.walkUp && !change.pitchers ? depart
    : Math.max(depart, change.duration - 8.2 * Math.max(1, Math.min(2, rate)))
  if (t < duration + start || !batterChanged(plays[index], plays[index + 1])) return null
  return index + 1
}

function hitterFact(day, profile, team, actor, season, leaders, slot) {
  if (day?.hr > 1) return 'Has homered ' + day.hr + ' times today.'
  if (day?.triples) return 'Already has a triple today.'
  if (day?.doubles > 1) return 'Has hit ' + day.doubles + ' doubles today.'
  if (day?.hr) return 'Homered earlier in the game.'
  if (day?.doubles) return 'Doubled earlier in the game.'
  if (day?.bb >= 2) return 'Has drawn ' + day.bb + ' walks today.'
  if (day?.h >= 2 && day.h === day.ab) return 'Has a hit in every at-bat today.'
  if (day?.hbp) return 'Was hit by a pitch earlier today.'
  const line = leaders?.find(row => row.id === actor?.playerId)
  if (line && leaders.length > 1) {
    for (const [key, stat] of [['sb', 'steals'], ['doubles', 'doubles'], ['bb', 'walks'], ['h', 'hits'], ['r', 'runs']]) {
      if (line[key] > 1 && leaders.every(row => row === line || row[key] < line[key]))
        return 'Came in leading the club with ' + line[key] + ' ' + stat + '.'
    }
  }
  if (profile && team.length > 1) {
    const others = team.filter(p => p.id !== profile.id)
    if (others.every(p => p.age > profile.age)) return 'At ' + profile.age + ', the youngest hitter on the club.'
    if (others.every(p => p.heightM < profile.heightM)) {
      const inches = Math.round(profile.heightM / .0254)
      return 'The tallest hitter on the club at ' + Math.floor(inches / 12) + '′ ' + inches % 12 + '″.'
    }
    if (others.every(p => p.age < profile.age)) return 'At ' + profile.age + ', the oldest hitter on the club.'
  }
  if (season?.[2] >= 3) return 'A home run every ' + (season[1] / season[2]).toFixed(1) + ' at-bats this season.'
  if (day?.bb) return 'Drew a walk earlier in the game.'
  if (day?.h) return 'Singled earlier in the game.'
  const code = actor?.country
  const place = profile?.country ?? (/^[A-Z]{2}$/.test(code) && typeof Intl.DisplayNames === 'function'
    ? new Intl.DisplayNames('en', { type: 'region', fallback: 'none' }).of(code) : null)
  if (place) {
    const country = ['United States', 'Dominican Republic', 'Netherlands', 'United Kingdom', 'Bahamas'].includes(place)
      ? 'the ' + place : place
    const count = team.filter(p => p.country === place).length
    if (count === 2) return 'One of two hitters on the club from ' + country + '.'
    if (count > 2 && slot % 2) return 'One of ' + count + ' hitters on the club from ' + country + '.'
    if (profile?.age) return 'From ' + country + ', age ' + profile.age + '.'
    return 'From ' + country + '.'
  }
  if (slot === 1) return 'Leads off the batting order.'
  return slot >= 2 && slot <= 9 ? 'Bats ' + ['second', 'third', 'fourth', 'fifth', 'sixth', 'seventh', 'eighth', 'ninth'][slot - 2] + ' in the order.' : null
}

export function walkUpFor({ plays, batting, inSeason, players, seasonStats }, index) {
  const play = plays[index]
  const pitch = play?.pitch
  if (!pitch?.batter || !pitch.before) return null
  const side = pitch.before.top ? 0 : 1
  const actor = play.actors?.find(a => !a.fielding && a.id === play.batter)
  const id = actor?.playerId
  const team = players?.filter(p => p.side === side && p.batting) ?? []
  const profile = id == null ? null : team.find(p => p.id === id)
  // The incoming pitch's box already includes its result. Read only the
  // previous box, matching by player so a replacement starts fresh.
  const rows = plays[index - 1]?.pitch?.box?.teams?.[side]?.batters
  const day = (id != null && rows?.find(row => row.id === id)) || batterDay(plays, index)
  const prior = id != null && batting?.[id]
  const season = Array.isArray(prior) && prior.length === 4
    ? ['h', 'ab', 'hr', 'rbi'].map((key, i) => prior[i] + (inSeason ? day?.[key] ?? 0 : 0)) : null
  const stats = season ? [['AVG', average(season) || '—'], ['HR', season[2]], ['RBI', season[3]]]
    : day ? [['H-AB', day.h + '-' + day.ab], ['HR', day.hr], ['RBI', day.rbi], ['BB', day.bb ?? '—']] : []
  return {
    side, name: pitch.batter, position: pitch.batterPosition, number: actor?.number ?? profile?.number,
    period: season ? 'Season' : 'Today', stats,
    fact: hitterFact(day, profile, team, actor, season, seasonStats?.teams?.[side]?.batters, play.batter & 127),
  }
}

export function walkUpCard() {
  const el = (tag, ...children) => {
    const node = document.createElement(tag)
    node.append(...children)
    return node
  }
  const root = el('aside')
  root.id = 'walk-up-card'
  root.setAttribute('aria-label', 'Now batting')
  root.hidden = true
  document.body.append(root)
  let shown
  return {
    show(data, index, codes, clubs) {
      const play = index == null ? null : data.plays[index]
      if (shown === play) return
      shown = play
      const card = play && walkUpFor(data, index)
      root.hidden = !card
      if (!card) return root.replaceChildren()
      const { side, name, position, number, period, stats, fact } = card
      const club = clubs?.[side]
      const team = codes?.[side] ?? (side ? 'Home' : 'Away')
      const jersey = el('b', number == null ? team : '#' + number)
      if (club) {
        jersey.style.backgroundColor = club.color
        jersey.style.color = club.text
      }
      root.replaceChildren(
        jersey,
        el('div', el('small', ['Now batting', number == null ? null : team, position].filter(Boolean).join('  ·  ')), el('strong', name)),
        ...(stats.length ? [el('section', el('small', period), ...stats.map(([label, n]) => el('span', el('small', label), String(n))))] : []),
        ...(fact ? [el('p', fact)] : []),
      )
    },
  }
}
