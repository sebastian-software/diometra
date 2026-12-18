import {readFileSync} from 'node:fs'
import {setTimeout as wait} from 'node:timers/promises'
import {pathToFileURL} from 'node:url'

export async function submit({publisher,item,token,zip}, request=fetch, pause=wait) {
  if (!token || !/^[a-z0-9_-]+$/i.test(publisher||'') || !/^[a-p]{32}$/.test(item||''))
    throw Error('Missing or invalid Chrome Web Store configuration')
  const base='https://chromewebstore.googleapis.com'
  const path=`/v2/publishers/${publisher}/items/${item}`
  async function send(action,method='POST',body) {
    const url=base+(body?'/upload':'')+path+':'+action
    const headers={Authorization:'Bearer '+token}
    if (body) headers['Content-Type']='application/zip'
    const result=await request(url,{method,headers,body,redirect:'error',signal:AbortSignal.timeout(60000)})
    if (!result.ok) throw Error(`Store ${action} failed (HTTP ${result.status})`)
    return result.json()
  }
  let state=(await send('upload','POST',zip)).uploadState
  for(let i=0;state==='IN_PROGRESS' && i<50;i++) {
    await pause(10000)
    state=(await send('fetchStatus','GET')).lastAsyncUploadState
  }
  if (state!=='SUCCEEDED') throw Error('Store upload incomplete: '+state)
  await send('publish')
}

if (process.argv[1] && import.meta.url===pathToFileURL(process.argv[1]).href) {
  const {CWS_ITEM:item,CWS_PUBLISHER:publisher,CWS_TOKEN:token}=process.env
  await submit({item,publisher,token,zip:readFileSync('target/diometra-extension.zip')})
  console.log('Submitted to Chrome Web Store for review.')
}
