// Installed on demand in the isolated world of the top frame.
if (globalThis.eupalInstalled) return
globalThis.eupalInstalled = true
let closePrevious
chrome.runtime.onConnect.addListener(port => {
  if (port.name !== 'eupal' || port.sender.id !== chrome.runtime.id) return
  closePrevious?.()
  const controller = new AbortController()
  const listen = (target,type,fn) => target.addEventListener(type,fn,{capture:true,signal:controller.signal})
  const host = document.createElement('div')
  host.setAttribute('aria-hidden','true')
  host.setAttribute('data-eupal-overlay','')
  host.style.cssText = 'all:initial!important;position:fixed!important;inset:0!important;pointer-events:none!important;contain:strict!important;z-index:2147483647!important;display:block!important'
  const canvas = document.createElement('canvas')
  canvas.style.cssText = 'display:block;width:100%;height:100%;pointer-events:none'
  host.attachShadow({mode:'closed'}).append(canvas)
  document.documentElement.append(host)
  let root = document.documentElement
  let snapshot, elements = [], revision=0, timer, picking=false, overlay=true, dead=false
  const clear = () => { canvas.width=1 }
  const post = message => { if (!dead) port.postMessage(message) }
  const changes = new MutationObserver(invalidate)
  const observe = node => changes.observe(node, {subtree:true,childList:true,attributes:true,characterData:true})
  let rootHeight
  const resize = new ResizeObserver(() => {
    if (snapshot && (snapshot.viewport[0]!==innerWidth || snapshot.viewport[1]!==innerHeight ||
      root.getBoundingClientRect().height!==rootHeight)) invalidate()
  })
  function invalidate() {
    if (picking || dead) return
    if (!timer) {
      clear()
      revision++
      post({type:'dirty'})
    }
    // Coalesce a burst without starving pages with a continuous ticker.
    if (!timer) timer = setTimeout(capture,160)
  }
  function capture() {
    if (dead || picking) return
    clearTimeout(timer)
    timer = undefined
    clear()
    revision++
    changes.disconnect()
    resize.disconnect()
    observe(document.documentElement)
    elements = []
    snapshot = undefined
    if (!root.isConnected) {
      post({type:'error',message:'Selection removed. Pick a new element or return to the page.'})
      return
    }
    try {
      const scope = root===document.documentElement ? ':root' : path()(root)
      const data = measure(scope,() => [root],heading,path,null,true,{
        ignore:host, observe, row:el => {
          if (elements.length>=10000) throw Error('More than 10,000 rows. Pick a smaller section.')
          elements.push(el)
        }
      })
      const json = JSON.stringify(data)
      if (json.length>12000000) throw Error('Snapshot too large. Pick a smaller section.')
      snapshot = data
      rootHeight = root.getBoundingClientRect().height
      resize.observe(root)
      // Short panel labels stay separate from the exported CLI measurement.
      const names = {}
      for (const [i,row] of data.rows.entries()) {
        const el = elements[i]
        if (!(row.heading || row.target || row.section) || el.isContentEditable) continue
        const title = row.section ? el.querySelector('h1,h2,h3,h4,h5,h6') : el
        const text = title?.getAttribute('aria-label') ||
          (title?.matches('input,textarea,select') ? '' : title?.innerText)
        if (text) names[i] = text.trim().replace(/\s+/g,' ').slice(0,70)
      }
      post({type:'capture',revision,json,names,canExpand:root!==document.documentElement})
    } catch (error) {
      post({type:'error',message:error.message})
    }
  }
  function endPick(el) {
    if (el) root=el
    picking=false
    post({type:'picking',value:false})
    capture()
  }
  function target(event) {
    return event.composedPath().find(node => node instanceof Element && node!==host)
  }
  listen(window,'pointermove',event => {
    if (picking && target(event)) painter(canvas).pick(target(event))
  })
  for (const type of ['pointerdown','pointerup','mousedown','mouseup','click']) {
    listen(window,type,event => {
      if (!picking) return
      event.preventDefault()
      event.stopImmediatePropagation()
      if (type==='click') endPick(target(event))
    })
  }
  listen(window,'keydown',event => {
    if (picking && event.key==='Escape') {
      event.preventDefault()
      event.stopImmediatePropagation()
      endPick()
    }
  })
  for (const name of ['scroll','resize','transitionend','animationend','load','change','input']) {
    listen(window,name,invalidate)
  }
  listen(document.fonts,'loadingdone',invalidate)
  port.onMessage.addListener(msg => {
    if (dead) return
    if (msg.type==='pick') {
      if (picking) return endPick()
      clearTimeout(timer)
      timer=undefined
      picking=true
      clear()
      post({type:'picking',value:true})
    }
    if (msg.type==='page') return endPick(document.documentElement)
    if (msg.type==='parent') return endPick(root.assignedSlot || root.parentElement || root.getRootNode().host)
    if (msg.type==='refresh') return endPick()
    if (msg.type==='overlay') {
      overlay=msg.value
      if (!overlay) clear()
    }
    if (picking || !snapshot || msg.revision!==revision) return
    if (msg.type==='draw' && overlay) painter(canvas).render(snapshot,msg)
    if (msg.type==='reveal') {
      const el = elements[msg.id]
      if (el?.isConnected) el.scrollIntoView({block:'center',inline:'nearest',behavior:'instant'})
    }
  })
  function dispose() {
    if (dead) return
    dead=true
    clearTimeout(timer)
    controller.abort()
    changes.disconnect()
    resize.disconnect()
    host.remove()
    snapshot=undefined
    elements=[]
    port.disconnect()
    closePrevious=undefined
  }
  closePrevious=dispose
  listen(window,'pagehide',dispose)
  port.onDisconnect.addListener(dispose)
  capture()
})
