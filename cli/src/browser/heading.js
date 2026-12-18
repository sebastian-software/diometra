(el => {
  const c=getComputedStyle(el), range=document.createRange(), fragments=[]
  const walker=document.createTreeWalker(el,NodeFilter.SHOW_TEXT)
  let truncated=false
  for(let n=walker.nextNode();n;n=walker.nextNode()){
    if(getComputedStyle(n.parentElement).visibility!=='visible') continue
    range.selectNodeContents(n)
    for(const r of range.getClientRects()) {
      if(r.width && r.height) fragments.push([r.x,r.y,r.width,r.height])
      if(fragments.length>=512) {truncated=true;break}
    }
    if(truncated) break
  }
  return {fragments,truncated,writingMode:c.writingMode,wrap:c.textWrap,
    fontSize:parseFloat(c.fontSize),lineHeight:c.lineHeight,maxWidth:c.maxWidth,
    hardBreak:!!el.querySelector('br'),width:el.getBoundingClientRect().width}
})
