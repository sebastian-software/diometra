const $ = id => document.getElementById(id)
const tools = [...document.querySelectorAll('[data-tool]')]
const {id:windowId} = await chrome.windows.getCurrent()
let port, tabId, engine, state, selected, epoch=0, limit=30, instrument='targets'
const encode = new TextEncoder()
const decode = new TextDecoder()
const px = n => n==null ? '–' : +n.toFixed(1)+' px'
const scopeLabel = selector => selector===':root' ? 'Whole page' : selector
const send = msg => port?.postMessage(msg)

function analyze(json) {
  const bytes = encode.encode(json)
  const input = engine.reserve_input(bytes.length)
  new Uint8Array(engine.memory.buffer,input,bytes.length).set(bytes)
  const len = engine.measure()
  const data = JSON.parse(decode.decode(new Uint8Array(engine.memory.buffer,engine.result_ptr(),len)))
  if (data.error) throw Error(data.error)
  return data
}

function reset(message) {
  state=undefined
  selected=undefined
  $('headline').textContent=message
  $('scope').textContent='Current page'
  $('meta').textContent='Local measurement · CSS pixels'
  for (const id of ['note','facts','items','legend','status']) $(id).replaceChildren()
  $('more').hidden=true
  $('save').disabled=true
  $('parent').disabled=true
  $('page').disabled=!port
  $('pick').disabled=!port
}
function picking(value) {
  $('pick').setAttribute('aria-pressed',String(value))
  $('pick').querySelector('span').textContent=value ? 'Cancel' : 'Pick element'
  $('status').textContent=value ? 'Click an element in the page. Esc cancels.' : ''
}
function detach(message) {
  ++epoch
  port?.disconnect()
  port=undefined
  tabId=undefined
  picking(false)
  reset(message)
}

function draw(reveal=false) {
  if (!state || state.dirty) return
  const {revision,data} = state
  const items = data[instrument]
  const id = items.find(item => state.elements[item.id]===selected)?.id
  if ($('overlay').checked) send({type:'draw',revision,instrument,items,diameter:data.summary.targets.diameter,selected:id})
  if (reveal && id!=null) send({type:'reveal',revision,id})
}

function facts(values) {
  $('facts').replaceChildren()
  for (const [label,value] of Object.entries(values)) {
    const node = document.createElement('div')
    const count = document.createElement('b'), title = document.createElement('small')
    count.textContent=value
    title.textContent=label
    node.append(count,title)
    $('facts').append(node)
  }
}

function render() {
  if (!state) return
  const {data,snapshot,elements} = state
  const items=data[instrument]
  const {rows} = snapshot
  const t = data.summary.targets
  if (instrument==='targets') {
    $('headline').textContent='Target spacing'
    $('note').textContent='Do small controls have enough room? Circles show the 24 px spacing test.'
    facts({Controls:t.candidates,Small:t.small,Intersecting:t.intersectingTargets})
    $('legend').textContent=`Orange marks intersections. ${t.unsampled} unsampled · ${t.hitMismatch} hit mismatches. ${t.truncated?'Pair limit reached. ':''}Check inline links and controls outside this scope.`
  } else if (instrument==='rhythm') {
    $('headline').textContent='Vertical rhythm'
    $('note').textContent='Compare the space before a group with the space inside it.'
    facts({Measurements:items.length,Paired:items.filter(i => i.outer!=null && i.inner!=null).length})
    $('legend').textContent='Blue shows the preceding gap. Green shows the inner gap. A dash means unavailable.'
  } else {
    $('headline').textContent='Heading wraps'
    $('note').textContent='See the line fragments Chrome laid out for each heading.'
    const w=data.summary.wrapping
    facts({Headings:w.headings,Multiline:w.multiline,Unknown:w.unknown})
    $('legend').textContent='Green outlines text fragments. Select a row to reveal the heading.'
  }
  const focused = $('items').contains(document.activeElement) ? document.activeElement.title : null
  $('items').replaceChildren()
  const ordered = instrument==='targets' ? [...items].sort((a,b)=>b.intersections-a.intersections || b.small-a.small) : items
  for (const item of ordered.slice(0,limit)) {
    const row=rows[item.id]
    const entry=document.createElement('li'), button=document.createElement('button')
    const name=document.createElement('b'), value=document.createElement('span')
    button.className='row'
    button.title='Reveal '+row.selector
    button.setAttribute('aria-current',String(selected===elements[item.id]))
    name.textContent=state.names[item.id] || row.selector.split(' > ').at(-1).split(' >>> ').at(-1)
    if (instrument==='targets') {
      value.textContent=`${+row.rect[2].toFixed(1)} × ${+row.rect[3].toFixed(1)}${item.intersections?' · overlap':''}`
      if (item.intersections) button.classList.add('hot')
    } else if (instrument==='rhythm') value.textContent=px(item.outer)+' / '+px(item.inner)
    else value.textContent=item.widths ? `${item.widths.length} line${item.widths.length===1?'':'s'} · ${px(row.heading.fontSize)}` : 'Unknown'
    button.onclick=() => {
      selected=elements[item.id]
      for (const b of $('items').querySelectorAll('button')) b.setAttribute('aria-current',String(b===button))
      draw(true)
    }
    button.append(name,value)
    entry.append(button)
    $('items').append(entry)
    if (focused && button.title===focused) button.focus({preventScroll:true})
  }
  $('more').hidden=ordered.length<=limit
  if (!items.length) $('legend').textContent='No matching elements here. Try a parent or the whole page.'
  draw()
}

function receive(msg) {
  if (msg.type==='picking') return picking(msg.value)
  if (msg.type==='error') return reset(msg.message)
  if (msg.type==='dirty') {
    if (state) state.dirty=true
    $('status').textContent='Updating…'
    $('save').disabled=true
    return
  }
  if (msg.type!=='capture') return
  try {
    const {json,revision,canExpand} = msg
    const snapshot=JSON.parse(json)
    const data=analyze(json)
    if (state?.snapshot.scope!==snapshot.scope) {selected=undefined;limit=30}
    state={snapshot,json,revision,data,names:msg.names,elements:snapshot.rows.map(r=>r.selector)}
    $('scope').textContent=scopeLabel(snapshot.scope)
    $('scope').title=snapshot.scope
    $('parent').disabled=$('page').disabled=!canExpand
    $('pick').disabled=$('save').disabled=false
    $('status').textContent=''
    $('meta').textContent=`${snapshot.viewport.join(' × ')} · ${snapshot.rows.length} rows · Live`
    render()
  } catch (error) {
    reset('Measurement unavailable')
    $('status').textContent=error.message
  }
}

const prompt='Click Eupal in the toolbar to inspect this tab.'
async function connect(requested) {
  if (!engine) return
  detach('Measuring…')
  const current=epoch
  try {
    const [tab]=await chrome.tabs.query({active:true,windowId})
    if (epoch!==current || !tab || (requested && requested!==tab.id)) return
    tabId=tab.id
    const [frame]=await chrome.scripting.executeScript({target:{tabId},files:['content.js']})
    if (epoch!==current) return
    port=chrome.tabs.connect(tabId,{name:'eupal',documentId:frame.documentId})
    port.onMessage.addListener(msg => { if (epoch===current) receive(msg) })
    port.onDisconnect.addListener(() => {
      if (epoch===current) detach(prompt)
    })
    send({type:'overlay',value:$('overlay').checked})
  } catch {
    if (epoch===current) {
      detach(prompt)
      $('note').textContent='Open a regular web page. Chrome restricts access to browser pages and the Web Store.'
    }
  }
}

for (const tool of tools) tool.onclick=() => {
  instrument=tool.dataset.tool
  selected=undefined
  limit=30
  for (const b of tools) b.setAttribute('aria-pressed',String(b===tool))
  render()
}
for (const type of ['pick','page','parent']) $(type).onclick=()=>send({type})
$('refresh').onclick=()=>port ? send({type:'refresh'}) : connect()
$('overlay').onchange=()=>{send({type:'overlay',value:$('overlay').checked});draw()}
$('more').onclick=()=>{limit+=30;render()}
$('save').onclick=()=>{
  if (!state || state.dirty) return
  const url=URL.createObjectURL(new Blob([state.json],{type:'application/json'}))
  const link=document.createElement('a')
  link.href=url
  link.download=`eupal-${Date.now()}.json`
  link.click()
  setTimeout(()=>URL.revokeObjectURL(url),30000)
}
chrome.tabs.onActivated.addListener(tab=>{
  if (tab.windowId===windowId && tab.tabId!==tabId) detach(prompt)
})
chrome.runtime.onMessage.addListener(message=>{
  if (message.type==='inspect' && message.windowId===windowId) connect(message.tabId)
})
window.addEventListener('pagehide',()=>detach(prompt))
try {
  const result=await WebAssembly.instantiateStreaming(fetch('eupal.wasm'))
  engine=result.instance.exports
  await connect()
} catch {
  reset('Could not start the Rust module.')
}
