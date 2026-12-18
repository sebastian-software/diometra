function (fields) {
  if (!this.isConnected || this.ownerDocument !== document) return null
  const el = this
  const rect = r => ({x:r.x,y:r.y,width:r.width,height:r.height})
  const describe = e => e && ({tag:e.localName,rect:rect(e.getBoundingClientRect())})
  const data = {tag:el.localName}
  const read = (e,names) => {
    const css = getComputedStyle(e)
    return Object.fromEntries(names.map(k => [k,css.getPropertyValue(k)]))
  }
  if (fields.includes('geometry')) data.geometry=rect(el.getBoundingClientRect())
  if (fields.includes('layout')) {
    const parent=el.assignedSlot || el.parentElement || el.getRootNode().host
    const siblings=el.assignedSlot?.assignedElements()
    const previous=siblings ? siblings[siblings.indexOf(el)-1] : el.previousElementSibling
    const next=siblings ? siblings[siblings.indexOf(el)+1] : el.nextElementSibling
    data.layout={self:read(el,['display','position','box-sizing','margin','border-width','padding','align-self','flex','grid-area']),
      parent:parent && {...describe(parent),style:read(parent,['display','gap','flex-direction','align-items','justify-content','grid-template-columns','padding'])},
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
  const names=fields.filter(k=>k.startsWith('css:')).map(k=>k.slice(4))
  if (names.length) data.css=read(el,names)
  return data
}
