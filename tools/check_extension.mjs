// Run from the repository root with Node 22+ and Chrome for Testing.
import {spawn,execFileSync} from 'node:child_process'
import {once} from 'node:events'
import {createServer} from 'node:http'
import {mkdtempSync,readFileSync,writeFileSync,existsSync,rmSync,statSync,readdirSync} from 'node:fs'
import {resolve,join,extname,sep} from 'node:path'
import {tmpdir} from 'node:os'
import {setTimeout as wait} from 'node:timers/promises'
import assert from 'node:assert/strict'

const chrome=process.env.CHROME
if (!chrome) throw Error('Set CHROME to Chrome for Testing.')
const directory=resolve(process.argv[2] || 'target/site')
const profile=mkdtempSync(join(tmpdir(),'diometra-chrome-'))
const extension=resolve('target/extension')
const fixture=`<!doctype html><meta charset="utf-8"><style>
  button {padding:0;width:16px;height:16px} #pair{display:flex;gap:4px}
  h2{margin:0 0 12px;width:210px} section{margin-top:42px}
</style><main><div id="pair"><button id="a">+</button><button>−</button></div>
<section><h2>First section</h2><div>One</div></section>
<section><h2>Multiple lines for testing the extension</h2><div>Two</div></section>
<x-demo></x-demo></main>
<script>document.querySelector('x-demo').attachShadow({mode:'open'}).innerHTML='<button id="inner" style="width:60px;height:32px">Test</button>'</script>`
const http=createServer((req,res)=>{
  const path=decodeURIComponent(new URL(req.url,'http://localhost').pathname)
  if (path==='/fixture') {res.setHeader('content-type','text/html');return res.end(fixture)}
  const file=resolve(directory,'.'+(path==='/'?'/index.html':path))
  if (!file.startsWith(directory+sep)||!existsSync(file)||!statSync(file).isFile()) {
    res.writeHead(404);return res.end()
  }
  const mime={'.html':'text/html','.css':'text/css','.js':'text/javascript','.svg':'image/svg+xml','.jpg':'image/jpeg','.webp':'image/webp','.woff2':'font/woff2'}
  res.setHeader('content-type',mime[extname(file)] || 'application/octet-stream')
  res.end(readFileSync(file))
})
http.listen(0,'127.0.0.1')
await once(http,'listening')
const url=`http://127.0.0.1:${http.address().port}/`
const proc=spawn(chrome,['--headless=new','--no-first-run','--no-default-browser-check','--remote-debugging-pipe',
  ...(process.env.WEBMCP?['--enable-experimental-web-platform-features']:[]),
  // Keep Chrome for Testing independent of OS dialogs on fresh macOS runners.
  '--use-mock-keychain','--disable-background-networking','--window-size=1660,1050','--user-data-dir='+profile,
  '--load-extension='+extension,'--disable-extensions-except='+extension,'about:blank'],
  {stdio:['ignore','ignore','pipe','pipe','pipe']})
proc.stderr.on('data',data=>{if(process.env.VERBOSE) console.error(String(data))})
const events=[]
const requests=new Map()
let counter=0, pending=''
proc.stdio[4].setEncoding('utf8').on('data',chunk=>{
  pending+=chunk
  const lines=pending.split('\0')
  pending=lines.pop()
  for (const line of lines) {
    const obj=JSON.parse(line)
    if (obj.method?.startsWith('WebMCP.')) events.push(obj)
    if (obj.method==='Runtime.exceptionThrown') console.error(obj.params.exceptionDetails.exception?.description)
    if (requests.has(obj.id)) requests.get(obj.id)(obj)
  }
})
function call(method,params={},sessionId) {
  return new Promise((ok,fail)=>{
    const id=++counter
    const timeout=setTimeout(()=>fail(Error('Timeout '+method)),30000)
    requests.set(id,obj=>{
      clearTimeout(timeout)
      requests.delete(id)
      if(obj.error) fail(Error(method+': '+obj.error.message))
      else ok(obj.result)
    })
    proc.stdio[3].write(JSON.stringify({id,method,params,sessionId})+'\0')
  })
}
async function until(fn,desc) {
  for (let i=0;i<80;i++) {
    const value=await fn()
    if (value) return value
    await wait(100)
  }
  console.error((await targets()).map(t=>[t.type,t.url]))
  throw Error('Timeout waiting for '+desc)
}
const targets=async()=> (await call('Target.getTargets')).targetInfos
async function attach(targetId) {
  const {targetInfo}=await call('Target.getTargetInfo',{targetId})
  console.log('Attaching to',targetInfo.type,targetInfo.url)
  const {sessionId}=await call('Target.attachToTarget',{targetId,flatten:true})
  const c=(m,p)=>call(m,p,sessionId)
  await c('Runtime.enable')
  console.log('Runtime ready')
  const evaluate=async expression=>{
    const v=await c('Runtime.evaluate',{expression,returnByValue:true,awaitPromise:true})
    if (v.exceptionDetails) throw Error(v.exceptionDetails.exception?.description || expression)
    return v.result.value
  }
  evaluate.c=c
  evaluate.shot=async name=>{
    const shot=await c('Page.captureScreenshot',{format:'png'})
    writeFileSync('target/extension-'+name+'.png',Buffer.from(shot.data,'base64'))
  }
  return evaluate
}
try {
  console.log((await call('Browser.getVersion')).product)
  const worker=await until(async()=> (await targets()).find(t=>t.url.endsWith('/worker.js')),'extension worker')
  const id=new URL(worker.url).hostname
  const {targetId}=await call('Target.createTarget',{url:'about:blank'})
  const page=await attach(targetId)
  await page.c('Page.navigate',{url})
  await until(()=>page('document.readyState==="complete" && !!document.querySelector("h1")'),'page')
  const tabs=await call('Target.getTargets',{filter:[{type:'tab'}]})
  const tab=tabs.targetInfos.find(t=>t.url===url)
  assert.ok(tab,JSON.stringify(tabs))
  await call('Extensions.triggerAction',{id,targetId:tab.targetId})
  const findPanel=async()=> (await targets()).find(t=>t.url===`chrome-extension://${id}/panel.html`)
  const panel=await attach((await until(findPanel,'panel')).targetId)
  const ui="document.querySelector('diometra-inspector').shadowRoot"
  const ready=async()=>until(()=>panel(`document.querySelector("diometra-inspector")?.shadowRoot?.getElementById("save")?.disabled===false`),'live measurement')
  const click=async selector=>panel(`${ui}.querySelector(${JSON.stringify(selector)}).click()`)
  const facts=()=>panel(`Array.from(${ui}.querySelectorAll("#facts b"),b=>Number(b.innerText))`)
  const scoped=()=>panel(`${ui}.querySelector("#scope").innerText`)
  const count=()=>page('document.querySelectorAll("[data-diometra-overlay]").length')
  const capture=async (tool,name=tool)=>{
    await click(`[data-tool="${tool}"]`)
    await wait(300)
    await ready()
    console.log(name,await facts())
    await page.shot(name)
    await panel.shot(name+'-panel')
  }
  await ready()
  await wait(550)
  await ready()
  assert.equal(await count(),1)
  await capture('targets')
  const targetFacts=await facts()
  await capture('wrapping')
  const wrapFacts=await facts()
  await capture('rhythm')
  const rhythmFacts=await facts()
  assert.ok(rhythmFacts[0])
  assert.ok(wrapFacts[0] && targetFacts[0])
  await call('Browser.setDownloadBehavior',{behavior:'allow',downloadPath:profile})
  await click('#save')
  const saved=await until(()=>readdirSync(profile).find(n=>/^diometra-\d+\.json$/.test(n)),'measurement export')
  const file=join(profile,saved)
  const raw=readFileSync(file,'utf8')
  const snapshot=JSON.parse(raw)
  assert.ok(!raw.includes('data-diometra-overlay') && !snapshot.names)
  const cli=(...extra)=>JSON.parse(execFileSync('target/release/diometra',['report',file,...extra]))
  const summary=cli()
  const request=(id,name,args={})=>JSON.stringify({jsonrpc:'2.0',id,method:'tools/call',params:{name,arguments:args}})
  const replies=execFileSync('target/release/diometra',['mcp','--snapshot',file],{
    input:[request(1,'snapshot'),request(2,'report',{measurementId:1}),request(3,'inspect')].join('\n')+'\n',
    encoding:'utf8'
  }).trim().split('\n').map(line=>JSON.parse(line).result)
  assert.deepEqual(JSON.parse(replies[0].content[0].text).summary,summary)
  assert.deepEqual(JSON.parse(replies[1].content[0].text).targets,summary.targets)
  assert.equal(replies[2].isError,true)
  // Exercise the file handle lifecycle with a test double, avoiding a native OS dialog.
  if (await panel('!!window.showSaveFilePicker')) {
    await panel(`window.writes=[];window.showSaveFilePicker=async()=>({
      name:'review.json',createWritable:async()=>({write:async data=>writes.push(data),close:async()=>{}})
    });true`)
    await click('footer button:last-child')
    await until(()=>panel('writes.length===1'),'explicit save')
    assert.deepEqual(JSON.parse(await panel('writes[0]')),snapshot)
    console.log('Chrome offers a save picker. Checked explicit handoff with a mock destination.')
  }
  assert.deepEqual(targetFacts,[summary.targets.candidates,summary.targets.small,summary.targets.intersectingTargets])
  assert.deepEqual(wrapFacts,[summary.wrapping.headings,summary.wrapping.multiline,summary.wrapping.unknown])
  const readings=cli('rhythm','all','0','100')
  if (readings.total<=100) {
    const paired=readings.items.filter(i=>i.facts.beforeGroup!=null && i.facts.insideGroup!=null)
    assert.equal(paired.length,rhythmFacts[1])
  }
  assert.deepEqual(summary.viewport,await page('[innerWidth,innerHeight]'))
  console.log('Replay',summary.viewport,summary.rows,summary.rhythm,'export bytes',raw.length)
  writeFileSync('target/extension-snapshot.json',raw)
  // Hide the overlay, then switch it back on without a fresh browser read.
  await click('#overlay')
  await wait(130)
  await page.shot('hidden')
  await click('#overlay')
  await wait(130)
  await page.shot('restored')
  assert.notDeepEqual(readFileSync('target/extension-hidden.png'),readFileSync('target/extension-restored.png'))
  const mouse=async (x,y)=>{
    for (const type of ['mouseMoved','mousePressed','mouseReleased'])
      await page.c('Input.dispatchMouseEvent',{type,x,y,button:'left',clickCount:1})
  }
  await click('#pick')
  await wait(120)
  await mouse(...await page('(()=>{const r=document.querySelector("h1").getBoundingClientRect();return [r.left+15,r.top+20]})()'))
  await until(async()=>await scoped()!=='Whole page','heading selection')
  await ready()
  console.log('Picked',await scoped())
  await click('#parent')
  await wait(120)
  await click('#page')
  await until(async()=>await scoped()==='Whole page','page scope')
  await page('scrollBy({top:innerHeight,behavior:"instant"})')
  await wait(520)
  await capture('rhythm','scrolled')
  await page.c('Page.navigate',{url:url+'fixture'})
  await until(()=>page('!!document.querySelector("#pair")'),'fixture')
  await wait(240)
  assert.equal(await count(),0)
  await call('Extensions.triggerAction',{id,targetId:tab.targetId})
  await ready()
  await capture('targets','fixture')
  assert.deepEqual(await facts(),[3,2,2])
  await click('[data-tool=rhythm]')
  // The first heading follows the toolbar, the second follows a section.
  assert.deepEqual(await facts(),[2,2])
  await click('[data-tool=targets]')
  await page('document.querySelector("#pair").style.gap="8px"')
  await until(async()=> (await facts())[2]===0,'live gap update')
  await click('#pick')
  await wait(100)
  await mouse(...await page('(()=>{const r=document.querySelector("x-demo").shadowRoot.querySelector("button").getBoundingClientRect();return [r.left+5,r.top+6]})()'))
  await until(async()=> (await scoped()).includes('>>> #inner'),'shadow root selection')
  assert.deepEqual(await facts(),[1,0,0])
  await click('#page')
  await wait(140)
  await click('[data-tool=wrapping]')
  assert.equal((await facts())[1],1)
  await page('document.querySelector("section:last-of-type h2").style.width="900px"')
  await until(async()=> (await facts())[1]===0,'live reflow')
  if (await panel('!!window.writes')) assert.equal(await panel('writes.length'),1)
  assert.deepEqual(cli(),summary,'frozen export changed after page mutations')
  await call('Target.createTarget',{url:'about:blank'})
  await until(async()=>await count()===0,'overlay teardown on tab switch')
  if (!process.argv[2]) {
    const {inspect}=await import('./check_inspector.mjs')
    await inspect({attach,call,until,events,url})
  }
  console.log('Verified native replay, overlay toggle, picking, reattachment, live spacing, open shadow roots, wrapping and cleanup.')
} finally {
  await call('Browser.close').catch(()=>{})
  if(proc.exitCode===null) await Promise.race([once(proc,'exit'),wait(1500)])
  http.close()
  if(proc.exitCode!==null) rmSync(profile,{recursive:true,force:true})
}
