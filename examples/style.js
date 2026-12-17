(() => {
  if (location.href !== 'about:blank' || document.body.childElementCount)
    throw Error('Expected a new blank test tab')
  document.body.innerHTML = `
    <style>
      :root {font-size:16px; --step:1.5rem; --heading:var(--step)}
      main {margin:3rem; font-family:system-ui}
      h1 {font-size:var(--heading, 2em); padding-left:1em; color:#152836}
      p {margin-top:var(--space, 1rem)}
    </style>
    <main><h1 id="total">Monthly report</h1><p>December 2026</p></main>`
  return true
})()
