// Called on a frame with a registry held only by this CDP connection.
// Keep the identity column separate from the frame's stability check.
function (registry) {
  if (registry.doc.deref() !== document) return null
  const nodes = this.refs.map(ref => {
    const node = ref.deref()
    if (!node) throw Error('detached during capture')
    if (!registry.ids.has(node)) registry.ids.set(node, ++registry.next)
    return registry.ids.get(node)
  })
  return {...this.data, nodes}
}
