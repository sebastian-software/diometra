// State signals only. Never dispatch events or call application methods.
function (el) {
  if (!el.matches('summary,dialog,[role],[popover],[popovertarget],[commandfor],[aria-expanded],[aria-haspopup],[aria-describedby],[aria-controls]')) return null
  const attr = (node,key) => node.getAttribute(key)?.slice(0,64) ?? null
  const role = attr(el,'role')
  const root = el.getRootNode()
  const lookup = id => id && root.getElementById(id)
  const rendered = node => !!(node?.checkVisibility({opacityProperty:true,visibilityProperty:true}) &&
    [...node.getClientRects()].some(r=>r.width && r.height))
  const panel = node => {
    if (!node) return null
    const info={tag:node.localName,role:attr(node,'role'),rendered:rendered(node)}
    if (!info.rendered) return info
    const r=node.getBoundingClientRect()
    info.rect=[r.x,r.y,r.width,r.height]
    info.outsideViewport=r.left<0 || r.top<0 || r.right>innerWidth || r.bottom>innerHeight
    info.focusWithin=node.matches(':focus-within')
    info.modal=node.matches(':modal')
    info.scrollOverflow=[Math.max(0,node.scrollWidth-node.clientWidth),Math.max(0,node.scrollHeight-node.clientHeight)]
    const hit=node.getRootNode().elementFromPoint(r.x+r.width/2,r.y+r.height/2)
    info.centerHit=hit ? node.contains(hit) : null
    return info
  }
  const details = el.localName === 'summary' && el.parentElement?.localName === 'details' && el.parentElement
  if (details && details.querySelector(':scope > summary') === el)
    return {kind:'disclosure',expanded:details.open}
  if (el.localName === 'dialog' || role === 'dialog' || role === 'alertdialog')
    return {kind:'dialog',rendered:rendered(el),modal:el.matches(':modal'),ariaModal:attr(el,'aria-modal')}
  if (role === 'tooltip') return {kind:'tooltip',rendered:rendered(el)}
  if (el.hasAttribute('popover')) return {kind:'popover',open:el.matches(':popover-open')}
  if (el.hasAttribute('popovertarget') && el.matches('button,input') && el.popoverTargetElement)
    return {kind:'popover-trigger',open:el.popoverTargetElement.matches(':popover-open'),panel:panel(el.popoverTargetElement)}
  if (el.matches('button[commandfor][command="show-modal" i]')) {
    const target=lookup(el.getAttribute('commandfor'))
    if (target?.localName==='dialog') return {kind:'dialog-trigger',panel:panel(target)}
  }
  const popup = attr(el,'aria-haspopup')
  const expanded = el.getAttribute('aria-expanded')
  const controls = el.getAttribute('aria-controls')
  const target = lookup(controls?.trim())
  if (expanded===null && !popup && (target?.localName==='dialog' || target?.matches('[role="dialog"],[role="alertdialog"]')))
    return {kind:'dialog-trigger',panel:panel(target)}
  if (expanded !== null || popup && popup !== 'false') {
    const ids = controls?.trim().split(/\s+/).filter(Boolean) || []
    return {kind:popup && popup!=='false' ? 'popup-trigger':'disclosure',
      expanded:expanded==='true'?true:expanded==='false'?false:null, popup,
      controlled:ids.length,panels:ids.slice(0,4).map(id=>panel(lookup(id)))}
  }
  const described = el.getAttribute('aria-describedby')
  if (described) {
    const tip = described.trim().split(/\s+/).map(lookup).find(n=>n?.getAttribute('role')==='tooltip')
    if (tip) return {kind:'tooltip-trigger',panel:panel(tip)}
  }
  return null
}
