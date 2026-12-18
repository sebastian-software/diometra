(async url => {
  const u = new URL(url)
  if (u.origin !== location.origin || u.username || u.password) return 'crossOrigin'
  try {
    const response = await fetch(u, {mode:'same-origin', credentials:'omit', redirect:'error',
      referrerPolicy:'no-referrer',signal:AbortSignal.timeout(3000)})
    if (!response.ok || !response.body) return 'unavailable'
    const reader = response.body.getReader(), decoder = new TextDecoder('utf-8', {fatal:true})
    let text = '', size = 0
    while (true) {
      const {done,value} = await reader.read()
      if (done) return {text:text+decoder.decode()}
      size += value.byteLength
      if (size > 4194304) { await reader.cancel(); return 'tooLarge' }
      text += decoder.decode(value,{stream:true})
    }
  } catch { return 'unavailable' }
})
