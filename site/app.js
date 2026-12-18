const $ = selector => document.querySelector(selector)
const header = $('header')
const reduceMotion = matchMedia('(prefers-reduced-motion: reduce)')
function sizeHeader() {
  const ratio = reduceMotion.matches ? Number(scrollY >= 40) : Math.min(1, Math.max(0, scrollY / 80))
  header.style.setProperty('--island-open', 1 - ratio)
  header.classList.toggle('collapsed', ratio >= 0.5)
}
sizeHeader()
addEventListener('scroll', sizeHeader, {passive:true})
reduceMotion.addEventListener('change', sizeHeader)

// The pre-rendered header uses native details on narrow screens.
const menu = $('header details')
document.addEventListener('click', event => {
  if (menu.open && (!menu.contains(event.target) || event.target.closest('a'))) menu.open = false
})
document.addEventListener('keydown', event => {
  if (event.key === 'Escape' && menu.open) {
    menu.open = false
    menu.querySelector('summary').focus()
  }
})

// Follow the live reading from the paper slip to each numbered station.
// Route each bend through the space between sections so it never crosses the examples.
function connectStations() {
  const thread = $('#thread')
  if (!thread.clientWidth) return
  const origin = thread.getBoundingClientRect()
  const at = (box, fraction = 0.5) => ({
    x:box.left - origin.left + box.width / 2,
    y:box.top - origin.top + box.height * fraction
  })
  let last = at($('.slip').getBoundingClientRect(), .88)
  let d = `M${last.x} ${last.y}`
  let previous = $('.opening')
  for (const step of document.querySelectorAll('.step')) {
    const next = at(step.querySelector('.station [aria-hidden]').getBoundingClientRect())
    const bottom = previous.getBoundingClientRect().bottom - origin.top
    const bend = (Math.max(bottom, last.y) + step.getBoundingClientRect().top - origin.top) / 2
    d += ` V${bend-65} C${last.x} ${bend+25} ${next.x} ${bend-25} ${next.x} ${bend+65} V${next.y}`
    previous = step
    last = next
  }
  thread.querySelector('path').setAttribute('d', d)
}
const layout = new ResizeObserver(connectStations)
for (const el of document.querySelectorAll('.opening,.slip,.step')) layout.observe(el)

const tabs = [...document.querySelectorAll('[role=tab]')]
const fields = [...document.querySelectorAll('#path input')]
const heading = /* HEADING */
const setup = $('#commands').textContent.split('\n').slice(0, 4)
const recipes = {
  spacing: ['targets', 'diometra measure demo --targets > page.json', 'diometra report page.json targets intersection'],
  rhythm: ['reading', 'diometra measure demo > page.json', 'diometra report page.json rhythm sectionHeading'],
  wrap: ['reading', 'diometra measure demo > page.json', 'diometra report page.json wrapping multiline'],
  order: ['keyboard', 'diometra tab-order demo 5 --attention > path.json']
}
let active = 'spacing'
let core
let trail = []
let copied

function show(title, detail) {
  $('#finding').textContent = title
  $('#detail').textContent = detail
}

function spacing(gap) {
  $('#slip-gap').textContent = gap + ' px'
  $('#pair').style.gap = gap + 'px'
  const [a,b] = [...$('#pair').children].map(el => el.getBoundingClientRect())
  const distance = b.left - a.left
  const clearance = core.clearance(a.width, distance - a.width)
  const diameter = core.diameter()
  $('#slip-result').textContent = clearance < 0 ? `Spacing circles overlap by ${-clearance} px.` :
    clearance === 0 ? 'The spacing circles just touch.' : `${clearance} px between the circles.`
  $('#compare').textContent = gap < 8 ? 'Try 8 px' : 'Try 4 px'
  const scale = 6
  const dx = distance * scale / 2
  const radius = diameter * scale / 2
  const side = a.width * scale
  for (const [id,x] of [['left',230-dx],['right',230+dx]]) {
    const group = $('#' + id)
    group.setAttribute('transform', `translate(${x} 125)`)
    group.querySelector('circle').setAttribute('r', radius)
    const rect = group.querySelector('rect')
    for (const [prop,value] of Object.entries({x:-side/2,y:-side/2,width:side,height:side,rx:14}))
      rect.setAttribute(prop, value)
  }
  const canvas = $('#spacing .canvas')
  const origin = canvas.getBoundingClientRect()
  for (const [id,button] of [['left','minus'],['right','plus']]) {
    const rect = $('#' + id + ' rect').getBoundingClientRect()
    Object.assign($('#enlarge-' + button).style, {
      left: rect.left - origin.left + 'px', top: rect.top - origin.top - canvas.clientTop + 'px',
      width: rect.width + 'px', height: rect.height + 'px'
    })
  }
  $('#guides').setAttribute('d', `M${230-dx} 28V203M${230+dx} 28V203`)
  $('#dimension').setAttribute('d', `M${230-dx} 35H182M278 35H${230+dx}`)
  $('#distance').textContent = distance + ' px'
  $('#diameter').textContent = `Ø ${diameter} px spacing circles`
  $('#figure').classList.toggle('clear', clearance >= 0)
  const finding = clearance < 0 ? `${-clearance} px of overlap` :
    clearance === 0 ? 'The circles just touch' : `${clearance} px of clearance`
  show(finding, `The button centers are ${distance} px apart. ${clearance < 0 ?
    'Try an 8 px gap to separate the circles without resizing either button.' :
    'The 24 px circles share no area. Check the actual hit regions in Chrome.'}`)
}

function rhythm(gap) {
  $('#groups').style.gap = gap + 'px'
  $('#groups').style.setProperty('--gap', gap + 'px')
  const [a,b] = [...$('#groups').children]
  const outer = b.getBoundingClientRect().top - a.getBoundingClientRect().bottom
  const inner = b.lastChild.getBoundingClientRect().top - b.firstChild.getBoundingClientRect().bottom
  const hint = core.proximity(outer, inner)
  show(['Privacy sits closer to its description', 'Privacy sits closer to the previous section', 'Both gaps are equal'][hint],
    `${outer} px between sections, ${inner} px inside each. Which text would you group with the heading?`)
}

function wrap(size) {
  $('#headline').style.fontSize = size + 'px'
  const {fragments} = heading($('#headline'))
  for (const rect of fragments) core.fragment(...rect)
  const result = core.wrapping()
  const lines = result >> 8
  $('#widths').textContent = 'Text widths · ' + fragments.map(r => Math.round(r[2])).join(' / ') + ' px'
  show(lines ? `${lines} ${lines === 1 ? 'line' : 'lines'} at ${size} px` : 'Line count unavailable',
    ['Try a different size to see where the last word lands.', 'The heading takes four or more lines. Check how much room remains for the next paragraph.', 'The final line is less than 45% as wide as the longest line.'][result & 255])
}

function order() {
  $('#path').classList.toggle('aligned', $('#align').checked)
  const box = el => {
    const {x,y,width,height} = el.getBoundingClientRect()
    return [x,y,width,height]
  }
  const last = trail.at(-1), previous = trail.at(-2)
  const back = previous && core.backtrack(...box(previous), ...box(last))
  show(trail.length ? trail.map(el => el.labels[0].textContent).join(' → ') : 'Where will Tab land?',
    back ? 'Focus moved up the page. Align the fields and try the same path again.' :
    trail.length ? 'This path records the last three fields you focused.' : 'Start at the first field and press Tab twice. Compare focus with the visual order.')
}

function render() {
  if (!core) return
  const input = $('#' + active + ' input[type=range]')
  if (input) {
    input.nextElementSibling.textContent = input.value + ' px'
    input.setAttribute('aria-valuetext', input.value + ' pixels')
  }
  const instruments = {spacing, rhythm, wrap, order}
  instruments[active](Number(input?.value))
}

const lessons = {
  spacing: ['How close is too close?', 'The buttons are 16 px wide. Draw a 24 px circle around the center of each one. The buttons sit apart, yet the circles overlap at the starting gap.', 'Move the slider until the circles just touch. How much space did you need?'],
  rhythm: ['Which words belong together?', 'A heading should help you find the text it introduces. Here, each description sits 12 px below its heading.', 'Change the gap between sections. When does Privacy look closer to its own description than to the section above it?'],
  wrap: ['Where does the last word land?', 'The text stays the same while you change its size. The browser decides where to break the line.', 'Watch the measured line widths below the heading. Can you leave a single word on the last line?'],
  order: ['Where will Tab take you?', 'The fields appear in one order on screen. Their position in the document determines the keyboard path in this example.', 'Start at First name, press Tab twice, then align the fields and repeat.']
}
function select(tab) {
  active = tab.getAttribute('aria-controls')
  const [question, lesson, experiment] = lessons[active]
  $('#question').textContent = question
  $('#lesson').textContent = lesson
  $('#experiment').textContent = experiment
  for (const t of tabs) {
    t.tabIndex = t === tab ? 0 : -1
    t.setAttribute('aria-selected', t === tab)
    $('#' + t.getAttribute('aria-controls')).hidden = t !== tab
  }
  trail = []
  const [guide,...commands] = recipes[active]
  $('#commands').textContent = setup.concat(commands).join('\n')
  $('#guide').href = `https://github.com/sebastian-software/diometra/blob/main/docs/${guide}.md`
  $('#recipe').textContent = tab.textContent
  $('#copy').textContent = 'Copy commands'
  render()
}

for (const [i,tab] of tabs.entries()) {
  tab.onclick = () => select(tab)
  tab.onkeydown = event => {
    const index = {ArrowRight:i+1,ArrowLeft:i-1,Home:0,End:tabs.length-1}[event.key]
    if (index === undefined) return
    event.preventDefault()
    const next = tabs.at(index % tabs.length)
    next.focus()
    select(next)
  }
}
$('#try').onclick = event => {
  event.preventDefault()
  const tab = $('[aria-selected=true]')
  tab.focus({preventScroll:true})
  $('#instruments').scrollIntoView({block:'center'})
}
$('#compare').onclick = () => {
  $('#gap').value = $('#gap').valueAsNumber < 8 ? 8 : 4
  select($('#t-spacing'))
}
for (const slider of document.querySelectorAll('[type=range]')) slider.oninput = render
$('#enlarge-minus').onclick = $('#pair').firstChild.onclick = () => { $('#gap').stepDown(); render() }
$('#enlarge-plus').onclick = $('#pair').lastChild.onclick = () => { $('#gap').stepUp(); render() }
$('#align').onchange = () => { trail = []; render() }
$('#begin').onclick = () => { trail = []; fields[0].focus() }
for (const el of fields) el.onfocus = () => { trail = [...trail.slice(-2),el]; render() }
$('#reset').onclick = () => {
  const input = $('#' + active + ' input[type=range]')
  if (input) input.value = input.defaultValue
  else { $('#align').checked = false; trail = [] }
  render()
}
$('#copy').onclick = async () => {
  try {
    await navigator.clipboard.writeText($('#commands').textContent)
    $('#copy').textContent = 'Copied'
  } catch {
    const range = document.createRange()
    range.selectNodeContents($('#commands'))
    getSelection().removeAllRanges()
    getSelection().addRange(range)
    $('#copy').textContent = 'Selected for copy'
  }
  clearTimeout(copied)
  copied = setTimeout(() => { $('#copy').textContent = 'Copy commands' }, 2500)
}
window.addEventListener('resize', render)
document.fonts.ready.then(() => { render(); connectStations() })
async function start() {
  const bytes = Uint8Array.from(atob('WASM_BASE64'), c => c.charCodeAt(0))
  const {instance} = await WebAssembly.instantiate(bytes)
  core = instance.exports
  render()
}
start().catch(() => show('The instruments could not start', 'Enable WebAssembly or try the local commands below.'))
