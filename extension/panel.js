const root = document.querySelector('diometra-inspector').shadowRoot
const $ = id => root.getElementById(id)
const {id:windowId} = await chrome.windows.getCurrent()
let port,tabId,epoch=0,engine,ui
// Only this extension page can request the local destination. The content
// script never receives a handle and cannot initiate a write.
let destination
const share = document.createElement('button')
share.textContent='Save for agent'
share.title='Choose a local JSON file for diometra mcp --snapshot. Each click writes one snapshot.'
if (window.showSaveFilePicker) root.querySelector('footer div').append(share)
share.onclick = async () => {
  const snapshot = ui?.exportJSON()
  if (!snapshot) { $('status').textContent='Wait for a current measurement.'; return }
  const current=epoch
  share.disabled=true
  try {
    const handle=destination || await window.showSaveFilePicker({
      suggestedName:'diometra-review.json',
      types:[{description:'Diometra measurement',accept:{'application/json':['.json']}}]
    })
    if (current!==epoch) return
    const writer=await handle.createWritable()
    if (current!==epoch) { await writer.abort(); return }
    await writer.write(snapshot)
    if (current!==epoch) { await writer.abort(); return }
    await writer.close()
    if (current!==epoch) return
    destination=handle
    share.textContent='Update file'
    $('status').textContent='Saved '+handle.name+'. Only an explicit update replaces it.'
  } catch (error) {
    if (current===epoch && error.name!=='AbortError') {
      destination=undefined
      share.textContent='Save for agent'
      $('status').textContent='Could not write the file. Try Export JSON.'
    }
  } finally { share.disabled=false }
}

function detach(message) {
  destination=undefined
  share.textContent='Save for agent'
  ++epoch
  port?.disconnect()
  port=undefined
  tabId=undefined
  ui?.picking(false)
  ui?.reset(message)
}

const prompt='Click Diometra in the toolbar to inspect this tab.'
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
    port=chrome.tabs.connect(tabId,{name:'diometra',documentId:frame.documentId})
    port.onMessage.addListener(msg => { if (epoch===current) ui.receive(msg) })
    port.onDisconnect.addListener(() => {
      if (epoch===current) detach(prompt)
    })
    port.postMessage({type:'overlay',value:$('overlay').checked})
  } catch {
    if (epoch===current) {
      detach(prompt)
      $('note').textContent='Open a regular web page. Chrome restricts access to browser pages and the Web Store.'
    }
  }
}

chrome.tabs.onActivated.addListener(tab=>{
  if (tab.windowId===windowId && tab.tabId!==tabId) detach(prompt)
})
chrome.runtime.onMessage.addListener(message=>{
  if (message.type==='inspect' && message.windowId===windowId) connect(message.tabId)
})
window.addEventListener('pagehide',()=>detach(prompt))
try {
  const result=await WebAssembly.instantiateStreaming(fetch('diometra.wasm'))
  engine=result.instance.exports
  ui=createUI(root,engine,msg=>port?.postMessage(msg),()=>Boolean(port),connect)
  await connect()
} catch {
  $('headline').textContent='Could not start the Rust module.'
}
