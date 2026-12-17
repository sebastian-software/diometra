// Run only in a dedicated blank test tab. No network or external assets.
(() => {
  if (location.href !== 'about:blank' || document.body.childElementCount)
    throw Error('Expected a new blank test tab')
  document.body.innerHTML = `
    <style>
      body {margin:0; color:#182230; background:white}
      h1 {margin:32px 0 0 24px; font:600 24px/32px sans-serif}
      p {margin:12px 0 0 27.5px; font:400 16px/24px sans-serif}
      h1,p {width:270px}
      @media (max-width: 500px) { p {margin-left:24px} }
    </style>
    <h1>Rechnungen</h1><p>Dezember 2026</p>
    <button hidden>Details</button>`
  return true
})()
