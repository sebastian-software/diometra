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

let copied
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
