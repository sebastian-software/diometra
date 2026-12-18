// Installed on demand in the isolated world of the top frame.
if (globalThis.diometraInstalled) return
globalThis.diometraInstalled = true
let closePrevious
chrome.runtime.onConnect.addListener(port => {
  if (port.name !== 'diometra' || port.sender.id !== chrome.runtime.id) return
  closePrevious?.()
  const session=createCapture(message=>port.postMessage(message))
  const dispose=()=>{
    window.removeEventListener('pagehide',dispose)
    session.dispose()
    port.disconnect()
    if (closePrevious===dispose) closePrevious=undefined
  }
  closePrevious=dispose
  window.addEventListener('pagehide',dispose,{once:true})
  port.onDisconnect.addListener(dispose)
  port.onMessage.addListener(session.send)
  session.capture()
})
