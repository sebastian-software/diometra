// Hold identity only for the duration of this run.
(makePath => {
  const elements = new WeakMap()
  const ids = new WeakMap(), seen = new Map()
  let next = 0, viewport, segment = 0, previous, imageBoxes
  const id = el => {
    if (!ids.has(el)) ids.set(el,++next)
    return ids.get(el)
  }
  const box = el => {
    const r = el.getBoundingClientRect()
    return [r.x,r.y,r.width,r.height]
  }
  const parent = e => e.assignedSlot || e.parentElement || e.getRootNode().host
  function active() {
    let el = document.activeElement
    while (el?.shadowRoot?.activeElement) el = el.shadowRoot.activeElement
    return el?.matches(':focus') ? el : null
  }
  // Bounded observations around a real key. These deltas may also include
  // unrelated page activity. Never re-send a key to reproduce a change.
  let sampled, sampledRoot, sampledForm
  let baseline
  function state(el) {
    const r=box(el), css=getComputedStyle(el)
    if (css.position !== 'fixed') { r[0]+=scrollX; r[1]+=scrollY }
    return {
      rendered:!!(r[2] && r[3] && css.visibility==='visible' && css.opacity!=='0'),
      expanded:el.getAttribute('aria-expanded'), hidden:el.getAttribute('aria-hidden'),
      open:el.matches('[open],:popover-open'), rect:r
    }
  }
  function watch() {
    const map=new Map(), roots=[document]
    let visited=0, limited=false
    const focused=active()
    if (focused) map.set(focused,state(focused))
    for (const root of roots) {
      const walker=document.createTreeWalker(root,NodeFilter.SHOW_ELEMENT)
      for (let el=walker.nextNode(); el; el=walker.nextNode()) {
        if (++visited>4000 || map.size>=160) {limited=true; break}
        if (el.shadowRoot) roots.push(el.shadowRoot)
        if (el.matches('main,header,footer,nav,h1,h2,form,section,details,dialog,[popover],[aria-expanded],[aria-controls],[role="menu"],[role="dialog"],[role="listbox"],[role="tooltip"],[role="main"]')) {
          map.set(el,state(el))
          const controlled=el.getAttribute('aria-controls')?.split(/\s+/)[0]
          const panel=controlled && root.getElementById(controlled)
          if (panel && map.size<160) map.set(panel,state(panel))
        }
      }
      if (limited) break
    }
    return {map,limited}
  }
  function effects(expected,rect) {
    const focused=active()
    if ((focused ? id(focused) : null)!==expected ||
        (focused && JSON.stringify(box(focused))!==JSON.stringify(rect))) return {coverage:'unstable'}
    const path=makePath(), after=watch(), changes=[]
    const describe=el=>path(el).slice(0,120)
    const result={watched:baseline.map.size,limited:baseline.limited||after.limited}
    for (const [el,before] of baseline.map) {
      if (!el.isConnected) {changes.push({node:id(el),tag:el.localName,removed:true}); continue}
      const now=after.map.get(el) || state(el)
      const delta={}
      for (const k of ['expanded','hidden','open','rendered']) {
        if (before[k]!==now[k]) delta[k]=[before[k],now[k]]
      }
      if (before.rendered && now.rendered) {
        const d=now.rect.map((v,i)=>Math.round((v-before.rect[i])*10)/10)
        if (d.some(v=>Math.abs(v)>=1)) delta.deltaXYWH=d
      }
      if (Object.keys(delta).length) changes.push({selector:describe(el),...delta})
    }
    if (!baseline.limited) for (const [el,now] of after.map) {
      if (!baseline.map.has(el) && now.rendered && el.matches('dialog,[popover],[role="dialog"],[role="menu"],[role="listbox"],[role="tooltip"]'))
        changes.push({selector:describe(el),newlyObserved:true})
    }
    // Keep state transitions ahead of secondary movement in long documents.
    changes.sort((a,b)=>Number(!!a.deltaXYWH)-Number(!!b.deltaXYWH))
    if (changes.length) result.changes=changes.slice(0,8)
    if (changes.length>8) result.omitted=changes.length-8
    if (focused) {
      const [x,y,w,h]=rect, blockers=new Set()
      let tested=0,hits=0
      for (const [u,v] of [[.5,.5],[.2,.2],[.8,.2],[.2,.8],[.8,.8]]) {
        const a=x+w*u,b=y+h*v
        if (!w || !h || a<0 || b<0 || a>=innerWidth || b>=innerHeight) continue
        let hit=document.elementFromPoint(a,b)
        while (hit?.shadowRoot) {
          const child=hit.shadowRoot.elementFromPoint(a,b)
          if (!child || child===hit) break
          hit=child
        }
        if (!hit) continue
        tested++
        let el=hit
        while (el && el!==focused) el=parent(el)
        if (el) hits++
        else blockers.add(describe(hit))
      }
      result.hitTest={hits,tested}
      if (blockers.size) result.hitTest.other=[...blockers].slice(0,3)
    }
    return result
  }
  return {
    effects,
    link(shot) {
      shot.refs.forEach((ref,i)=>{
        const el=ref.deref()
        if (el) elements.set(el,i)
      })
    },
    replacement(expected) {
      // A widget can replace its whole form. Follow only the same root
      // and the same form or a uniquely identified replacement form.
      const current = active()
      if (!current || !sampled || !document.hasFocus()) return {reason:'focus-unavailable'}
      if (sampled.isConnected && sampled.getClientRects().length) return {reason:'previous-still-rendered'}
      if (id(sampled) !== expected || current.localName !== sampled.localName ||
          current.getRootNode() !== sampledRoot) return {reason:'context-changed'}
      const sameID = (a,b) => a?.id && b?.id === a.id &&
          sampledRoot.querySelectorAll('#' + CSS.escape(a.id)).length === 1
      if (current.form !== sampledForm) {
        if (sampledForm?.isConnected || !sameID(sampledForm,current.form)) return {reason:'form-changed'}
        return {node:id(current),basis:'form-id'}
      }
      if (sameID(sampled,current)) return {node:id(current),basis:'unique-id'}
      return sampledForm ? {node:id(current),basis:'same-form'} : {reason:'unrelated-target'}
    },
    prepare(expected) {
      const current = active()
      if (expected !== (current ? id(current) : null) || !document.hasFocus()) return false
      baseline=watch()
      previous = current
      return true
    },
    // Future targets must have occupied the marked location in this image.
    mark() {
      imageBoxes = new WeakMap()
      function index(root) {
        for (const el of root.querySelectorAll('*')) {
          if (el.tabIndex >= 0 || el.hasAttribute('tabindex') || el.isContentEditable)
            imageBoxes.set(el, JSON.stringify(box(el)))
          if (el.shadowRoot) index(el.shadowRoot)
        }
      }
      index(document)
      const current = active()
      if (current) imageBoxes.set(current, JSON.stringify(box(current)))
      return this.sample()
    },
    fromStart() {
      // Blur alone leaves Chrome's sequential focus starting point at the
      // previous stop. Temporarily focus the root before releasing it.
      const root = document.documentElement
      if (!document.hasFocus() || document.fullscreenElement ||
          document.querySelector(':modal') || document.activeElement?.matches('iframe,frame')) return false
      const temporary = !root.hasAttribute('tabindex')
      try {
        if (temporary) root.setAttribute('tabindex','-1')
        root.focus({preventScroll:true})
        if (!root.matches(':focus')) return false
        root.blur()
      } finally {
        if (temporary && root.getAttribute('tabindex') === '-1') root.removeAttribute('tabindex')
      }
      scrollTo({left:0,top:0,behavior:'instant'})
      return !active()
    },
    sample() {
      const path = makePath()
      const view = [scrollX,scrollY,innerWidth,innerHeight,devicePixelRatio]
      let changed = JSON.stringify(viewport) !== JSON.stringify(view)
      for (const [e,r] of seen) {
        if (!e.isConnected || JSON.stringify(box(e)) !== r) changed = true
      }
      const current = active()
      if (current && imageBoxes && imageBoxes.get(current) !== JSON.stringify(box(current))) changed = true
      if (changed) {
        imageBoxes = undefined
        viewport = view
        segment++
        seen.clear()
      }
      const base = {segment,view,documentFocused:document.hasFocus()}
      const chain = []
      let el = document.activeElement
      while (el) {
        chain.push(path(el))
        if (!el.shadowRoot?.activeElement) break
        el = el.shadowRoot.activeElement
      }
      if (!el || !el.matches(':focus')) {
        // document.hasFocus() can stay true when a handler removes the
        // new focus target. An active body alone cannot prove a browser exit.
        if (previous) {
          base.previousNodeDetached=!previous.isConnected
          base.activeElement=el ? {tag:el.localName,selector:path(el)} : null
        }
        return base
      }
      sampled=el
      sampledRoot=el.getRootNode()
      sampledForm=el.form
      const rect = box(el)
      seen.set(el,JSON.stringify(rect))
      let group, modal, composite, inMain=false
      for (let a = el; a; a = parent(a)) {
        if (a.matches('main:not([role]),[role="main"]')) inMain=true
        if (!group && a.matches('section,article,form,fieldset,nav,header,footer,main,dialog,[role="group"],[role="region"],[role="tablist"]')) group = a
        if (!modal && a.matches(':modal,[role="dialog"][aria-modal="true"],[role="alertdialog"][aria-modal="true"]')) modal = a
        if (!composite && a.matches('[role="tablist"],[role="listbox"],[role="tree"],[role="grid"],[role="menu"],[role="radiogroup"]')) composite = a
      }
      const style = getComputedStyle(el)
      const activeId = el.getAttribute('aria-activedescendant')
      const descendant = activeId && el.getRootNode().getElementById(activeId)
      let domMove = null
      if (previous?.isConnected && previous.getRootNode() === el.getRootNode()) {
        domMove = previous === el ? 'same' :
          previous.compareDocumentPosition(el) & Node.DOCUMENT_POSITION_FOLLOWING ? 'forward' : 'backward'
      }
      return {...base, inMain, domMove, shotElement:elements.get(el), node:id(el), chain, selector:path(el), rect, tag:el.localName,
        tabIndex:el.tabIndex, focusVisible:el.matches(':focus-visible'),
        direction:style.direction, writingMode:style.writingMode,
        group:group ? path(group) : null, modal:modal ? path(modal) : null,
        composite:composite ? path(composite) : null, activeDescendant:activeId,
        activeDescendantRect:descendant ? box(descendant) : null}
    }
  }
})
