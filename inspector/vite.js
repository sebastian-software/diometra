import {readFileSync} from 'node:fs'

export function diometra(options={}) {
  let base
  const route='__diometra__/inspector.js'
  return {
    name:'diometra:inspector',
    apply:'serve',
    configResolved(config) { base=config.base },
    configureServer(server) {
      const code=readFileSync(new URL('./dist/index.js',import.meta.url),'utf8')
      const settings=JSON.stringify({instrument:options.instrument,webmcp:options.webmcp===true})
      server.middlewares.use((req,res,next)=>{
        if (req.url?.split('?')[0]!==base+route) return next()
        res.setHeader('Content-Type','text/javascript; charset=utf-8')
        res.setHeader('Cache-Control','no-store')
        res.end(code+'\nmount('+settings+')\n')
      })
    },
    transformIndexHtml() {
      return [{tag:'script',attrs:{type:'module',src:base+route},injectTo:'body'}]
    }
  }
}
export default diometra
