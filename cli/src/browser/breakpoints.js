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
  // CSSOM is partial (notably for cross-origin sheets). Keep CDP edges
  // even when we cannot attribute any style rules to a condition.
  const key = query => query.toLowerCase().replace(/\s+/g,'')
  const stats = new Map()
  const cssCoverage = {rules:0, unreadable:0, limited:false}
  const roots = new Set([document])
  for (const weak of this.rowRefs) {
    const root = weak.deref()?.shadowRoot
    if (root) roots.add(root)
  }
  const seen = new Set()
  const layout = /^(display|position|float|visibility|columns?|overflow|(?:min-|max-)?(?:width|height|inline-size|block-size)|grid|flex|gap|order|margin|padding|inset|white-space)(-|$)/
  function walk(owner, parents=[], depth=0) {
    if (!owner || seen.has(owner) || owner.disabled) return
    if (depth>24 || cssCoverage.rules>=25000) {cssCoverage.limited=true; return}
    seen.add(owner)
    let list
    try { list = owner.cssRules } catch { cssCoverage.unreadable++; return }
    if (!list) return
    const media = owner.media?.mediaText
    if (media && media.includes('width')) parents = [...new Set([...parents,key(media)])]
    for (const rule of list) {
      if (cssCoverage.rules>=25000) {cssCoverage.limited=true; break}
      cssCoverage.rules++
      if (rule instanceof CSSStyleRule && parents.length) {
        const structural = Array.from(rule.style).some(name=>layout.test(name))
        for (const q of parents) {
          if (!stats.has(q)) stats.set(q,{layout:0,total:0})
          const s = stats.get(q)
          s.total++
          if (structural) s.layout++
        }
      }
      if (rule instanceof CSSImportRule) walk(rule.styleSheet,parents,depth+1)
      else if (rule.cssRules?.length) walk(rule,parents,depth+1)
    }
  }
  if (edges.size) for (const root of roots) {
    for (const sheet of root.styleSheets) walk(sheet)
    for (const sheet of root.adoptedStyleSheets) walk(sheet)
  }
  const items = [...edges].sort(([a],[b])=>a-b).map(([at, rules])=>{
    const signals = {layoutRules:0,styleRules:0,queries:rules.size}
    const keys = new Set([...rules].map(key))
    for (const q of keys) {
      signals.layoutRules += stats.get(q)?.layout || 0
      signals.styleRules += stats.get(q)?.total || 0
    }
    const weight = q => stats.get(key(q))?.layout || 0
    const conditions=[...rules].sort((a,b)=>weight(b)-weight(a)).slice(0,4)
    return {at, widths:[at-1,at], signals, conditions, matches:conditions.map(q=>matchMedia(q).matches),
      conditionsOmitted:rules.size-conditions.length}
  })
  return {observed:edges.size, items, cssCoverage, complexQueries:unsupported}
}
