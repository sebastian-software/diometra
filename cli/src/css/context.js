// Read a custom property's computed value at its use site, including ancestor
// declarations. A missing variable differs from a valid empty token stream.
((target, names, referenced, cache) => {
  const style = getComputedStyle(target)
  // CDP can omit longhands when a shorthand contains var(). Ask the
  // same browser's CSS parser, without inserting anything into the page.
  const expansion = Object.create(null)
  const probe = document.createElement('span').style
  const fields = new Set(names)
  for (const name of names) {
    if (name.startsWith('--') || name === 'all') continue
    let parts = cache?.get(name)
    if (!parts) {
      probe.cssText = ''
      probe.setProperty(name, 'initial')
      parts = Array.from(probe)
      cache?.set(name, parts)
    }
    if (parts.length > 1) {
      expansion[name] = parts
      for (const part of parts) fields.add(part)
    }
  }
  if (!cache) for (const family of ['margin','padding','border','scroll-margin','scroll-padding']) {
    if (names.some(n=>n.startsWith(family))) {
      for (const side of ['left','right','top','bottom','inline-start','inline-end','block-start','block-end']) {
        for (const suffix of family === 'border' ? ['-width','-style','-color'] : ['']) {
          fields.add(family + '-' + side + suffix)
        }
      }
    }
  }
  if (!cache) for (const name of ['width','height','inline-size','block-size','left','right','top','bottom']) fields.add(name)
  const scopes = []
  let el = target
  for (const vars of referenced) {
    if (!el) throw Error('ancestor chain changed')
    const css = getComputedStyle(el)
    const map = el.computedStyleMap?.()
    const values = Object.fromEntries(vars.map(n => {
      const v = css.getPropertyValue(n)
      return [n, v !== '' || (map ? map.has(n) : Array.from(css).includes(n)) ? v : null]
    }))
    const animated = new Set()
    for (const a of el.getAnimations()) {
      if (!a.effect || a.effect.target !== el || a.effect.pseudoElement ||
          a.effect.getComputedTiming().progress == null) continue
      for (const frame of a.effect.getKeyframes()) {
        for (const k of Object.keys(frame)) {
          if (!['offset','computedOffset','composite','easing'].includes(k))
            animated.add(k.startsWith('--') ? k : k.replace(/[A-Z]/g, c => '-'+c.toLowerCase()))
        }
      }
    }
    if (el === target) for (const n of animated) fields.add(n)
    scopes.push({values,direction:css.direction,writingMode:css.writingMode,
      animated:[...animated],shadow:false, tag:el.localName, host:el.getRootNode().host?.localName,
      slotted:Boolean(el.assignedSlot), part:el.getAttribute("part") || undefined})
    el = el.assignedSlot || el.parentElement || el.getRootNode().host
  }
  const resolved = Object.fromEntries(Array.from(fields, n => [n, style.getPropertyValue(n)]))
  return {resolved,scopes,expansion}
})
