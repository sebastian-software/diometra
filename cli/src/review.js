// Opt-in review for a trusted local page. No network, persistence or code edits.
(action => {
  if (location.href !== 'about:blank' && !['localhost','127.0.0.1','[::1]'].includes(location.hostname))
    return {status:'unavailable', reason:'localOnly'}
  const key = Symbol.for('eupal.review.1')
  const current = window[key]
  if (current) {
    const notes = current.list()
    if (action === 'stop') current.close()
    return {status:action === 'stop' ? 'stopped' : 'active', notes}
  }
  if (action !== 'start') return {status:'inactive',notes:[]}

  const host = document.createElement('div')
  host.style.cssText = 'all:initial!important;position:fixed!important;inset:0!important;z-index:2147483647!important;pointer-events:none!important'
  const root = host.attachShadow({mode:'closed'})
  root.innerHTML = `
    <style>
      *{box-sizing:border-box;font:14px/1.45 system-ui,sans-serif}
      aside{position:fixed;right:16px;bottom:16px;max-width:calc(100vw - 32px);width:294px;
        background:#fff;color:#17233b;border:1px solid #d6dae1;border-radius:14px;
        box-shadow:0 12px 40px #18274829;pointer-events:auto;padding:14px}
      header,footer{display:flex;align-items:center;justify-content:space-between;gap:8px}
      strong{font-weight:680}
      small{display:block;color:#46546a;font-size:13px;margin:6px 0 10px;overflow-wrap:anywhere}
      button{cursor:pointer;border:none;background:#ecf0f7;color:#15223c;padding:7px 12px;border-radius:8px}
      button.primary{background:#214cad;color:white}
      textarea{width:100%;padding:8px;border:1px solid #8291a8;border-radius:8px;margin:0 0 10px;resize:vertical;color:#17233b;background:white}
      :focus-visible{outline:3px solid #cb6400;outline-offset:2px}
      #box{position:fixed;outline:2px solid #235de4;background:#235de417}
      i{position:fixed;display:grid;place-items:center;border-radius:50%;width:24px;height:24px;border:2px solid white;
        color:white;background:#214cad;box-shadow:0 1px 5px #15223c55;font-weight:700}
    </style>
    <div id="box" hidden></div>
    <aside aria-label="Page comments">
      <header><strong>Page comments</strong><span aria-live="polite"></span></header>
      <small>Click an element to leave a note.</small>
      <textarea hidden rows="3" maxlength="2000" aria-label="Comment" placeholder="Add a comment"></textarea>
      <footer><button id="cancel">Pause</button><button class="primary" id="save" hidden>Save note</button></footer>
    </aside>`
  document.documentElement.append(host)
  const $ = sel => root.querySelector(sel)
  const box = $('#box'), field = $('textarea'), save = $('#save'), cancel = $('#cancel')
  const notes = [], abort = new AbortController()
  let selected, hovered, picking = true
  const path = el => {
    const parts = []
    for (let e = el; e; e = e.parentElement) {
      if (e.id && document.querySelectorAll('#' + CSS.escape(e.id)).length === 1) {
        parts.unshift('#' + CSS.escape(e.id))
        break
      }
      const n = e.parentElement ? Array.from(e.parentElement.children).indexOf(e)+1 : 1
      parts.unshift(CSS.escape(e.localName) + ':nth-child(' + n + ')')
    }
    return parts.join(' > ')
  }
  function paint() {
    const el = selected || hovered
    box.hidden = !el?.isConnected
    if (!box.hidden) {
      const r = el.getBoundingClientRect()
      Object.assign(box.style,{left:r.x+'px',top:r.y+'px',width:r.width+'px',height:r.height+'px'})
    }
    for (const {element, pin} of notes) {
      pin.hidden = !element.isConnected
      if (pin.hidden) {pin.style.display='none';continue}
      const r = element.getBoundingClientRect()
      Object.assign(pin.style,{display:'grid',left:Math.max(0,r.left-12)+'px',top:(r.top-12)+'px'})
    }
  }
  function render() {
    $('span').textContent = String(notes.length)
    $('small').textContent = selected ? path(selected) : picking ? 'Click an element to leave a note.' : 'Selection paused.'
    field.hidden = save.hidden = !selected
    cancel.textContent = selected ? 'Cancel' : picking ? 'Pause' : 'Select element'
    paint()
  }
  const listen = (event,fn) => window.addEventListener(event,fn,{capture:true,signal:abort.signal})
  listen('pointermove', e => {
    if (!picking || selected) return
    hovered = e.target === host ? null : e.target
    paint()
  })
  listen('click', e => {
    if (!picking || selected || e.target === host || !(e.target instanceof Element)) return
    e.preventDefault()
    e.stopImmediatePropagation()
    selected = e.target
    render()
    field.focus()
  })
  function reset() { selected = hovered = null; field.value = ''; render() }
  listen('keydown', e => {
    if (e.key === 'Escape') {picking = false; reset()}
  })
  listen('scroll',paint)
  listen('resize',paint)
  cancel.onclick = () => {picking = selected ? true : !picking; reset()}
  save.onclick = () => {
    if (!selected?.isConnected || !field.value.trim()) return
    const r = selected.getBoundingClientRect()
    const pin = document.createElement('i')
    pin.textContent = String(notes.length+1)
    root.append(pin)
    notes.push({element:selected,pin,note:{id:notes.length+1,selector:path(selected),
      comment:field.value.trim(),viewport:[innerWidth,innerHeight],scroll:[scrollX,scrollY],
      rect:{x:r.x,y:r.y,width:r.width,height:r.height}}})
    reset()
    cancel.focus()
  }
  window[key] = {
    list:() => notes.map(({element,note}) => ({...note,connected:element.isConnected})),
    close:() => {abort.abort();host.remove();delete window[key]}
  }
  render()
  return {status:'active',notes:[]}
})
