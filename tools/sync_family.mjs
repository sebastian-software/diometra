// Refresh the static Kerameikos components. No framework ships to the page.
import {createRequire, registerHooks} from 'node:module'
import {readFileSync, writeFileSync, copyFileSync, mkdirSync} from 'node:fs'
import {basename, resolve} from 'node:path'
import {pathToFileURL} from 'node:url'
import {execFileSync} from 'node:child_process'

if (!process.argv[2]) throw Error('Pass the path to a Kerameikos checkout with npm ci installed')
const root = resolve(process.argv[2])
const revision = execFileSync('git',['-C',root,'rev-parse','HEAD'],{encoding:'utf8'}).trim()
const load = createRequire(resolve(root,'package.json'))
const {createElement: h} = load('react')
const {renderToStaticMarkup} = load('react-dom/server')
const output = 'site/family'
mkdirSync(output,{recursive:true})

function asset(path) {
  const name = basename(path).replace(/-[A-Z0-9]{8}(?=\.)/,'')
  if (name.endsWith('.woff2')) {
    if (!readFileSync(path).equals(readFileSync('brand/'+name))) throw Error('Refresh brand/'+name)
    return 'asset:brand/'+name
  }
  copyFileSync(path,output+'/'+name)
  return 'asset:'+output+'/'+name
}
registerHooks({
  load(url,context,next) {
    if (!url.endsWith('.svg')) return next(url,context)
    const src = asset(new URL(url).pathname)
    return {format:'module',source:'export default '+JSON.stringify(src),shortCircuit:true}
  }
})
const {Header, Lockup, StationLabel, Sender, Footer, GitHubMark, Sign} =
  await import(pathToFileURL(load.resolve('kerameikos/ui')))
const repo = 'https://github.com/sebastian-software/diometra'
const docs = repo+'/blob/main/docs/'
const lockup = (size,href='#top') => h(Lockup, {
  name:'Diometra', label:'Diometra home', href, size,
  className:size==='header'?'brand':undefined, emblem:'asset:brand/mark-on-dark.svg'
})
const link = (label,href) => ({label,href})
const homeLinks = [link('The review','#review'),link('Get started','#start'),link('Playground','playground/')]
const labLinks = [link('Instruments','#workbench'),link('Inspector','#inspect'),link('CLI','#start')]
const header = (home,links) => h(Header,{
    island:'bold',lockup:lockup('header',home),navLabel:'Diometra',
    links:[...links,link('Docs',repo+'#readme')],
    github:{href:repo}
  })
const footer = (home,links) => h(Footer,{
    lockup:lockup('footer',home),line:'Visual UI review for coding agents.',
    family:h('a',{href:'https://kerameikos.design/'},'Part of the Kerameikos product family'),
    columns:[
      {title:'Product',links},
      {title:'Project',links:[{...link('GitHub',repo),icon:h(GitHubMark)},link('Agent skill',repo+'/blob/main/skills/diometra/SKILL.md'),link('Design decisions',docs+'adr/README.md')]}
    ],
    copyright:'© 2026 Sebastian Software GmbH',
    legal:[link('Imprint','https://sebastian-software.com/imprint'),link('Privacy','https://sebastian-software.com/privacy')]
  })
const parts = {
  header:header('#top',homeLinks),
  labHeader:header('../',[link('Home','../'),...labLinks]),
  sender:h(Sender,{
    statement:'Sebastian Software builds and maintains Diometra. For help bringing UI measurements into your development workflow, talk to Sebastian Consulting.',
    software:{link:link('Open-source projects','https://oss.sebastian-software.com/')},
    consulting:{note:'TypeScript, React, Rust, and agentic software development.',link:link('Work with us','https://sebastian-consulting.com/')}
  }),
  footer:footer('#top',homeLinks),
  labFooter:footer('../',labLinks),
  guide:h(Sign,{href:docs+'targets.md',id:'guide',direction:'out'},'Read the instrument guide'),
  skill:h(Sign,{href:repo+'/blob/main/skills/diometra/SKILL.md',direction:'out'},'Read the agent skill'),
  integration:h(Sign,{href:docs+'inspector.md',direction:'out'},'Inspector setup and permissions')
}
for (const [keys,labels] of [
  [['observe','measure','connect'],['Observe','Measure and verify','Get started']],
  [['stop1','stop2','stop3'],['Measure','Inspect','Repeat']]
]) {
  keys.forEach((key,i) => {
    parts[key] = h(StationLabel,{numeral:['I','II','III'][i],name:labels[i],spoken:'Step '+(i+1)+', ',className:'station'})
  })
}
const html = Object.fromEntries(Object.entries(parts).map(([key,node])=>[
  key,renderToStaticMarkup(node,{identifierPrefix:key}).replace(/<link rel="preload"[^>]+>/g,'')
]))
writeFileSync(output+'/parts.json',JSON.stringify({revision,html},null,2)+'\n')

const css = ['kerameikos/ui.css','kerameikos/ui/page.css'].map(id=>readFileSync(load.resolve(id),'utf8')).join('\n')
// Give the scroll handler a stable name for the island's private generated CSS variable.
const open = css.match(/3\.5rem \+ \(5rem - 3\.5rem\) \* var\((--[\w-]+)\)/)?.[1]
if (!open) throw Error('Check the bold island dimensions against the new release')
writeFileSync(output+'/ui.css',css.replaceAll(open,'--island-open')
  .replaceAll(/"\.\/assets\/([^"]+)"/g,(_,name)=>'"'+asset(resolve(root,'dist/assets',name))+'"'))
