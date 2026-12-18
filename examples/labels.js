(() => {
  document.body.innerHTML = '<x-email id="contact"></x-email><button>Continue</button>'
  const root = document.querySelector('#contact').attachShadow({ mode: 'open' })
  root.innerHTML = `
    <label for="email">Email</label>
    <input id="email" type="email" aria-label="Phone">
  `
  return true
})()
