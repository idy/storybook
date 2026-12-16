'use strict';
// PLAYWRIGHT can point at playwright-core. CHROME_BIN selects a local browser.
// The hosted test serves the same guest bridge and sandbox policy as the Store.
const { chromium } = require(process.env.PLAYWRIGHT || 'playwright');
const fs = require('node:fs'), path = require('node:path'), assert = require('node:assert/strict');
const http = require('node:http');
const {pathToFileURL} = require('node:url');
const directory = path.resolve(process.argv[2]);
const mode = process.argv[3] || 'web';
const sdk = process.env.GIZLET_INPUT_SDK;
const prefix = '/play/test/book/v1/';
const mime = {'.html':'text/html', '.css':'text/css', '.js':'text/javascript', '.ogg':'audio/ogg',
  '.mp3':'audio/mpeg', '.jpg':'image/jpeg', '.png':'image/png', '.webp':'image/webp'};
const sandbox = `<!doctype html><meta charset="utf-8"><style>body{margin:0}iframe{border:0;width:100vw;height:100vh;display:block}</style>
  <iframe id="app" sandbox="allow-scripts" tabindex="-1"></iframe>
  <script type="module">
  import { connectFrame } from '/sdk/input/1.js';
  const frame = document.getElementById('app');
  window.saved = {};
  window.host = connectFrame(frame, { storage:{
    load:()=>window.saved, save:(key,value)=>{window.saved[key]=value}
  }});
  frame.src='${prefix}';
  </script>`;

const server = http.createServer((req,res)=>{
  const route = new URL(req.url,'http://localhost').pathname;
  if(route === '/host') {
    res.writeHead(200,{'Content-Type':'text/html'});
    return res.end(sandbox);
  }
  const script = route.match(/^\/sdk\/input\/([\w.-]+\.js)$/);
  const file = script ? path.join(sdk,script[1]==='1.js'?'index.js':script[1]) :
    path.resolve(directory,route.slice(prefix.length)||'index.html');
  if ((!script&&(!route.startsWith(prefix)||!file.startsWith(directory+path.sep)))||!fs.existsSync(file)){
    res.writeHead(404);return res.end();
  }
  const headers = {'Content-Type':mime[path.extname(file)], 'Access-Control-Allow-Origin':'*'};
  if(route===prefix && req.headers.referer && req.headers.referer.endsWith('/host')) {
    const self = 'http://127.0.0.1:'+server.address().port;
    headers['Content-Security-Policy']='sandbox allow-scripts; default-src '+self+' data: blob:; style-src '+self+" 'unsafe-inline'; base-uri 'none'; form-action 'none'";
  }
  const data = fs.readFileSync(file);
  const range = /bytes=(\d+)-(\d*)/.exec(req.headers.range||'');
  if(range) {
    const start=Number(range[1]), end=range[2]?Number(range[2]):data.length-1;
    headers['Content-Range']='bytes '+start+'-'+end+'/'+data.length;
    res.writeHead(206,headers);return res.end(data.subarray(start,end+1));
  }
  res.writeHead(200,headers);res.end(data);
});

async function play(browser, url, hosted) {
  const errors=[];
  const page = await browser.newPage({viewport:hosted?{width:512,height:288}:{width:1280,height:800}});
  page.setDefaultTimeout(15000);
  page.on('pageerror',e=>errors.push(e.stack.slice(0,350)));
  page.on('response',r=>{if(r.status()>=400 && !r.url().endsWith('favicon.ico'))errors.push(r.status()+' '+r.url())});
  if(mode==='xhs') {
    await page.addInitScript(()=>{
      window.xhs={miniTool:{
        setStorage:async({key,data})=>{sessionStorage.setItem('mock.'+key,data);return {errMsg:'setStorage:ok'}},
        getStorage:async({key})=>({data:sessionStorage.getItem('mock.'+key)}),
        getWindowInfo:async()=>({safeArea:{top:28,bottom:window.innerHeight-22},windowHeight:innerHeight,menuButtons:{capsule:{bottom:52}}})
      }};
    });
  }
  await page.goto(url,{timeout:45000});
  const app=hosted?page.frameLocator('#app'):page;
  const el=selector=>app.locator(selector), click=selector=>el(selector).first().click();
  const tap=async key=>{
    await page.keyboard.down(key);await page.waitForTimeout(95);
    await page.keyboard.up(key);await page.waitForTimeout(90);
  };
  await el('#room[data-ready]').waitFor();
  if(hosted) {
    await el('html.hosted').waitFor();
    const old=await el('#lang').inputValue();
    await tap('KeyI');
    assert.notEqual(await el('#lang').inputValue(),old);
    await tap('KeyP');await el('#overlay').waitFor();
    await tap('ArrowDown');await tap('KeyK');
    await el('#stage[data-scene^="c02"]').waitFor();
    await tap('KeyK');
    await page.waitForFunction(()=>{
      const state=Object.values(window.saved)[0];
      return !!state && JSON.parse(state).slots.original.scene.startsWith('c02');
    });
    const wire=JSON.parse(await page.evaluate(()=>Object.values(window.saved)[0]));
    assert.equal(wire.language,await el('#lang').inputValue());
    const reloaded = page.waitForEvent('framenavigated',frame=>frame!==page.mainFrame());
    await page.evaluate(()=>{const f=document.getElementById('app');f.src=f.src});
    await reloaded;
    await el('#stage[data-scene^="c02"]').waitFor();
    assert.equal(wire.language,await el('#lang').inputValue());
  } else {
    const isWeb=mode!=='xhs';
    if(isWeb)await el('#lang').selectOption('en');
    else assert.equal(await page.title(),await el('#title').textContent());
    await click('#go');
    await el('#speech .lit').waitFor();
    await click('#go');
    const mark=await el('#seek').inputValue();
    await page.waitForTimeout(200);
    assert.equal(await el('#seek').inputValue(),mark);
    await click('#next');
    await el('#stage[data-scene="c01s04"]').waitFor();
    if (isWeb) {
      for (const [language,name] of [['ja','影絵劇'],['zh','剪影戏'],['en','Shadow Theatre']]) {
        await el('#lang').selectOption(language);
        assert.equal(await el('#app-name').textContent(),name);
        assert.equal(await page.title(),await el('#title').textContent()+' · '+name);
        await el('#speech .lit').waitFor();
        assert.equal(await el('#voice').evaluate(e=>e.error),null);
      }
    }
    await el('#pace').selectOption('1.5');
    await click('#sound');assert(await el('#voice').evaluate(e=>e.muted));
    await click('#sound');
    await page.waitForFunction(()=>document.getElementById('voice').playbackRate===1.5);
    await click('#go');
    await el('#seek').evaluate(q=>{
      q.value=String(Math.round(Number(q.max)*.55));
      for (const event of ['input','change'])q.dispatchEvent(new Event(event));
    });
    assert.equal(await el('#curtain').getAttribute('data-state'),'paused');
    const storedScene=await el('#stage').getAttribute('data-scene');
    await page.reload();await el('#room[data-ready]').waitFor();
    assert.equal(await el('#stage').getAttribute('data-scene'),storedScene);
    await click('#explore');
    for(const choice of [0,1]) {
      await click('#library');await click('[data-chapter="8"]');await el('#decision').waitFor();
      await el('#options button').nth(choice).click();
    }
    await click('#library');await click('[data-chapter="8"]');await click('#hotspot');
    await el('#stage[data-scene^="end-soup"]').waitFor();
    await click('#undo');await el('#decision').waitFor();
    assert.equal(await el('#stage').getAttribute('data-scene'),'c05s05');
    await click('#story');
    assert.equal(await el('#stage').getAttribute('data-scene'),storedScene);
    for(const [width,height] of [[320,680],[390,844],[768,572],[768,900],[640,480],[1280,720]]) {
      await page.setViewportSize({width,height});
      await page.waitForTimeout(90);
      const span=await page.evaluate(()=>document.documentElement.scrollWidth);
      assert(span<=width+1,'Horizontal overflow at '+width);
      if(await el('#signature').isVisible() && await el('#modes').isVisible()) {
        const top=await el('#signature').boundingBox(), modes=await el('#modes').boundingBox();
        assert(top.height<=36 && top.x+top.width<=modes.x+1,'Header overlap at '+width);
      }
    }
    if(await el('#books').isVisible()) {
      const ids=await el('#books option').evaluateAll(o=>o.map(x=>x.value));
      await el('#books').selectOption(ids[1]);
      await page.waitForFunction(id=>Object.values(window.storyBooks.find(b=>b.id===id).title).some(name=>document.title.startsWith(name)),ids[1]);
      await click('#go');await el('#speech .lit').waitFor();await click('#go');
      await el('#books').selectOption(ids[0]);
      await el('#stage[data-scene="'+storedScene+'"]').waitFor();
    }
  }
  assert.deepEqual(errors,[]);
  await page.close();
  console.log(mode,hosted?'hosted':'standalone','passed');
}
(async()=>{
  let browser;
  try {
    browser=await chromium.launch({headless:true,executablePath:process.env.CHROME_BIN||undefined});
    if(mode==='gizlet'){
      assert(sdk,'Set GIZLET_INPUT_SDK to gizlet/device-input/web/src');
      await new Promise(resolve=>server.listen(0,'127.0.0.1',resolve));
      const origin='http://127.0.0.1:'+server.address().port;
      await play(browser,origin+prefix,false);
      await play(browser,origin+'/host',true);
    }else await play(browser,pathToFileURL(path.join(directory,'index.html')).href,false);
  } finally {
    if(browser)await browser.close();
    if(server.listening)server.close();
  }
})().catch(e=>{console.error(e);process.exitCode=1});
