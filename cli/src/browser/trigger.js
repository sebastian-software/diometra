// Called on the retained shot. No selectors supplied by the caller.
function ({index,action,dismiss}) {
  const el=this.refs[index]?.deref()
  if (!el?.isConnected || el.ownerDocument!==document || !this.sameTrigger(el) ||
      el.closest('a[href],form,[inert],[aria-disabled=true]') || el.matches(':disabled') || el.form)
    return null
  const root=el.getRootNode()
  const controls=el.getAttribute('aria-controls')?.trim()
  const panel=controls && root.getElementById(controls)
  const kind=this.components.get(el)?.kind
  if (action==='dismiss') {
    const allowed=document.querySelectorAll(dismiss)
    if (allowed.length!==1 || allowed[0]!==el || !el.matches('button[type="button"]') ||
        el.hasAttribute('command') || el.hasAttribute('popovertarget') ||
        !el.checkVisibility({opacityProperty:true,visibilityProperty:true})) return null
  } else if (action==='hover') {
    if (kind!=='tooltip-trigger') return null
  } else {
    const summary=el.matches('details > summary') && kind==='disclosure'
    const button=el.localName==='button' && (
      kind==='popover-trigger' || kind==='dialog-trigger' ||
      (panel && (kind==='disclosure' || (kind==='popup-trigger' && el.getAttribute('aria-haspopup')==='dialog'))))
    if (!summary && !button) return null
    if (el.hasAttribute('command') && el.getAttribute('command')?.toLowerCase()!=='show-modal') return null
  }
  const r=el.getBoundingClientRect()
  const x=r.left+r.width/2,y=r.top+r.height/2
  if (x<0 || y<0 || x>=innerWidth || y>=innerHeight) return null
  let hit=document.elementFromPoint(x,y)
  while (hit?.shadowRoot) {
    const child=hit.shadowRoot.elementFromPoint(x,y)
    if (!child || child===hit) break
    hit=child
  }
  if (!hit || !el.contains(hit) || (hit!==el && hit.closest('button,summary')!==el && action!=='hover') || hit.closest('a[href],input,select,textarea,[contenteditable=true]')) return null
  return {x,y}
}
