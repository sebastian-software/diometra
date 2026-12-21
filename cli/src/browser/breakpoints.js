// Chrome's computedLength discards fractional pixels and CDP sometimes
// supplies only the upper expression of a chained range. Keep the whole rule.
function (queries) {
  const edges = new Map()
  // Media-relative font units use the browser's initial font size. They are
  // independent of the site's html style. Calibrate with the actual viewport.
  let initial
  function mediaEm() {
    if (initial) return initial
    let low = 0, high = innerWidth
    for (let n = 0; n < 36; n++) {
      const mid = (low + high) / 2
      if (matchMedia('(min-width: ' + mid + 'em)').matches) low = mid
      else high = mid
    }
    initial = Math.round(innerWidth / low * 1000) / 1000
    return initial
  }
  function add(at, query) {
    if (!Number.isInteger(at) || at < 2 || at > 8192) return
    if (!edges.has(at)) edges.set(at, new Set())
    edges.get(at).add(query)
  }
  function bound(op, value, query) {
    const m = /^(\d*\.?\d+)(px|em|rem)$/.exec(value)
    if (!m) return
    const px = Number(m[1]) * (m[2] === 'px' ? 1 : mediaEm())
    if (op === '=' && Number.isInteger(px)) {
      add(px, query)
      add(px + 1, query)
    }
    if (op === '>=' || op === '<') add(Math.ceil(px), query)
    if (op === '>' || op === '<=') add(Math.floor(px) + 1, query)
  }
  let unsupported = 0
  for (const query of queries) {
    if (!query.includes('width') || /^print\b/i.test(query) && !query.includes(',')) continue
    const text = query.toLowerCase().replace(/\s+/g,'')
    for (const m of text.matchAll(/\(([^()]*)\)/g)) {
      const expr = m[1]
      const simple = /^(min-|max-)?width:(.+)$/.exec(expr)
      if (simple) {
        bound(simple[1] === 'min-' ? '>=' : simple[1] === 'max-' ? '<=' : '=',simple[2],query)
        continue
      }
      const parts = expr.split(/(<=|>=|=|<|>)/)
      const i = parts.indexOf('width')
      if (i < 0) continue
      if (i >= 2) bound({'<':'>','>':'<','<=':'>=','>=':'<=','=':'='}[parts[i-1]], parts[i-2], query)
      if (parts[i+2]) bound(parts[i+1],parts[i+2],query)
    }
    if (text.includes('calc(') || text.includes('var(')) unsupported++
  }
  const items = [...edges].sort(([a],[b])=>a-b).slice(0,128).map(([at, rules])=>{
    const conditions=[...rules].slice(0,4)
    return {at, widths:[at-1,at], conditions, matches:conditions.map(q=>matchMedia(q).matches),
      conditionsOmitted:rules.size-conditions.length}
  })
  return {observed:edges.size, items, complexQueries:unsupported}
}
