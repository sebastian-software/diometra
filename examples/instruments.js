(() => {
  document.body.innerHTML = `
    <main id="panel" style="border:2px solid red;padding:20px;isolation:isolate">
      <x-field id="host" style="display:block">
        <button id="action" style="border:1px dashed blue;background:transparent;
          outline:2px solid green;box-shadow:0 0 0 2px rgb(1 2 3 / 20%),inset 0 -2px red">Go</button>
      </x-field>
      <details><summary>More</summary><div id="hidden" style="border:4px solid">hidden</div></details>
      <div id="line" style="border:2px solid transparent;border-bottom-color:red;z-index:77">line</div>
      <div style="overflow:hidden;position:relative;height:100px">
        <div id="a" style="position:absolute;inset:0 auto auto 0;width:40px;height:40px;z-index:3">
          <div id="inner" style="position:relative;z-index:9999;height:40px"></div>
        </div>
        <div id="b" style="position:absolute;left:20px;top:10px;width:40px;height:40px;z-index:4"></div>
      </div>
      <div id="pop" popover style="border:0">overlay</div>
    </main>`
  document.querySelector('#host').attachShadow({mode:'open'}).innerHTML =
    '<div id="surface" style="background:white;padding:5px"><slot></slot></div>'
  document.querySelector('#pop').showPopover()
  return true
})()
