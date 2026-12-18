// All geometry is in the captured viewport's CSS pixels.
function painter(canvas) {
  const scale = Math.min(devicePixelRatio, 2, 8192 / Math.max(innerWidth, innerHeight))
  canvas.width = Math.round(innerWidth * scale)
  canvas.height = Math.round(innerHeight * scale)
  const c = canvas.getContext('2d')
  c.scale(scale, scale)
  const green = '#00604e', orange = '#b73b0c', blue = '#254bb6'
  const visible = ([x,y,w,h]) => x+w>0 && y+h>0 && x<innerWidth && y<innerHeight
  const labels = []
  function tag(x,y,text,color) {
    c.font = '600 12px ui-monospace, monospace'
    const w = Math.ceil(c.measureText(text).width)+12
    x = Math.max(2,Math.min(innerWidth-w-2,x))
    y = Math.max(2,Math.min(innerHeight-22,y))
    if (labels.some(([l,t,r]) => l<x+w && r>x && Math.abs(y-t)<21)) return
    labels.push([x,y,x+w])
    c.fillStyle = color
    c.fillRect(x,y,w,20)
    c.fillStyle = '#fff'
    c.fillText(text,x+6,y+14)
  }
  function box(rect,color,width=1.5) {
    c.fillStyle = color+'16'
    c.fillRect(...rect)
    c.strokeStyle = color
    c.lineWidth = width
    c.strokeRect(...rect)
  }
  function gap(x,y,n,color) {
    if (n == null || Math.max(y,y+n)<0 || Math.min(y,y+n)>innerHeight) return
    c.strokeStyle = color
    c.lineWidth = 2
    c.beginPath()
    c.moveTo(x,y); c.lineTo(x,y+n)
    for (const t of [y,y+n]) { c.moveTo(x-5,t); c.lineTo(x+5,t) }
    c.stroke()
    tag(x+8,y+n/2-10,`${+n.toFixed(1)} px`,color)
  }
  function render(snapshot,{instrument,items,diameter,selected}) {
    const rows = snapshot.rows
    for (const item of items) {
      const row = rows[item.id]
      const [x,y,w,h] = row.rect
      const picked = selected===item.id
      if (instrument === 'rhythm') {
        const owner = rows[item.section]
        const top = item.relation==='flow-neighbors' || !owner ? y : owner.rect[1]+owner.section[0]
        const next = rows[item.following]
        if (item.outer != null) gap(x+10,top-item.outer,item.outer,blue)
        if (item.inner != null && next) gap(x+28,next.rect[1]-item.inner,item.inner,green)
      }
      if (!visible(row.rect)) continue
      if (instrument==='targets') {
        const color = item.intersections ? orange : green
        box(row.rect,color,picked ? 3 : 1.5)
        if (item.small) {
          c.setLineDash([3,2])
          c.beginPath()
          c.arc(x+w/2,y+h/2,diameter/2,0,Math.PI*2)
          c.stroke()
          c.setLineDash([])
        }
        if (picked || item.intersections || item.small) tag(x,y>24?y-22:y+h+2,`${Math.round(w)} × ${Math.round(h)}`,color)
      } else if (instrument==='wrapping') {
        for (const fragment of row.heading.fragments) box(fragment,green)
        const n = item.widths?.length
        tag(x,y-22,n ? `${n} line${n===1?'':'s'}` : 'Unknown',green)
      }
      if (picked) box(row.rect,blue,3)
    }
  }
  function pick(el) {
    const {x,y,width,height} = el.getBoundingClientRect()
    box([x,y,width,height],blue,3)
    tag(x,y-22,`${el.localName}  ${Math.round(width)} × ${Math.round(height)}`,blue)
  }
  return {render,pick}
}
