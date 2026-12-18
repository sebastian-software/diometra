// Synchronous, top-level document and explicit open roots. Project only selected facts, never text or form data.
((requests, select) => {
  const nodes = requests.map(([key, selector]) => {
    let list
    try { list = select(selector) }
    catch { return {key, status: 'invalidSelector'} }
    if (!list.length) return {key, status: 'missing'}
    if (list.length !== 1) return {key, status: 'ambiguous', count: list.length}
    const el = list[0]
    const css = getComputedStyle(el)
    const style = {
      color: css.color, backgroundColor: css.backgroundColor,
      fontFamily: css.fontFamily, fontSize: css.fontSize,
      fontWeight: css.fontWeight, lineHeight: css.lineHeight,
      display: css.display, visibility: css.visibility
    }
    if (!el.getClientRects().length) return {key, status: 'noBox', style}
    const {x,y,width,height} = el.getBoundingClientRect()
    return {key, status: 'measured', style, rect: {x,y,width,height}}
  })
  return {schema: 'diometra.snapshot/1', source: 'agent-browser.eval/1',
    scope: requests.some(([,s]) => /\s+>>>\s+/.test(s)) ? 'document-open-shadow' : 'document-light-dom', space: 'viewport-css-px',
    viewport: {width: innerWidth, height: innerHeight, dpr: devicePixelRatio,
      scrollX, scrollY}, nodes}
})
