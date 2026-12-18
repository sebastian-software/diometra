(() => {
  document.body.innerHTML = `
  <style>
    * { margin:0; box-sizing:border-box }
    body { font:16px/20px sans-serif; min-height:1600px }
    #edge { position:absolute; top:10px; right:6px; width:40px; height:40px; background:red }
    #edge:focus-visible { outline:3px solid blue; outline-offset:2px }
    section { padding:4px 10px }
    h2 { font:24px/26px sans-serif; margin-bottom:18px }
    #title {max-width: 13ch; text-wrap:balance}
    .columns {display:flex}
    .columns section {width:50%}
  </style>
  <button id="edge">Go</button>
  <main>
    <section id="one"><p>Previous section</p></section>
    <section id="two" aria-labelledby="title"><header><span>Category</span>
      <h2 id="title">This heading <em>includes</em> inline fragments for comparison</h2>
      <p>Body</p></header></section>
    <section id="three" style="border-top:1px solid red"><h2 id="divided">Separated</h2><p>Body</p></section>
    <div class="columns"><section><p>A</p></section><section><h2 id="beside">B</h2><p>Body</p></section></div>
    <x-panel id="panel"></x-panel>
  </main>`
  document.querySelector('#panel').attachShadow({mode:'open'}).innerHTML =
    '<button id="inside">Open</button><h2 id="hard">One<br>Two<br>Three<br>Four</h2>'
  return true
})()
