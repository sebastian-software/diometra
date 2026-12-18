(() => {
  const paths = new WeakMap(), ordinals = new WeakMap()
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
  return path
})
