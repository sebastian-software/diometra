// Sample in the paired viewport. Return counts and geometry, never paragraph bodies.
function (unnamed) {
  const view = r => r.bottom>0 && r.top<innerHeight && r.right>0 && r.left<innerWidth
  const context = (el,r,text) => {
    const paint=this.paint(el)
    return {text:text.slice(0,48),rect:[r.x,r.y,r.width,r.height],inViewport:view(r),
      fg:paint?.foreground,bg:paint?.background}
  }
  const controls=unnamed.map(row=>{
    const el=this.rowRefs[row]?.deref()
    if (!el?.isConnected) return null
    const text=el.matches('button,a,summary') && !el.isContentEditable ? el.innerText.trim() : ''
    return context(el,el.getBoundingClientRect(),text)
  })
  const offscreen=[], range=document.createRange()
  const items=[], segmenter=new Intl.Segmenter('und',{granularity:'grapheme'})
  let budget=6000, observed=0, limited=false, sampled=0
  function paragraph(el,row) {
    const walker=document.createTreeWalker(el,NodeFilter.SHOW_TEXT)
    let line, nodes=0
    const lines=[]
    for(let node; (node=walker.nextNode());) {
      if (++nodes>256) return null
      const owner=node.parentElement
      if (owner.closest('pre,script,style,textarea,select,rt') ||
          !owner.checkVisibility({opacityProperty:true,visibilityProperty:true})) continue
      const css=getComputedStyle(owner)
      if (css.writingMode!=='horizontal-tb' || css.transform!=='none' ||
          (owner!==el && (css.float!=='none' || css.position==='absolute' || css.position==='fixed'))) continue
      if (!node.length) continue
      // Do not export incomplete lines when the measurement budget runs out.
      if(node.length>budget*8) return null
      for (const {index,segment} of segmenter.segment(node.data)) {
        if (--budget<0) return null
        range.setStart(node,index)
        range.setEnd(node,index+segment.length)
        // A collapsed wrap space can return two zero-width boxes on
        // different baselines. Their union is a fictitious full-width glyph.
        const r=Array.from(range.getClientRects()).find(r=>r.width>0 && r.height>0)
        if (!r) continue
        const y=r.top+r.height/2
        if (!line || Math.abs(line.y-y)>Math.min(line.height,r.height)*0.48) {
          line={y,height:r.height,chars:0,left:r.left,right:r.right}
          lines.push(line)
          if (lines.length>48) return null
        }
        line.chars++
        line.left=Math.min(line.left,r.left)
        line.right=Math.max(line.right,r.right)
      }
    }
    if (!lines.length) return null
    return {row,characters:lines.map(l=>l.chars),widthsPx:lines.map(l=>Math.round(l.right-l.left))}
  }
  // Iterate registered rows only. Author styles, hidden content and user
  // editing surfaces can make DOM text different from rendered text.
  for (let row=0; row<this.rowRefs.length; row++) {
    const el=this.rowRefs[row].deref()
    if (!el?.isConnected || el.isContentEditable || el.closest('pre,textarea,select,script,style')) continue
    const p=el.matches('p,[role="paragraph"]')
    if (!p && sampled>=256) continue
    const r=el.getBoundingClientRect()
    if (!r.height || !r.width) continue
    if (view(r)) {
      if (!p) continue
      observed++
      if (items.length>=12 || budget<=0 || !el.checkVisibility({opacityProperty:true,visibilityProperty:true})) {
        limited=true
        continue
      }
      const result=paragraph(el,row)
      if (result) items.push(result)
      else limited=true
    } else if (sampled<256 && el.checkVisibility({opacityProperty:true,visibilityProperty:true})) {
      const node=Array.prototype.find.call(el.childNodes,n=>n.nodeType===3 && n.data.trim())
      if (!node) continue
      range.selectNodeContents(node)
      if (!range.getBoundingClientRect().width) continue
      sampled++
      const info=context(el,r,node.data.trim())
      if (info.fg && info.bg) {
        const css=getComputedStyle(el)
        offscreen.push({...info,row,px:parseFloat(css.fontSize),weight:parseFloat(css.fontWeight)})
      }
    }
  }
  return {controls,offscreen,sampled,prose:{observed,limited,items}}
}
