(() => {
  if (location.href !== 'about:blank') throw Error('Use an empty tab')
  const map = btoa(JSON.stringify({
    version:3, sources:['theme.scss'], mappings:'AAAA;EACE;EACA;AACF',
    sourcesContent:['PRIVATE_SOURCE_SENTINEL']
  }))
  document.head.innerHTML = `<style>:root {
  --space: 1.5rem;
  --alias: var(--space);
}
x-editor::part(control) { width: calc(2 * var(--alias)) }
.ignored { padding-left:var(--space); padding-left:0 }
/*# sourceMappingURL=data:application/json;base64,${map} */</style>`
  document.body.innerHTML = `<x-editor><strong></strong></x-editor>
    <x-outer></x-outer><div class="ignored"></div>`
  const editor = document.querySelector('x-editor')
  editor.attachShadow({mode:'open'}).innerHTML = `
    <style>
      :host { --inner:var(--alias) }
      slot { --local:var(--inner) }
      ::slotted(strong) { padding-top:var(--local) }
      input { width:var(--inner); height:var(--size,var(--alias,var(--cold))) }
    </style>
    <input part="control" style="width:7px"><slot></slot>`
  const outer = document.querySelector('x-outer').attachShadow({mode:'open'})
  outer.innerHTML = '<x-inner style="--space:3rem"></x-inner>'
  const inner = outer.firstElementChild.attachShadow({mode:'open'})
  const sheet = new CSSStyleSheet()
  sheet.replaceSync('button { margin-left:var(--space);margin-right:var(--alias) }')
  inner.adoptedStyleSheets = [sheet]
  inner.innerHTML = '<button part="action"></button>'
  return true
})()
