function (fields) {
  if (!this.isConnected || this.ownerDocument !== document) return null
  const el = this
  const rect = r => ({x:r.x,y:r.y,width:r.width,height:r.height})
  const describe = e => e && ({tag:e.localName,rect:rect(e.getBoundingClientRect())})
  const data = {tag:el.localName}
  // Keep the projection closed. Never serialize markup, values, URLs or arbitrary attributes.
  if (fields.includes('dom') || fields.includes('attributes') || fields.includes('identity')) {
    const attr=k=>el.getAttribute(k)?.slice(0,128) ?? null
    if (fields.includes('dom')) data.dom={tag:el.localName,parent:el.parentElement?.localName??null,
      children:el.childElementCount,host:el.getRootNode().host?.localName??null}
    if (fields.includes('identity')) data.identity={tag:el.localName,id:attr('id'),role:attr('role')}
    if (fields.includes('attributes')) data.attributes=Object.fromEntries(
      ['id','role','type','tabindex','disabled','hidden','aria-hidden','aria-expanded','aria-pressed','aria-controls','aria-labelledby','aria-describedby']
        .filter(k=>el.hasAttribute(k)).map(k=>[k,attr(k)]))
  }
  if (fields.includes('accessibility')) data.domRole=el.getAttribute('role')?.slice(0,128) ?? null
  if (fields.includes('component')) data.component=(/*component*/)(el)
  if (fields.includes('contract') || fields.includes('control')) {
    // Capture only explicitly requested hooks. Never read field values.
    const names=fields.filter(k=>k.startsWith('attr:')).map(k=>k.slice(5))
    if (fields.includes('contract')) data.attributes=Object.fromEntries(names.map(k=>[k,el.getAttribute(k)]))
    data.control={focused:el.matches(':focus'),disabled:el.matches(':disabled'),
      tabIndex:el.tabIndex,labels:el.labels?.length??null,
      expanded:el.getAttribute('aria-expanded'),pressed:el.getAttribute('aria-pressed')}
    if (fields.includes('contract')) data.fontSize=getComputedStyle(el).fontSize
  }
  const read = (e,names) => {
    const css = getComputedStyle(e)
    return Object.fromEntries(names.map(k => [k,css.getPropertyValue(k)]))
  }
  if (fields.includes('geometry')) data.geometry=rect(el.getBoundingClientRect())
  if (fields.includes('contrast')) {
    // Only claim an estimate for opaque sRGB text over an explicit solid fill.
    const rgb = color => {
      const match = /^rgb\((\d+), (\d+), (\d+)\)$/.exec(color)
      return match && match.slice(1).map(Number)
    }
    const parent = n => n.assignedSlot || n.parentElement || n.getRootNode().host
    const style = getComputedStyle(el)
    const foreground = rgb(style.webkitTextFillColor || style.color)
    let background, depth = 0, reason
    if (!foreground || style.textShadow !== 'none' || parseFloat(style.webkitTextStrokeWidth))
      reason='unsupported-text-paint'
    for (let n=el; n && !reason; n=parent(n)) {
      const s=getComputedStyle(n)
      if (s.opacity!=='1' || s.filter!=='none' || s.backdropFilter!=='none' ||
          s.mixBlendMode!=='normal' || s.maskImage!=='none') reason='paint-effect'
      if (background || s.display==='contents') continue
      if (s.backgroundImage!=='none' || s.backgroundClip==='text' || s.boxShadow.includes('inset'))
        reason='complex-background'
      else if (/^rgba\(.*?, 0\)$/.test(s.backgroundColor)) depth++
      else if (!(background=rgb(s.backgroundColor))) reason='unsupported-fill'
    }
    data.contrast = reason || !background ? {status:'unknown',reason:reason || 'no-solid-fill',foreground:reason==='unsupported-text-paint' || reason==='paint-effect' ? undefined : foreground || undefined}
      : {status:'css-estimate',foreground,background,ancestorDepth:depth}
  }
  if (fields.includes('layout')) {
    const parent=el.assignedSlot || el.parentElement || el.getRootNode().host
    const siblings=el.assignedSlot?.assignedElements()
    const previous=siblings ? siblings[siblings.indexOf(el)-1] : el.previousElementSibling
    const next=siblings ? siblings[siblings.indexOf(el)+1] : el.nextElementSibling
    data.layout={self:read(el,['display','position','box-sizing','margin','border-width','padding','align-self','flex','grid-area']),
      parent:parent && {...describe(parent),style:read(parent,['display','float','gap','flex-direction','align-items','justify-content','grid-template-columns','padding'])},
      previous:describe(previous),next:describe(next)}
  }
  if (fields.includes('typography')) {
    data.typography=read(el,['font-family','font-size','font-weight','font-style','line-height','letter-spacing',
      'word-spacing','text-align','text-wrap','font-variation-settings','writing-mode'])
  }
  if (fields.includes('lines')) {
    const walker=document.createTreeWalker(el,NodeFilter.SHOW_TEXT)
    const range=document.createRange(), fragments=[]
    for(let n=walker.nextNode(); n; n=walker.nextNode()){
      range.selectNodeContents(n)
      for (const r of range.getClientRects()) if (r.width && r.height) fragments.push(rect(r))
    }
    data.lines={fragments}
  }
  // Geometry and hit testing are separate observations. Do not equate
  // a foreign hit with paint coverage or a successful hit with legibility.
  if (fields.includes('visibility') || fields.includes('textRuns')) {
    const index = arguments[1]
    const parent = n => n.assignedSlot || n.parentElement || n.getRootNode().host
    const inside = (node, root) => {
      for (let n=node; n; n=parent(n)) if (n===root) return true
      return false
    }
    const sample = (target,x,y) => {
      if (x<0 || y<0 || x>=innerWidth || y>=innerHeight) return {state:'outside'}
      let hit = document.elementFromPoint(x,y)
      while (hit?.shadowRoot) {
        const inner = hit.shadowRoot.elementFromPoint(x,y)
        if (!inner || inner===hit || !inside(inner,hit)) break
        hit = inner
      }
      if (!hit) return {state:'unknown'}
      if (inside(hit,target)) return {state:'self'}
      if (inside(target,hit) || getComputedStyle(target).pointerEvents==='none') return {state:'unknown'}
      // Record the nearest solid background in the hit branch. Translucent
      // layers, images, filters and blend modes need visual verification.
      let solid, uncertain=false
      for (let n=hit; n; n=parent(n)) {
        const css = getComputedStyle(n)
        if (css.opacity!=='1' || css.filter!=='none' || css.mixBlendMode!=='normal' || css.maskImage!=='none') uncertain=true
        if (!solid && !inside(target,n) && css.backgroundColor.startsWith('rgb(') && css.backgroundClip!=='text') solid=n
      }
      const opaque=!!solid && !uncertain
      const blocker=opaque ? solid : hit
      return {state:opaque?'solid':'other',blocker}
    }
    const shown = n => n.checkVisibility({opacityProperty:true,visibilityProperty:true,contentVisibilityAuto:true})
    if (fields.includes('visibility')) {
      const r=el.getBoundingClientRect()
      const v=data.visibility={basis:'viewport-hit-grid',self:0,solid:0,other:0,unknown:0,outside:0,blockers:[]}
      const parts=Array.from(el.getClientRects()).filter(p=>p.width && p.height)
      if (!shown(el) || !r.width || !r.height || !parts.length) v.skipped='no-visible-box'
      else if (getComputedStyle(el).clipPath==='inset(50%)') v.skipped='clipped-inset'
      else {
        const counts = new Map()
        if (parts.length>1) {
          v.basis='fragment-hit-grids'
          v.fragments=parts.length
          v.truncated=parts.length>8
        }
        for (const r of parts.slice(0,8)) for (const fx of [1/6,1/2,5/6]) for (const fy of [1/6,1/2,5/6]) {
          const {state,blocker}=sample(el,r.x+fx*r.width,r.y+fy*r.height)
          v[state]++
          if (blocker) {
            const count=counts.get(blocker) || {hits:0,solid:0}
            count.hits++
            if (state==='solid') count.solid++
            counts.set(blocker,count)
          }
        }
        for(const [b,count] of counts) v.blockers.push({tag:b.localName,...count,element:index?.get(b),rect:rect(b.getBoundingClientRect())})
        v.blockers.sort((a,b)=>b.solid-a.solid || b.hits-a.hits)
      }
    }
    if (fields.includes('textRuns')) {
      const range=document.createRange(), groups=new Map()
      const result=data.textRuns={styles:[],truncated:false}
      let budget=256, fragments=48
      function walk(node) {
        if (--budget<0) {result.truncated=true;return}
        if (node.nodeType===Node.TEXT_NODE) {
          const owner=node.assignedSlot || node.parentElement
          if (!owner || !node.data.trim() || !shown(owner)) return
          const css=getComputedStyle(owner)
          if (css.color==='rgba(0, 0, 0, 0)' || css.webkitTextFillColor==='rgba(0, 0, 0, 0)') return
          range.selectNodeContents(node)
          for (const r of range.getClientRects()) {
            if (!r.width || !r.height || r.right<=0 || r.bottom<=0 || r.x>=innerWidth || r.y>=innerHeight) continue
            if (--fragments<0) {result.truncated=true;return}
            const key=[css.fontSize,css.fontWeight,css.lineHeight,css.fontFamily,css.fontStyle].join('\n')
            if (!groups.has(key)) {
              if (groups.size>=8) {result.truncated=true;continue}
              const style={fontSize:css.fontSize,fontWeight:css.fontWeight,lineHeight:css.lineHeight,
                fontFamily:css.fontFamily.slice(0,256),fontStyle:css.fontStyle,firstTag:owner.localName,
                firstElement:index?.get(owner),fragments:0,self:0,solid:0,other:0,unknown:0,outside:0}
              groups.set(key,style)
              result.styles.push(style)
            }
            const group=groups.get(key)
            group.fragments++
            for (const fx of [1/6,1/2,5/6]) {
              const state=sample(owner,r.x+fx*r.width,r.y+r.height/2).state
              group[state]++
              if (state==='self' && owner===el && index) group.ownerHit=true
            }
          }
          return
        }
        if (node.nodeType!==Node.ELEMENT_NODE) return
        const assigned=node.localName==='slot' && node.assignedNodes ? node.assignedNodes({flatten:true}) : []
        for (const child of assigned.length ? assigned : (node.shadowRoot || node).childNodes) {
          walk(child)
          if (budget<0 || fragments<0) break
        }
      }
      walk(el)
    }
  }
  const names=fields.filter(k=>k.startsWith('css:')).map(k=>k.slice(4))
  if (names.length) data.css=read(el,names)
  return data
}
