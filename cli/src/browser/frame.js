// The returned object stays in a CDP object group. Only the frozen
// projection crosses the wire. Retaining a shot must not pin detached nodes.
((options, select, inspect) => {
  const fields = ['typography','contrast', ...(options.freezeCss || []).map(name => 'css:' + name)]
  function sample() {
    const view = visualViewport
    if (view.scale !== 1) throw Error('pinch zoom unsupported')
    const viewport = {x:view.pageLeft, y:view.pageTop, width:innerWidth, height:innerHeight}
    const page = {x:0, y:0, width:Math.max(document.documentElement.scrollWidth,innerWidth),
      height:Math.max(document.documentElement.scrollHeight,innerHeight)}
    let clip = viewport
    if (options.fullPage) clip = page
    if (options.region) clip = {...options.region, x:options.region.x+viewport.x, y:options.region.y+viewport.y}
    const box = r => ({x:r.x+scrollX, y:r.y+scrollY, width:r.width, height:r.height})
    if (options.selector) {
      const nodes = select(options.selector)
      if (nodes.length !== 1) throw Error('expected exactly one element')
      clip = box(nodes[0].getBoundingClientRect())
    }
    const refs = [], boxes = [], styles = [], ids = new Map()
    // Intern repeated projections before crossing CDP. Avoid copying large
    // values (e.g. data URLs) into every frame or leaking them through locate.
    let remaining = 4_000_000
    function styleId(el) {
      const {typography, css, contrast} = inspect.call(el, fields)
      const style = {typography, css, contrast}
      if (css) for (const [name, value] of Object.entries(css)) {
        if (value.length > 4096) delete css[name]
      }
      const key = JSON.stringify(style)
      if (ids.has(key)) return ids.get(key)
      if (key.length > remaining) return null
      remaining -= key.length
      ids.set(key, styles.length)
      return styles.push(style) - 1
    }
    const root=document.scrollingElement || document.documentElement
    const overflowX=Math.max(0,root.scrollWidth-root.clientWidth)
    const rtl=overflowX>0 && getComputedStyle(root).direction==='rtl'
    const clientWidth=root.clientWidth
    const edge = rect => rtl ? -rect.x : rect.x+rect.width-clientWidth
    const overhangs=[]
    let observed=0, excluded=0
    function visit(container, depth) {
      for (const el of container.children) {
        const rect = box(el.getBoundingClientRect())
        if (overflowX && el!==root && rect.width && rect.height && edge(rect)>=.5) {
          observed++
          if (overhangs.length<512) overhangs.push({el,rect})
        }
        if (rect.width && rect.height && rect.x < clip.x+clip.width && rect.x+rect.width > clip.x &&
            rect.y < clip.y+clip.height && rect.y+rect.height > clip.y) {
          const css = getComputedStyle(el)
          if (css.visibility === 'visible' && css.opacity !== '0') {
            boxes.push({tag:el.localName, host:el.getRootNode().host?.localName, part:el.getAttribute('part')||undefined,
              structure:inspect.call(el,['dom','identity','attributes']),
              field:el.matches('input,textarea,select,[role="textbox"],[role="combobox"]') || undefined,
              component:inspect.call(el,['component']).component || undefined,
              control:el.matches('button,input,textarea,select,a[href],[tabindex],[aria-expanded],[aria-pressed],summary,[role="button"]')
                ? inspect.call(el,['control']).control : undefined,
              depth, rect, pointerEvents:css.pointerEvents, styleId:styleId(el)})
            refs.push(new WeakRef(el))
          }
        }
        if (el.shadowRoot) visit(el.shadowRoot,depth+1)
        visit(el,depth+1)
      }
    }
    if (options.index !== false) visit(document,0)
    // Bound the viewport work even for a full-page raster. Prefer titles
    // and controls. The identical second pass detects changing overlays.
    const index=new Map(refs.map((ref,i)=>[ref.deref(),i]))
    const priority=[[],[],[]]
    // Capture direct text only, with the exact Range boxes in document CSS px.
    // Avoid reading values, editable text and masked text. Keep the two
    // passes bounded even on full-page screenshots.
    const range=document.createRange()
    let remainingFragments=2048
    function freezeText(el, item) {
      if (!remainingFragments || el.isContentEditable ||
          el.matches('input,textarea,select,option,script,style,noscript') ||
          !el.firstChild) return
      const fragments=[]
      let scanned=0
      for (const node of el.childNodes) {
        if (++scanned>64 || fragments.length>=4 || !remainingFragments) break
        if (node.nodeType!==3 || node.length>1024 || !node.data.trim()) continue
        if (getComputedStyle(el).webkitTextSecurity!=='none') return
        range.selectNodeContents(node)
        const rects=Array.from(range.getClientRects()).filter(r=>r.width && r.height).map(box)
        if (!rects.length || rects.length>8 || rects.some(r=>r.x<clip.x || r.y<clip.y ||
            r.x+r.width>clip.x+clip.width || r.y+r.height>clip.y+clip.height)) continue
        const value=node.data.trim().replace(/\s+/g,' ')
        fragments.push({text:value.length>72 ? value.slice(0,71)+'…' : value,rects})
        remainingFragments--
      }
      if (fragments.length) item.inkFragments=fragments
    }
    for (const [el,i] of index) {
      const parent=el.assignedSlot || el.parentElement || el.getRootNode().host
      if(index.has(parent)) {
        const owner=index.get(parent)
        boxes[i].parentIndex=owner
        const fg=styles[boxes[i].styleId]?.contrast?.foreground
        const base=styles[boxes[owner].styleId]?.contrast?.foreground
        if (fg && base && fg.some((v,j)=>v!==base[j]) &&
            Array.prototype.some.call(el.childNodes,n=>n.nodeType===3 && /\S/.test(n.data))) {
          const other=boxes[owner].otherInk ||= []
          if (other.length<4) other.push(i)
        }
      }
      freezeText(el,boxes[i])
      const r=boxes[i].rect
      if (r.x>=viewport.x+viewport.width || r.y>=viewport.y+viewport.height ||
          r.x+r.width<=viewport.x || r.y+r.height<=viewport.y) continue
      const level=el.matches('h1,h2,h3,h4,h5,h6,[role="heading"]') ? 0 :
        el.matches('a,button,input,select,textarea,[tabindex],[role="button"],label') ? 1 : 2
      priority[level].push(i)
    }
    // A heading often delegates its text to a span of the same color.
    // Link actual measured ranges, never assign their pixels to a wrapper.
    for (let i=0;i<boxes.length;i++) {
      if (!boxes[i].inkFragments) continue
      let parent=boxes[i].parentIndex
      for (let level=0;level<4 && parent!==undefined;level++) {
        const owner=boxes[parent]
        if (owner.inkFragments) break
        const other=owner.otherInk ||= []
        if (other.length<4 && !other.includes(i)) other.push(i)
        parent=owner.parentIndex
      }
    }
    const sampleElement = i => {
      const el=refs[i].deref()
      const {visibility,textRuns}=inspect.call(el,['visibility','textRuns'],index)
      if (!el.isContentEditable && !el.matches('input,textarea,select,option')) {
        const node=Array.prototype.find.call(el.childNodes,n=>n.nodeType===3 && n.data.trim())
        if (node) boxes[i].excerpt=node.data.trim().slice(0,48)
      }
      boxes[i].visibility=visibility
      boxes[i].textRuns=textRuns
    }
    const primary=priority.flat().slice(0,160)
    primary.forEach(sampleElement)
    // Keep a separate bounded allowance for hit elements such as a tooltip
    // appended after a long article. Do not follow blocker chains recursively.
    const extra=new Set()
    for (const i of primary) {
      for (const {element} of boxes[i].visibility.blockers) {
        if (element!==undefined && !boxes[element].visibility && extra.size<12) extra.add(element)
      }
    }
    extra.forEach(sampleElement)
    const affected=[]
    let overflow
    if (overflowX && options.index!==false) {
      // Work in document coordinates, including boxes outside the image.
      // Ignore the contents of independent horizontal scrolling surfaces.
      const parents=new Map()
      function context(el) {
        if (!el || el===root || el===document.documentElement) return {ancestor:0}
        if (parents.has(el)) return parents.get(el)
        const above=context(el.assignedSlot || el.parentElement || el.getRootNode().host)
        const css=getComputedStyle(el)
        const v={ancestor:Math.max(above.ancestor,edge(box(el.getBoundingClientRect()))),
          contained:above.contained || css.position==='fixed' ||
            (css.overflowX!=='visible' && css.display!=='inline' && css.display!=='contents')}
        parents.set(el,v)
        return v
      }
      const samples=[], offscreenControls=[]
      let controlsObserved=0
      for (const {el,rect} of overhangs) {
        const c=getComputedStyle(el)
        const p=context(el.assignedSlot || el.parentElement || el.getRootNode().host)
        if (p.contained || c.position==='fixed') { excluded++; continue }
        // The root edge is in document coordinates. A horizontally scrolled
        // viewport can already show a control beyond that original edge.
        const left=viewport.x, right=left+clientWidth
        const beyond=rtl ? rect.x<left : rect.x+rect.width>right
        if (beyond && rect.y<viewport.y+viewport.height && rect.y+rect.height>viewport.y &&
            el.matches('a[href],button,input,textarea,select,summary,[role="button"],[role="link"],[role="checkbox"],[role="switch"],[role="tab"],[role="menuitem"]') &&
            el.checkVisibility({opacityProperty:true,visibilityProperty:true})) {
          controlsObserved++
          if (offscreenControls.length<3) {
            const outside=rtl ? rect.x+rect.width<=left : rect.x>=right
            // Do not export form values or the option list of a select.
            const label=el.getAttribute('aria-label') ||
              (el.matches('a,button,summary') ? el.innerText : '')
            const text=label?.trim().replace(/\s+/g,' ').slice(0,64)
            affected.push(new WeakRef(el))
            offscreenControls.push({tag:el.localName.slice(0,48), element:index.get(el), rect,
              state:outside?'outside':'partial', text:text || undefined})
          }
        }
        samples.push({tag:el.localName.slice(0,48), element:index.get(el), rect,
          excess:edge(rect),ancestor:p.ancestor,width:c.width,minWidth:c.minWidth,
          ...(c.transform!=='none' && {transform:c.transform.slice(0,96)}),
          ...(c.whiteSpace==='nowrap' && {whiteSpace:c.whiteSpace})})
      }
      overflow={clientWidth,side:rtl?'left':'right',observed,excluded,limited:observed>overhangs.length,samples,
        controlsObserved,controlsLimited:observed>overhangs.length || controlsObserved>offscreenControls.length,
        offscreenControls}
    }
    return {refs, affected, data:{clip,viewport,dpr:devicePixelRatio,overflowX,overflow,boxes,styles}}
  }
  const first = sample()
  // Indexed component signals travel with the exact boxes checked at capture.
  // Keep weak keys so a retained shot cannot pin detached controls.
  const components=new WeakMap(),triggers=new WeakMap()
  function triggerKey(el) {
    const r=el.getBoundingClientRect()
    return JSON.stringify([innerWidth,innerHeight,scrollX,scrollY,devicePixelRatio,
      r.x,r.y,r.width,r.height,el.textContent?.slice(0,256),
      ...['aria-label','aria-controls','aria-describedby','command','commandfor','popovertarget','type']
        .map(k=>el.getAttribute(k)),inspect.call(el,['component']).component])
  }
  first.refs.forEach((weak,i)=>{
    const el=weak.deref()
    if (el) {
      const component=first.data.boxes[i].component
      components.set(el,component || null)
      if (component || el.localName==="button") triggers.set(el,triggerKey(el))
    }
  })
  // Keep the baseline inside Chrome. It contains no strong DOM references.
  // A restored viewport alone does not mean that the original UI survived.
  function state(frame) {
    return JSON.stringify([frame.data.viewport,frame.data.dpr,frame.refs.map((ref,i)=>{
      const el=ref.deref()
      if (!el) return null
      const box=frame.data.boxes[i]
      return [box.rect,box.component,el.matches(':focus'),el.tabIndex,
        ...['role','aria-label','aria-labelledby','aria-hidden','aria-disabled','inert','disabled','aria-controls','commandfor','command','popovertarget','type']
          .map(k=>el.getAttribute(k))]
    })])
  }
  const baseline=state(first)
  const sameNodes=last=>first.refs.length===last.refs.length &&
    first.refs.every((r,i)=>r.deref()===last.refs[i].deref())
  return {refs:first.refs,affected:first.affected,components,data:first.data,
    paint(el){return inspect.call(el,['contrast'])?.contrast},
    sameTrigger(el){return triggers.has(el) && triggers.get(el)===triggerKey(el)},
    restored(){
      const now=sample()
      return sameNodes(now) && baseline===state(now)
    },
    check() {
    const last = sample()
    const stable = sameNodes(last) && baseline===state(last) &&
      JSON.stringify(first.data) === JSON.stringify(last.data)
    // Rust owns the frozen data now. Keep only weak references for live queries.
    this.data = first.data = null
    return stable
  }}
})
