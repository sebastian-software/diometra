// The extension supplies an external page connection. The embedded version
// uses a local capture and mounts the same UI inside a floating shadow tree.
function defineInspector(start) {
  if (customElements.get('diometra-inspector')) return
  customElements.define('diometra-inspector', class DiometraInspector extends HTMLElement {
    constructor() {
      super()
      const root = this.attachShadow({mode:'open'})
      root.innerHTML = /* MARKUP */
    }
    connectedCallback() {
      if (!start || this.controller) return
      this.controller = new AbortController()
      const {signal} = this.controller
      const root = this.shadowRoot
      const sheet = root.querySelector('.sheet')
      sheet.classList.add('floating')
      this.style.cssText = 'all:initial!important;position:fixed!important;inset:0!important;pointer-events:none!important;z-index:2147483647!important'
      const grip = root.getElementById('grip')
      const fold = root.getElementById('fold')
      const place = (left,top) => {
        // CSS keeps the panel in view even before the next resize event.
        sheet.style.left = 'clamp(0px,'+left+'px,100vw - var(--diometra-width))'
        sheet.style.top = Math.max(0,Math.min(innerHeight-sheet.offsetHeight,top))+'px'
      }
      const fit = () => place(sheet.offsetLeft,sheet.offsetTop)
      window.addEventListener('resize',fit,{signal})
      grip.onpointerdown = e => {
        if (e.button!==0) return
        const dx = e.clientX-sheet.offsetLeft, dy = e.clientY-sheet.offsetTop
        grip.setPointerCapture(e.pointerId)
        grip.onpointermove = move => place(move.clientX-dx,move.clientY-dy)
        grip.onlostpointercapture = () => {grip.onpointermove=null}
      }
      grip.onkeydown = e => {
        if (!['ArrowUp','ArrowDown','ArrowLeft','ArrowRight'].includes(e.key)) return
        e.preventDefault()
        const step=e.shiftKey?80:16
        place(sheet.offsetLeft+({ArrowLeft:-step,ArrowRight:step}[e.key]||0),
          sheet.offsetTop+({ArrowUp:-step,ArrowDown:step}[e.key]||0))
      }
      fold.onclick = () => {
        fit()
        const folded=sheet.classList.toggle('folded')
        fold.setAttribute('aria-expanded',String(!folded))
        fold.setAttribute('aria-label',folded?'Expand inspector':'Collapse inspector')
        fold.textContent=folded?'+':'−'
        fit()
      }
      root.getElementById('close').onclick = () => this.remove()
      root.addEventListener('keydown',event=>{
        if (event.key==='Escape' && !event.defaultPrevented) this.remove()
      },{signal})
      start(this,signal).catch(error=>{
        if (!signal.aborted) root.getElementById('headline').textContent=error.message
      })
    }
    disconnectedCallback() {
      this.controller?.abort()
      this.controller = undefined
      this.dispatchEvent(new Event('diometra-close'))
    }
  })
}
