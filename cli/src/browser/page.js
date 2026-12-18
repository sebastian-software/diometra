(() => {
  const elements = []
  const visit = root => {
    for (const el of root.querySelectorAll('*')) {
      elements.push(el)
      if (el.shadowRoot) visit(el.shadowRoot)
    }
  }
  visit(document)
  return elements
})
