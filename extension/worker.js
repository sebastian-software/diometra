chrome.action.onClicked.addListener(tab => {
  chrome.sidePanel.open({windowId:tab.windowId}).then(() => {
    // An already open panel can reconnect after navigation or a tab change.
    chrome.runtime.sendMessage({type:'inspect', windowId:tab.windowId, tabId:tab.id}).catch(() => {})
  })
})
