(selector => {
  let roots = [document]
  for (const step of selector.split(/\s+>>>\s+/)) {
    roots = roots.flatMap(root => Array.from((root === document ? root : root.shadowRoot)?.querySelectorAll(step) ?? []))
  }
  return roots
})
