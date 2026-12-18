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
const lockup = size => h(Lockup, {
  name:'Diometra', label:'Diometra home', href:'#top', size,
  className:size==='header'?'brand':undefined, emblem:'asset:brand/mark-on-dark.svg'
})
const link = (label,href) => ({label,href})
const parts = {
  header:h(Header,{
    island:'bold',lockup:lockup('header'),navLabel:'Diometra',
    links:[link('Instruments','#workbench'),link('Inspector','#inspect'),link('Get started','#start'),link('Docs',repo+'#readme')],
    github:{href:repo}
  }),
  sender:h(Sender,{
    statement:'Sebastian Software builds and maintains Diometra. For help bringing UI measurements into your development workflow, talk to Sebastian Consulting.',
    software:{link:link('Open-source projects','https://oss.sebastian-software.com/')},
    consulting:{note:'TypeScript, React, Rust, and agentic software development.',link:link('Work with us','https://sebastian-consulting.com/')}
  }),
  footer:h(Footer,{
    lockup:lockup('footer'),line:'Tools for measuring rendered interfaces in the browser.',
    family:h('a',{href:'https://kerameikos.design/'},'Part of the Kerameikos product family'),
    columns:[
      {title:'Product',links:[link('Instruments','#workbench'),link('Live inspector','#inspect'),link('Get started','#start')]},
      {title:'Project',links:[{...link('GitHub',repo),icon:h(GitHubMark)},link('Agent skill',repo+'/blob/main/skills/diometra/SKILL.md'),link('Design decisions',docs+'adr/README.md')]}
    ],
    copyright:'© 2026 Sebastian Software GmbH',
    legal:[link('Imprint','https://sebastian-software.com/imprint'),link('Privacy','https://sebastian-software.com/privacy')]
  }),
  guide:h(Sign,{href:docs+'targets.md',id:'guide',direction:'out'},'Read the instrument guide'),
  skill:h(Sign,{href:repo+'/blob/main/skills/diometra/SKILL.md',direction:'out'},'Read the agent skill'),
  integration:h(Sign,{href:docs+'inspector.md',direction:'out'},'Inspector setup and permissions')
}
for(const [i,[numeral,name]] of [['I','Measure'],['II','Inspect'],['III','Repeat']].entries()) {
  parts['stop'+(i+1)] = h(StationLabel,{numeral,name,spoken:'Step '+(i+1)+', ',dock:'var(--dock)',className:'station'})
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
