(() => {
  if (location.href !== 'about:blank') throw Error('Use an empty tab')
  document.documentElement.style.removeProperty("--heading")
  document.head.innerHTML = `<style>
    :root { --heading: 3rem }
    body { margin: 0; background: #fcfaf4; color: #23332d; font: 16px Arial, sans-serif }
    header { display: grid; gap: 20px; padding: 48px; width: 430px }
    small { font: bold 12px Arial; letter-spacing: 2px; color: #99512d }
    h1 { margin: 0; font: 500 var(--heading)/1.1 Georgia, serif; text-wrap: balance }
    p { margin: 0; line-height: 1.6 }
    x-action { display:block }
    main { padding: 48px }
    section { height: 24px }
  </style>`
  document.body.innerHTML = `<header>
    <small>FIELD NOTES  /  04</small>
    <h1>Measuring type in the browser</h1>
    <p>A short study of line breaks and the fonts that render them.</p>
    <x-action></x-action>
  </header><main></main>`
  document.querySelector('x-action').attachShadow({mode:'open'}).innerHTML =
    '<button part="action" style="border:0;padding:12px 18px;background:#23332d;color:white">Read the study</button>'
  document.querySelector('main').innerHTML = '<section></section>'.repeat(100)
  return true
})()
