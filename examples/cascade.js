(() => {
  if (location.href !== 'about:blank') throw Error('Run only in an empty test tab')
  document.body.innerHTML = `
  <style>
    @layer base, theme;
    @property --local { syntax: "<length>"; inherits: false; initial-value: 7px; }
    :root {
      --base: 1.5rem;
      --alias: var(--base);
      --local: 11px;
      --cycle-a: var(--cycle-b);
      --cycle-b: var(--cycle-a);
      font-size: 16px;
    }
    main { color: rgb(10 20 30); --base: 4rem; margin-top: 21px; }
    @layer theme {
      #example { padding-top: 4px !important; height: 6rem; }
    }
    @layer base {
      .card { padding-top: 1em !important; height: 1rem; }
    }
    #example { height: revert-layer; color: inherit; margin-top: inherit; }
    .card {
      font-size: var(--alias, var(--unused));
      padding-top: 8px !important;
      padding-bottom: var(--cycle-a, var(--absent, 2em));
      margin-inline-start: var(--local);
      border-radius: 0.5rem;
      width: 140px;
      width: 180px;
    }
    @media (min-width: 1px) { .card { letter-spacing: 0.125em; } }
    @media (min-width: 20000px) { #example { letter-spacing: 8px; } }
    #edge {
      --pad: 0.75rem;
      --wrong: red;
      --blank: ;
      --x: var(--base, var(--x));
      padding: var(--pad);
      padding-left: 9px;
      width: 240px;
      width: var(--wrong);
      font-size: var(--missing);
      letter-spacing: var(--x, 3px);
      margin-top: 20px;
      margin-top: unset;
      margin-inline-end: 4px;
      direction: rtl;
    }
    @supports (display: grid) {
      :where(#example) { word-spacing: 9px; }
      :is(#example, .card) { word-spacing: 0.25em; }
      .card { word-spacing: 3px; }
    }
    #edge { text-indent: 8px; text-indent: 5px; }
    #edge { --hot: 7px; --cold: 3px; outline-offset: var(--hot, var(--cold)); }
    #edge { padding-right: 1.25rem !important; }
    #edge { background-color: var(--cold); background-color: teal }
  </style>
  <main><div class="card" id="example" style="--base: 5rem; width: 210px">Example</div><div id="edge" style="padding-right: 2rem !important">Edge cases</div></main>`
  return true
})()
