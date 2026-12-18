let wasm
async function startInspector(host,signal) {
  const root=host.shadowRoot
  wasm ??= WebAssembly.compile(Uint8Array.from(atob('/* WASM */'),c=>c.charCodeAt(0)))
  const engine=await WebAssembly.instantiate(await wasm)
  if (signal.aborted) return
  const capture=createCapture(msg=>ui.receive(msg),host)
  signal.addEventListener('abort',capture.dispose,{once:true})
  const ui=createUI(root,engine.exports,capture.send,()=>true,capture.capture)
  capture.capture()
  const tool=host.getAttribute('instrument')
  if (['targets','rhythm','wrapping'].includes(tool)) root.querySelector('[data-tool="'+tool+'"]').click()
  if (host.hasAttribute('webmcp') && document.modelContext?.registerTool) {
    // Limit discovery to the active inspector. No selectors, text or live DOM actions.
    try {
      await document.modelContext.registerTool({
        name:'diometra_summary',
        description:'Read aggregate target spacing, rhythm and wrapping counts from the open Diometra inspector.',
        inputSchema:{type:'object',properties:{},additionalProperties:false},
        execute:async()=>{
          const s=ui.summary()
          if (!s || signal.aborted) throw Error('Diometra measurement unavailable')
          return {viewport:s.viewport,targets:s.targets,rhythm:s.rhythm,wrapping:s.wrapping}
        }
      },{signal})
    } catch (error) {
      if (!signal.aborted) console.warn('Diometra WebMCP registration unavailable',error)
    }
  }
}

function define() { defineInspector(startInspector) }

function mount({instrument='targets',webmcp=false}={}) {
  define()
  const existing=document.querySelector('diometra-inspector')
  if (existing) return existing
  const element=document.createElement('diometra-inspector')
  element.setAttribute('instrument',instrument)
  element.toggleAttribute('webmcp',webmcp)
  document.documentElement.append(element)
  return element
}

function unmount() { document.querySelector('diometra-inspector')?.remove() }
