((selector,select,read) => {
  const targets=select(selector)
  if (targets.length!==1) return null
  const el=targets[0]
  if (!el.matches('h1,h2,h3,h4,h5,h6,legend,[role="heading"]') || !el.checkVisibility()) return null
  const x=scrollX, y=scrollY
  const original=read(el), before=el.getAttribute('style')
  const variants={original}
  try {
    el.style.setProperty("transition","none","important")
    el.style.setProperty('font-size',original.fontSize*0.85+'px','important')
    variants.smaller=read(el)
    el.style.setProperty('max-width','none','important')
    variants.both=read(el)
    el.style.setProperty('font-size',original.fontSize+'px','important')
    variants.wider=read(el)
  } finally {
    // Restore the original geometry before enabling transitions again.
    el.style.setProperty('max-width',original.maxWidth,'important')
    el.style.setProperty('font-size',original.fontSize+'px','important')
    el.getBoundingClientRect()
    // Flush Chromium's lazily serialized CSSOM attribute before removing it.
    el.getAttribute('style')
    if(before===null) el.removeAttribute('style')
    else el.setAttribute('style',before)
    el.getBoundingClientRect()
    if (scrollX!==x || scrollY!==y) scrollTo({left:x,top:y,behavior:'instant'})
  }
  if(el.getAttribute('style')!==before || JSON.stringify(read(el))!==JSON.stringify(original)) throw Error('unstable heading')
  return variants
})
