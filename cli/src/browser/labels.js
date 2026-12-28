// Scoped text evidence. Never read a form control's current value.
function (makePath) {
  if (!this.isConnected || this.ownerDocument !== document) return null
  const path = makePath(), candidates = [], unresolved = []
  const parent = e => e.assignedSlot || e.parentElement || e.getRootNode().host
  const bounds = r => [r.x, r.y, r.width, r.height]
  const target = this
  let truncated = false
  function candidate(el, kind, owner) {
    if (candidates.length >= 16) { truncated = true; return }
    const fragments = [], parts = [], segments = []
    let hidden = false, uncertain = false, remaining = 512, budget = 256
    const range = document.createRange()
    function visit(n) {
      if (--budget < 0 || !remaining) { truncated = true; return }
      if (n.nodeType === Node.TEXT_NODE) {
        const p = n.parentElement
        if (!p || !n.data.trim()) {
          if (parts.length && n.data) { parts.push(' '); segments.push({text:' ',visibility:'rendered'}) }
          return
        }
        range.selectNodeContents(n)
        const boxes = Array.from(range.getClientRects()).filter(r => r.width && r.height)
        if (!boxes.length || !p.checkVisibility({opacityProperty:true,visibilityProperty:true})) {
          hidden = true
          return
        }
        let reason
        for (let a = n.assignedSlot || p; a; a = parent(a)) {
          const s = getComputedStyle(a)
          if (s.clipPath === 'inset(50%)' ||
              (['absolute','fixed'].includes(s.position) && s.clip === 'rect(0px, 0px, 0px, 0px)')) {
            reason='clipped'
            break
          }
          if (s.clipPath !== 'none' || s.clip !== 'auto' || s.opacity === '0' ||
              s.visibility !== 'visible') reason='uncertain'
          if (s.overflowX !== 'visible' || s.overflowY !== 'visible') {
            const b = a.getBoundingClientRect()
            if (boxes.some(r => r.top < b.top-1 || r.bottom > b.bottom+1 ||
                                r.left < b.left-1 || r.right > b.right+1)) reason="uncertain"
          }
        }
        if (n.data.length > remaining || fragments.length + boxes.length > 64) truncated = true
        if (reason) uncertain = true
        const part = n.data.slice(0,remaining)
        parts.push(part)
        segments.push({text:part,visibility:reason || 'rendered'})
        remaining -= Math.min(remaining,n.data.length)
        fragments.push(...boxes.slice(0,64-fragments.length).map(bounds))
        return
      }
      if (n.nodeType !== Node.ELEMENT_NODE) return
      if (n !== el && (n === owner || n === target || n.matches('input,textarea,select,button,output,[contenteditable]'))) return
      if (n.matches('script,style,template,textarea,select,output,[contenteditable]')) return
      if (n.matches('br')) { parts.push(' '); segments.push({text:' ',visibility:'rendered'}); return }
      const assigned = n instanceof HTMLSlotElement ? n.assignedNodes({flatten:true}) : []
      for (const child of assigned.length ? assigned : (n.shadowRoot || n).childNodes) {
        visit(child)
        if (budget < 0 || !remaining) { truncated = true; break }
      }
    }
    visit(el)
    const text = parts.join('').replace(/\s+/gu,' ').trim()
    candidates.push({kind,owner:path(owner),selector:path(el),text,fragments,...(uncertain ? {segments} : {}),
      ...(uncertain && !hidden && !truncated && segments.every(s=>s.visibility!=='uncertain')
        ? {renderedText:segments.filter(s=>s.visibility==='rendered').map(s=>s.text).join('').replace(/\s+/gu,' ').trim()} : {}),
      visibility:uncertain || (text && hidden) ? 'uncertain' : text ? 'rendered' : hidden ? 'hidden' : 'empty'})
  }
  function collect(owner, isHost) {
    const kind = isHost ? 'host-label' : 'label'
    const root = owner.getRootNode()
    const labels = owner.labels || (isHost || owner.localName.includes('-')
      ? [...root.querySelectorAll('label')].filter(l => l.control === owner) : [])
    for (const l of labels) if (l instanceof HTMLLabelElement) candidate(l,kind,owner)
    const ids = owner.getAttribute('aria-labelledby')?.trim().split(/\s+/).filter(Boolean) || []
    if (ids.length > 16) truncated = true
    for (const id of ids.slice(0,16)) {
      const matches = root.querySelectorAll('#' + CSS.escape(id))
      if (matches.length !== 1 || matches[0] === owner) {
        unresolved.push({owner:path(owner),id,count:matches.length})
      } else candidate(matches[0],isHost?'host-labelledby':'aria-labelledby',owner)
    }
  }
  collect(target,false)
  const host = target.getRootNode().host
  if (host) collect(host,true)
  if (target.matches('button,a[href],[role="button"],[role="tab"]')) candidate(target,'content',target)
  // Follow the browser's own association, including implicit labels and
  // tree-scoped IDs. Never read or return a control's value.
  const control = target instanceof HTMLLabelElement ? target.control : null
  const associatedControl = control && {
    selector:path(control), tag:control.localName,
    display:getComputedStyle(control).display, hasBox:control.getClientRects().length > 0
  }
  return {...(associatedControl ? {associatedControl} : {}),target:path(target),host:host?path(host):null,slot:target.assignedSlot?path(target.assignedSlot):null,
    candidates,unresolved,truncated}
}
