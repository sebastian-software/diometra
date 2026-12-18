import assert from 'node:assert/strict'
import test from 'node:test'
import {submit} from './submit_store.mjs'

const input={item:'a'.repeat(32),publisher:'team',token:'example',zip:Buffer.from('test')}
test('submit the built archive once, after async validation',async()=>{
  const calls=[]
  const request=async (url,options)=>{
    calls.push([options.method,url.split(':').at(-1)])
    if (calls.length===1) {
      assert.ok(url.includes('/upload/v2/'))
      assert.equal(options.body,input.zip)
    }
    return {ok:true,json:async()=>({uploadState:'IN_PROGRESS',lastAsyncUploadState:'SUCCEEDED'})}
  }
  await submit(input,request,async()=>{})
  assert.deepEqual(calls,[['POST','upload'],['GET','fetchStatus'],['POST','publish']])
})
test('failed uploads never submit',async()=>{
  let count=0
  await assert.rejects(submit(input,async()=>{
    count++
    return {ok:true,json:async()=>({uploadState:'FAILED'})}
  }),/incomplete/)
  assert.equal(count,1)
})
