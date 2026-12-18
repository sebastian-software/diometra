// The snapshot retains typography and relationships, never the heading strings.
((data, elements, path, parent) => {
  const refs = [], styles = new Set()
  const typography = el => {
    const s = getComputedStyle(el)
    return {fontSize:parseFloat(s.fontSize), weight:s.fontWeight, family:s.fontFamily,
      lineHeight:s.lineHeight, style:s.fontStyle}
  }
  const heading = el => el.matches('h1,h2,h3,h4,h5,h6,[role="heading"]')
  for (const [i,el] of elements.entries()) {
    if (data.rows[i].box && heading(el)) styles.add(JSON.stringify(typography(el)))
  }
  for (const [i,el] of elements.entries()) {
    const row = data.rows[i]
    if (!row.box || ['fixed','absolute'].includes(row.position)) continue
    const authored = heading(el)
    if (!authored && (!el.matches('p,div,span') || el.hasAttribute('role') ||
        !Array.from(el.childNodes).some(n => n.nodeType===3 && /\p{L}/u.test(n.data)))) continue
    const type = typography(el)
    if (!authored && !styles.has(JSON.stringify(type))) continue
    const labels = []
    for (let a = parent(el); el.id && a; a = parent(a)) {
      if (a.getRootNode() === el.getRootNode() &&
          (a.getAttribute('aria-labelledby') || '').split(/\s+/).includes(el.id) &&
          a.getRootNode().getElementById(el.id) === el) labels.push({selector:path(a),tag:a.localName})
    }
    const parentSize = row.parent === null ? null : parseFloat(getComputedStyle(elements[row.parent]).fontSize)
    row.title = {authored, type, letterSpacing:getComputedStyle(el).letterSpacing, labels, sizeRatio:parentSize ? type.fontSize/parentSize : null}
    refs.push(el)
  }
  data.hierarchyVersion = 1
  return Object.assign(refs,{data})
})
