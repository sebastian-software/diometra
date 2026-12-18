import assert from 'node:assert/strict'
import {readFileSync,writeFileSync,mkdirSync,readdirSync} from 'node:fs'
import {resolve} from 'node:path'
import {pathToFileURL} from 'node:url'
import {execFileSync} from 'node:child_process'
import {setTimeout as wait} from 'node:timers/promises'

export async function inspect({attach,call,until,events,url}) {
  const page=await attach((await call('Target.createTarget',{url})).targetId)
  await until(()=>page('document.readyState==="complete" && !!document.querySelector("#review")'),'site')
  const host='document.querySelector("diometra-inspector")'
  const root=host+'.shadowRoot'
  const click=id=>page(`${root}.getElementById("${id}").click()`)
  const ready=()=>until(()=>page(`!!${host} && !${root}.getElementById("save").disabled`),'inspector')
  assert.equal(await page('document.querySelector("link[rel=canonical]").href'),'https://diometra.dev/')
  assert.equal(await page('document.querySelector(".brand").textContent.trim()'),'Diometra')
  assert.ok(await page('document.querySelector(".brand img").naturalWidth > 0 && document.querySelector(".opening img").naturalWidth > 0'))
  assert.equal(await page('document.querySelectorAll("input, [role=tab], [data-inspect], diometra-inspector").length'),0)
  assert.ok(await page('document.querySelector("#commands").textContent.includes("--headed")'))
  assert.ok(await page('document.querySelector("#start").textContent.includes("diometra mcp demo")'))
  assert.deepEqual(await page(`Promise.all([...document.querySelectorAll("#review img, #evidence img")].map(async img=>{
    img.loading="eager"
    await img.decode()
    return img.naturalWidth
  }))`),[1000,592,592])
  const offsets=await page(`[...document.querySelectorAll(".step .story")].map(story=>{
    const left=story.getBoundingClientRect().left
    return [".station > span","h2","h2 + p"].map(selector=>
      Math.round(story.querySelector(selector).getBoundingClientRect().left-left))
  })`)
  assert.deepEqual(offsets,[[0,0,0],[0,0,0],[0,0,0]],'Markers, headings and copy align with the column')
  assert.ok(await page(`[...document.querySelectorAll(".station > span")].every(label=>{
    const style=getComputedStyle(label)
    return style.backgroundImage==="none" && style.backgroundColor==="rgba(0, 0, 0, 0)" && style.boxShadow==="none"
  })`),'Section labels have no button surface')
  const playground=await page('document.querySelector("header a[href*=playground]").href')
  assert.equal(playground,url+'playground/index.html')
  await page.c('Page.navigate',{url:playground})
  await until(()=>page('document.querySelector("#finding")?.textContent.includes("4 px of overlap")'),'first measurement')
  assert.equal(await page('document.querySelector("link[rel=canonical]").href'),'https://diometra.dev/playground/')
  const width=await page('innerWidth')
  const supported=await page('!!document.modelContext?.registerTool')
  if (supported) await page.c('WebMCP.enable')
  await page('document.querySelector("#inspect-page").click()')
  await ready()
  assert.equal(await page('innerWidth'),width)
  assert.equal(await page('document.querySelectorAll("diometra-inspector").length'),1)
  await wait(350)
  await page.shot('floating')
  const stats=()=>page(`[...${root}.querySelectorAll("#facts b")].map(b=>Number(b.innerText))`)
  assert.equal((await stats())[2],2)
  await page('document.querySelector("#gap").value=8;document.querySelector("#gap").dispatchEvent(new Event("input"))')
  await until(async()=> (await stats())[2]===0,'new gap')
  assert.match(await page('document.querySelector("#finding").textContent'),/just touch/)
  if (supported) {
    const tool=await until(()=>events.find(e=>e.method==='WebMCP.toolsAdded')?.params.tools.find(t=>t.name==='diometra_summary'),'registration')
    const {invocationId}=await page.c('WebMCP.invokeTool',{frameId:tool.frameId,toolName:tool.name,input:{}})
    const response=await until(()=>events.find(e=>e.method==='WebMCP.toolResponded'&&e.params.invocationId===invocationId)?.params,'tool result')
    const data=typeof response.output==='string'?JSON.parse(response.output):response.output
    assert.deepEqual(Object.keys(data).sort(),['rhythm','targets','viewport','wrapping'],JSON.stringify(response))
    assert.equal(data.targets.intersectingTargets,0)
    console.log('WebMCP summary invoked in Chrome')
  } else console.log('WebMCP unavailable in this browser')
  await click('fold')
  assert.ok(await page(`${root}.querySelector(".sheet").offsetHeight<100`))
  await click('fold')
  const xy=await page(`(()=>{const r=${root}.getElementById("grip").getBoundingClientRect();return [r.left+10,r.top+10]})()`)
  for(const [type,x,y] of [['mousePressed',...xy],['mouseMoved',110,92],['mouseReleased',110,92]])
    await page.c('Input.dispatchMouseEvent',{type,x,y,button:'left',buttons:type==='mouseReleased'?0:1,clickCount:1})
  assert.ok(await page(`${root}.querySelector(".sheet").offsetLeft<180`))
  await page(`${root}.querySelector('[data-tool="wrapping"]').click()`)
  assert.equal((await stats())[0],4)
  await page.c('Emulation.setDeviceMetricsOverride',{width:390,height:844,deviceScaleFactor:1,mobile:false})
  await until(()=>page(`innerWidth===390 && innerHeight===844 &&
    ${root}.querySelector(".sheet").getBoundingClientRect().right<=390 &&
    ${root}.getElementById("meta").textContent.includes("390 × 844")`),'mobile panel and measurement')
  await page.shot('floating-mobile')
  await click('close')
  assert.equal(await page('document.querySelectorAll("diometra-inspector,[data-diometra-overlay]").length'),0)
  if (supported) await until(()=>events.some(e=>e.method==='WebMCP.toolsRemoved'),'unregistration')
  assert.ok(await page('document.querySelector("header summary").getBoundingClientRect().width > 0'))
  await page('document.querySelector("header summary").click()')
  assert.equal(await page('document.querySelector("header details").open'),true)
  await page(`document.querySelector('header details a[href="#workbench"]').click()`)
  assert.equal(await page('document.querySelector("header details").open'),false)
  await page('document.getElementById("t-rhythm").click()')
  assert.match(await page('document.querySelector("#question").textContent'),/belong together/)
  assert.match(await page('document.querySelector("#commands").textContent'),/rhythm sectionHeading/)
  console.log('Verified unchanged viewport, live spacing, drag, collapse, resize, cleanup')

  const app=resolve('target/vite-test')
  mkdirSync(app,{recursive:true})
  const {version}=JSON.parse(readFileSync('inspector/package.json'))
  const pkg=resolve(`target/diometra-inspector-${version}.tgz`)
  writeFileSync(app+'/package.json','{"private":true,"type":"module"}')
  execFileSync('npm',['install','--no-fund','--no-audit','--ignore-scripts',pkg,'vite@8.4.4'],{cwd:app,stdio:'inherit'})
  const mod=path=>import(pathToFileURL(app+'/node_modules/'+path))
  const {createServer,build}=await mod('vite/dist/node/index.js')
  const {diometra}=await mod('@diometra/inspector/vite.js')
  await mod('@diometra/inspector/dist/index.js') // SSR-safe import
  writeFileSync(app+'/index.html','<!doctype html><meta charset="utf-8"><h1>Vite heading</h1><p>First line</p>')
  const config={root:app,configFile:false,base:'/demo/',plugins:[diometra({instrument:'wrapping'})],server:{host:'127.0.0.1',port:0}}
  const server=await createServer(config)
  try {
    await server.listen()
    await page.c('Page.navigate',{url:server.resolvedUrls.local[0]})
    await until(()=>page('document.querySelector("h1")?.textContent==="Vite heading"'),'Vite page')
    await ready()
    assert.equal(await page(`${root}.getElementById("headline").textContent`),'Heading wraps')
    assert.deepEqual(await stats(),[1,0,0])
  } finally {await server.close()}
  await build(config)
  const html=readFileSync(app+'/dist/index.html','utf8')
  assert.doesNotMatch(html,/diometra/i)
  assert.deepEqual(readdirSync(app+'/dist'),['index.html'])
  console.log('Packed ESM, Vite dev with base path and clean production build verified')
}
