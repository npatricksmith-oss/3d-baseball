// A stand-in for the score box in index.html, so its logic runs without a page.
function element() {
  const classes = new Set()
  const el = {
    attrs: {}, vars: {}, dataset: {},
    classList: {
      toggle: (name, on) => { on ? classes.add(name) : classes.delete(name) },
      contains: (name) => classes.has(name),
    },
    style: { setProperty: (name, value) => { el.vars[name] = value } },
    setAttribute: (name, value) => { el.attrs[name] = value },
  }
  return el
}

export function fakeBoard() {
  const cells = {}
  for (const selector of ['.bug-sr-score', '.bug-title', '.bug-team.away', '.bug-team.home', '.bug-inning',
    '.inning-number', '.half-top', '.half-bottom', '.score-count', '.bug-pitches', '.bases-diamond', '.bug-outs'])
    cells[selector] = element()
  for (const side of ['away', 'home']) for (const part of ['code', 'score']) {
    const el = cells[`.bug-team.${side} .team-${part}`] = element()
    el.firstElementChild = element()
  }
  const dots = [element(), element()]
  cells['.bug-outs'].querySelectorAll = () => dots
  const bases = [0, 1, 2].map((i) => Object.assign(element(), { dataset: { base: String(i) } }))
  cells['.bases-diamond'].querySelectorAll = () => bases
  const strip = { matchup: element(), last: element() }
  return {
    board: { querySelector: (selector) => cells[selector] ?? null },
    strip: { querySelector: (selector) => ({ '.bug-matchup': strip.matchup, '.last-play': strip.last })[selector] },
    text: (selector) => (cells[selector].firstElementChild ?? cells[selector]).textContent,
    cells,
    matchup: () => strip.matchup.textContent,
    last: () => strip.last.textContent,
    outs: () => dots.filter((dot) => dot.classList.contains('active')).length,
    bases: () => bases.map((base) => base.classList.contains('occupied')),
  }
}
