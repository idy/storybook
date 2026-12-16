'use strict';
// Load the exact ZIP through the official PC simulator and its service worker.
// No platform account, upload or external network is used.
const {chromium} = require(process.env.PLAYWRIGHT || require.resolve('playwright',{paths:[__dirname+'/../web']}));
const assert = require('node:assert/strict'), fs = require('node:fs'), path = require('node:path');
const http = require('node:http');
const sdk = process.env.XHS_SIMULATOR;
assert(sdk,'Set XHS_SIMULATOR to the installed @skillbuilder/miniapp-simulator directory');
const zip = fs.readFileSync(process.argv[2]);
const simulator = `<!doctype html><meta charset="utf-8"><style>
  body { margin:0; background:#e2e5ea; display:grid; place-items:center; height:100vh }
  #preview { width:440px; height:922px }
  </style>
  <div id="preview"></div>
  <script src="/jszip.js"></script>
  <script type="module">
    import { createMiniAppSimulator } from '/sdk/index.js';
    const frame=new URLSearchParams(location.search).get('frame');
    const app=createMiniAppSimulator({
      mount:'#preview',
      renderer:'iframe-service-worker',
      serviceWorker:{scriptUrl:'/miniapp-sw.js'},
      phoneFrame:frame,
      viewport:frame==='nexus-5x'?{width:412,height:732}:{width:390,height:844},
      onError:e=>console.error(e.code,e.message)
    });
    const input=await (await fetch('/story.zip')).blob();
    const result=await app.loadZip(input,{jszip:window.JSZip});
    document.body.dataset.files=result.files.length;
  </script>`;
const server=http.createServer((req,res)=>{
  const route=new URL(req.url,'http://localhost').pathname;
  const send=(type,data)=>{res.writeHead(200,{'Content-Type':type});res.end(data)};
  if(route==='/')return send('text/html',simulator);
  if(route==='/story.zip')return send('application/zip',zip);
  if(route==='/miniapp-sw.js')return send('text/javascript',fs.readFileSync(path.join(sdk,'dist/sw/miniapp-simulator-service-worker.js')));
  if(route==='/jszip.js')return send('text/javascript',fs.readFileSync(path.join(sdk,'../../jszip/dist/jszip.min.js')));
  if(/^\/sdk\/[\w-]+\.m?js$/.test(route))return send('text/javascript',fs.readFileSync(path.join(sdk,'lib',path.basename(route))));
  res.writeHead(404);res.end();
});

(async()=>{
  let browser;
  try {
    await new Promise(resolve=>server.listen(0,'127.0.0.1',resolve));
    const origin='http://127.0.0.1:'+server.address().port;
    browser=await chromium.launch({headless:true,executablePath:process.env.CHROME_BIN||undefined});
    for(const device of ['iphone-14-pro-max','nexus-5x']){
      const page=await browser.newPage({viewport:{width:640,height:960}});
      page.setDefaultTimeout(14000);
      const errors=[];
      page.on('pageerror',e=>{errors.push(e.message);console.error(e.stack.slice(0,300))});
      // The simulator shell tries to fetch cosmetic chrome from its CDN.
      // Block it and fail on any external request made by the book itself.
      await page.route('**/*',route=>{
        const req=route.request();
        if(req.url().startsWith(origin+'/'))return route.continue();
        if(req.frame()!==page.mainFrame())errors.push('External request: '+req.url().slice(0,70));
        return route.abort();
      });
      page.on('requestfailed',req=>{
        if(req.url().startsWith(origin+'/') && req.failure().errorText!=='net::ERR_ABORTED')errors.push(req.url());
      });
      await page.goto(origin+'/?frame='+device);
      await page.locator('body[data-files]').waitFor();
      const app=page.frameLocator('iframe').first();
      const el=q=>app.locator(q);
      await el('#room[data-ready]').waitFor();
      await el('#go').click();
      await el('#speech .lit').waitFor();
      await el('#voice').evaluate(audio=>new Promise((resolve,reject)=>{
        const timeout=setTimeout(()=>reject(Error('Narration did not progress')),5000);
        function check(){
          if(audio.currentTime>.12){clearTimeout(timeout);audio.removeEventListener('timeupdate',check);resolve()}
        }
        audio.addEventListener('timeupdate',check);
        check();
      }));
      await el('#go').click();
      assert(await el('#voice').evaluate(v=>v.currentTime>0&&!v.error),'No voice playback in '+device);
      await el('#next').click();
      await el('#speech .lit').waitFor();
      if(process.env.SHOTS)await page.screenshot({path:path.join(process.env.SHOTS,device+'.png')});
      await el('#voice').evaluate(audio=>window.dispatchEvent(new Event('pagehide')));
      assert(await el('#voice').evaluate(audio=>audio.paused),'Backgrounding should stop audio');
      await el('#voice').evaluate(audio=>window.dispatchEvent(new Event('pageshow')));
      await el('#go').click();
      await el('#speech .lit').waitFor();
      await el('#library').click();await el('#leaves button').first().waitFor();
      await el('#close').click();
      if(await el('#explore').isVisible()){
        await el('#explore').click();await el('#library').click();
        await el('[data-chapter="8"]').click();await el('#decision').waitFor();
        await el('#hotspot').click();await el('#undo').click();await el('#decision').waitFor();
      }
      console.log(device,await page.locator('body').getAttribute('data-files'),'files, voice, highlight and controls passed');
      assert.deepEqual(errors,[]);
      await page.close();
    }
  } finally{
    if(browser)await browser.close();
    server.close();
  }
})().catch(e=>{console.error(e);process.exitCode=1});
