((scope, select) => {
  const roots = select(scope)
  if (roots.length !== 1) return {matches: roots.length}
  const rows = [], paths = new WeakMap(), ordinals = new WeakMap()
  // Selectors follow DOM ownership, including for slotted children.
  function path(el) {
    if (paths.has(el)) return paths.get(el)
    const anchor = el.id && '#' + CSS.escape(el.id)
    let result
    if (anchor && el.getRootNode().querySelectorAll(anchor).length === 1) {
      const host = el.getRootNode().host
      result = (host ? path(host) + ' >>> ' : '') + anchor
    } else {
      const parent = el.parentNode
      if (!ordinals.has(el)) {
        let n = 0
        for (const child of parent.children) ordinals.set(child, ++n)
      }
      const prefix = el.parentElement ? path(el.parentElement) + ' > ' :
        parent.host ? path(parent.host) + ' >>> ' : ''
      result = prefix + CSS.escape(el.localName) + ':nth-child(' + ordinals.get(el) + ')'
    }
    paths.set(el, result)
    return result
  }
  const composedParent = el => el.assignedSlot || el.parentElement || el.getRootNode().host
  const root = roots[0]
  let parentDisplay, blocked = false
  for (let a = root; composedParent(a); a = composedParent(a)) {
    const p = composedParent(a), s = getComputedStyle(p)
    if (s.display === 'none' || s.contentVisibility === 'hidden' || +s.opacity === 0 ||
        (p.shadowRoot && a.parentElement === p && !a.assignedSlot) ||
        (p instanceof HTMLSlotElement && p.assignedNodes().length && a.parentElement === p)) blocked = true
    if (!parentDisplay && s.display !== 'contents') parentDisplay = s.display
  }
  const stack = blocked ? [] : [[root, null, parentDisplay]]
  const effects = ['transform','translate','rotate','scale','filter','backdrop-filter',
    'perspective','clip-path','mask-image','mask-border-source']
  while (stack.length) {
    const [el, parent, display] = stack.pop()
    const c = getComputedStyle(el)
    if (c.display === 'none' || +c.opacity === 0) continue
    let next = parent
    if (c.display !== 'contents') {
      // A closed details element may expose nonempty layout rectangles for skipped content.
      if (!el.checkVisibility()) continue
      const r = el.getBoundingClientRect()
      const box = c.visibility === 'visible' && r.width > 0 && r.height > 0
      const triggers = effects.filter(k => c.getPropertyValue(k) && c.getPropertyValue(k) !== 'none')
      if (el === document.documentElement) triggers.push('root')
      if (+c.opacity < 1) triggers.push('opacity')
      if (c.isolation === 'isolate') triggers.push('isolation')
      if (c.mixBlendMode !== 'normal') triggers.push('mix-blend-mode')
      if (/\b(layout|paint|strict|content)\b/.test(c.contain)) triggers.push('contain')
      if (c.contentVisibility !== 'visible') triggers.push('content-visibility')
      for (const k of c.willChange.split(',').map(x => x.trim())) {
        if (effects.includes(k) || ['opacity','mix-blend-mode','isolation','contain','mask'].includes(k))
          triggers.push('will-change:' + k)
      }
      const top = [':modal',':popover-open',':fullscreen'].filter(k => CSS.supports('selector('+k+')') && el.matches(k))
      const line = k => [parseFloat(c[k+'Width']), c[k+'Style'], c[k+'Color']]
      next = rows.length
      rows.push({
        parent, selector:path(el), tag:el.localName, role:el.getAttribute('role'),
        control:el.matches('button,input,textarea,select,summary,a[href],[role="button"],[role="link"],[role="checkbox"],[role="switch"],[role="tab"]'),
        box, rect:[r.x,r.y,r.width,r.height], fill:c.backgroundColor, image:c.backgroundImage !== 'none',
        radii:[c.borderTopLeftRadius,c.borderTopRightRadius,c.borderBottomRightRadius,c.borderBottomLeftRadius],
        edges:['Top','Right','Bottom','Left'].map(x => line('border'+x)), outline:line('outline'),
        borderImage:c.borderImageSource !== 'none', shadow:c.boxShadow,
        z:c.zIndex, position:c.position, item:/^(inline-)?(flex|grid)$/.test(display),
        triggers, top, overflow:[c.overflowX,c.overflowY]
      })
    }
    if (c.contentVisibility === 'hidden') continue
    const assigned = el instanceof HTMLSlotElement ? el.assignedNodes() : []
    const children = assigned.length ? assigned.filter(n => n.nodeType === 1) : (el.shadowRoot || el).children
    for (let i=children.length-1;i>=0;i--)
      stack.push([children[i], next, c.display === 'contents' ? display : c.display])
  }
  return {schema:'eupal.measurement/1',scope,viewport:[innerWidth,innerHeight],scroll:[scrollX,scrollY],rows}
})
