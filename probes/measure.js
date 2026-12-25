((scope, select, readHeading, makePath, hierarchy, targets, options) => {
  const roots = select(scope)
  if (roots.length !== 1) return {matches: roots.length}
  const elements = hierarchy && []
  const rows = [], path = makePath()
  const composedParent = el => el.assignedSlot || el.parentElement || el.getRootNode().host
  const root = roots[0]
  const section = 'section,article,fieldset,[role="region"],[role="group"]'
  const heading = 'h1,h2,h3,h4,h5,h6,legend,[role="heading"]'
  const controls = 'button,input,textarea,select,summary,a[href],[role="button"],[role="link"],[role="checkbox"],[role="switch"],[role="tab"]'
  // Bracketed actions such as [edit] may have a separate span for
  // each bracket. Keep wrappers with prose as ordinary body text.
  function wrapsAction(el) {
    if (!el.previousElementSibling?.matches(heading)) return false
    const action = el.querySelector(controls)
    if (!action || !action.checkVisibility({opacityProperty:true,visibilityProperty:true})) return false
    return Array.from(el.childNodes).every(n =>
      n.matches?.(controls) || !/[\p{L}\p{N}]/u.test(n.textContent))
  }
  const chain = []
  let active = document.activeElement
  while (active) {
    chain.push(path(active))
    if (!active.shadowRoot?.activeElement) break
    active = active.shadowRoot.activeElement
  }
  // Sample the inline boxes, never the blank space between wrapped lines.
  const partsFor = el => Array.from(el.getClientRects()).filter(r=>r.width>0 && r.height>0)
  const samplesFor = (el,parts=partsFor(el)) => {
    const samples = []
    const visible = parts.filter(r=>r.right>0 && r.bottom>0 && r.left<innerWidth && r.top<innerHeight)
    const points = [[.5,.5],[.1,.1],[.9,.1],[.1,.9],[.9,.9]]
    for (const r of visible.slice(0,5)) for (const [u,v] of visible.length>1 ? [[.5,.5]] : points) {
      const x=r.left+u*r.width, y=r.top+v*r.height
      if (x<0 || y<0 || x>=innerWidth || y>=innerHeight) continue
      let hit=document.elementFromPoint(x,y)
      while (hit?.shadowRoot) {
        const child=hit.shadowRoot.elementFromPoint(x,y)
        if (!child || child===hit || child.getRootNode()!==hit.shadowRoot) break
        hit=child
      }
      let relation=hit ? 'other-branch' : 'no-hit'
      for (let node=hit;node;node=composedParent(node)) {
        if (node===el) { relation='inside'; break }
        if (node.localName==='label' && node.control===el) relation='associated-label'
      }
      if (relation==='other-branch') {
        for (let node=composedParent(el);node;node=composedParent(node)) {
          if (node===hit) { relation='ancestor'; break }
        }
      }
      samples.push({x,y,inside:relation==='inside',relation,hit:hit && path(hit)})
    }
    return samples
  }
  let parentDisplay, blocked = false
  for (let a = root; composedParent(a); a = composedParent(a)) {
    const p = composedParent(a), s = getComputedStyle(p)
    if (s.display === 'none' || s.contentVisibility === 'hidden' || +s.opacity === 0 ||
        (p.shadowRoot && a.parentElement === p && !a.assignedSlot) ||
        (p instanceof HTMLSlotElement && p.assignedNodes().length && a.parentElement === p)) blocked = true
    if (!parentDisplay && s.display !== 'contents') parentDisplay = s.display
  }
  let sampled = 0
  const stack = blocked ? [] : [[root, null, parentDisplay]]
  // Private to paired overviews. Intern computed values and sample on both
  // sides of the PNG so a changing style invalidates the entire pair.
  const repeats = options?.repeats && {nodes:[], styles:[], limited:false}
  const styleIds = new Map()
  function record(el,c,box) {
    if (repeats.nodes.length>=16384) {repeats.limited=true; return}
    if (!box) {repeats.nodes.push(null);return}
    const values=[c.fontSize,c.fontWeight,c.lineHeight,c.letterSpacing,c.padding,c.margin,
      c.backgroundColor,c.borderRadius,c.gap].map(v=>v && v.length<=128 ? v : null)
    const key=JSON.stringify(values)
    if (!styleIds.has(key)) styleIds.set(key,repeats.styles.push(values)-1)
    const state=['aria-current','aria-selected','aria-pressed','aria-expanded','aria-checked']
      .map(k=>el.getAttribute(k)).concat(el.matches(':disabled'),el.matches(':checked'))
    const classes=Array.from(el.classList).filter(k=>k.length<=64).sort().slice(0,8)
    const host=el.getRootNode().host?.localName
    repeats.nodes.push({classes,host,inline:c.display==='inline',style:styleIds.get(key),state,
      type:el.localName==='input' ? el.type : undefined})
  }
  const effects = ['transform','translate','rotate','scale','filter','backdrop-filter',
    'perspective','clip-path','mask-image','mask-border-source']
  while (stack.length) {
    const [el, parent, display] = stack.pop()
    if (el === options?.ignore || el === options?.inspector) continue
    if (el.shadowRoot) options?.observe?.(el.shadowRoot)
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
      const extra = {}
      if (box && el.matches(section)) {
        const trim = side => (parseFloat(c['padding'+side])||0)+(parseFloat(c['border'+side+'Width'])||0)
        extra.section = [trim('Top'),trim('Bottom')]
      }
      if (box && el.matches(heading)) {
        extra.heading = readHeading(el)
        for(let owner=composedParent(el);owner;owner=composedParent(owner)) {
          if (!owner.matches(section)) continue
          extra.heading.labelsSection = !!el.id && owner.getRootNode()===el.getRootNode() &&
            (owner.getAttribute('aria-labelledby')||'').split(/\s+/).includes(el.id)
          break
        }
      }
      if (el===active && el.matches(':focus')) extra.focus={
        chain,focusVisible:el.matches(':focus-visible'),samples:samplesFor(el),outlineOffset:c.outlineOffset
      }
      const control = el.matches(controls)
      if (box && c.display.startsWith('inline')) {
        extra.inline=true
        if (control || wrapsAction(el)) extra.inlineAction=true
      }
      if (targets && box && (control || el.matches('area[href],[role="radio"],[role="menuitem"],[role="option"],[role="slider"],[role="combobox"]'))) {
        let inert=false
        for(let p=el;p;p=composedParent(p)) if(p.inert) {inert=true;break}
        const excluded = el.matches(':disabled') ? 'disabled' : inert ? 'inert' :
          c.pointerEvents==='none' ? 'pointer-events' : null
        const parts = partsFor(el)
        const visible = parts.some(p=>p.right>0 && p.bottom>0 && p.left<innerWidth && p.top<innerHeight)
        const sample = !excluded && visible && sampled < 512
        if (sample) sampled++
        extra.target = {excluded, clipped:c.clipPath!=='none' || c.clip!=='auto', inline:c.display==='inline', fragments:parts.length,
          boxes:parts.length>1 && parts.length<=32 ? parts.map(p=>[p.x,p.y,p.width,p.height]) : undefined,
          sampling:excluded ? 'excluded' : !visible ? 'outside' : sample ? 'attempted' : 'limit',
          samples:sample ? (extra.focus?.samples || samplesFor(el,parts)) : []}
      }
      // A box that owns text or replaced content can supply an inner edge.
      const content = el.shadowRoot || el
      if (box && (el.matches('img,svg,video,canvas,iframe,input,select,textarea,button') ||
          Array.prototype.some.call(content.childNodes,n=>n.nodeType===3 && n.data.trim())))
        extra.contentBox=true
      if (hierarchy) elements.push(el)
      if (repeats) record(el,c,box)
      options?.row?.(el)
      rows.push({
        ...extra,
        parent, selector:path(el), tag:el.localName, role:el.getAttribute('role'),
        control,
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
  const data = {schema:'diometra.measurement/1',readingVersion:1,scope,viewport:[innerWidth,innerHeight],scroll:[scrollX,scrollY],rows}
  if (repeats) data.repeats=repeats
  if (targets) data.targetsVersion=1
  return hierarchy ? hierarchy(data, elements, path, composedParent) : data
})
