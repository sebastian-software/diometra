function () {
  const index = new Map(this.map((el,i) => [el,i]))
  const positions = new Map()
  return this.map(el => {
    const host = el.getRootNode().host
    const parent=el.parentNode
    const position=(positions.get(parent)||0)+1
    positions.set(parent,position)
    return {position,domParent:index.get(parent),tag: el.localName, host: index.get(host), slot: index.get(el.assignedSlot),
      parent: index.get(el.assignedSlot || el.parentElement || host),
      part: el.getAttribute('part') || undefined, open: Boolean(el.shadowRoot)}
  })
}
