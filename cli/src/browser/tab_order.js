// Hold identity only for the duration of this run, without modifying the page.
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
  return {
    link(shot) {
      shot.refs.forEach((ref,i)=>{
        const el=ref.deref()
        if (el) elements.set(el,i)
      })
    },
    prepare(expected) {
      const current = active()
      if (expected !== (current ? id(current) : null) || !document.hasFocus()) return false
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
